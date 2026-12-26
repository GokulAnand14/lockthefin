use crate::domain::{is_browser_process, ForegroundSnapshot};
use std::collections::HashSet;

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::{Interface, PWSTR, VARIANT};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, MAX_PATH};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationValuePattern, TreeScope_Descendants,
        UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    pub struct WindowsMonitor {
        automation: Option<IUIAutomation>,
        com_initialized: bool,
    }

    impl WindowsMonitor {
        pub fn new() -> Self {
            unsafe {
                let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let com_initialized = com_hr.is_ok();
                let automation =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
                Self {
                    automation,
                    com_initialized,
                }
            }
        }

        pub fn capture_snapshot(&self, blocked_processes: &[String]) -> ForegroundSnapshot {
            let running_blocked_processes = find_running_blocked_processes(blocked_processes);

            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.0.is_null() {
                    return ForegroundSnapshot {
                        pid: 0,
                        exe_name: String::new(),
                        window_title: String::new(),
                        browser_url: None,
                        hwnd: 0,
                        running_blocked_processes,
                    };
                }

                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let exe_name = query_process_exe_name(pid).unwrap_or_default();
                let window_title = read_window_title(hwnd);

                let browser_url = if is_browser_process(&exe_name) {
                    self.extract_browser_url(hwnd)
                } else {
                    None
                };

                ForegroundSnapshot {
                    pid,
                    exe_name,
                    window_title,
                    browser_url,
                    hwnd: hwnd.0 as isize,
                    running_blocked_processes,
                }
            }
        }

        unsafe fn extract_browser_url(&self, hwnd: HWND) -> Option<String> {
            let automation = self.automation.as_ref()?;
            let root = automation.ElementFromHandle(hwnd).ok()?;

            let edit_type_var = VARIANT::from(UIA_EditControlTypeId.0);
            let condition = automation
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &edit_type_var)
                .ok()?;

            let elements = root.FindAll(TreeScope_Descendants, &condition).ok()?;
            let count = elements.Length().unwrap_or(0);

            let mut fallback_url: Option<String> = None;

            // Chrome/Edge typically place the address bar among the first few Edit controls.
            for idx in 0..count.min(12) {
                let Ok(elem) = elements.GetElement(idx) else {
                    continue;
                };
                let name = elem
                    .CurrentName()
                    .map(|b| b.to_string().to_ascii_lowercase())
                    .unwrap_or_default();

                let is_address_bar = name.contains("address")
                    || name.contains("url")
                    || name.contains("search with")
                    || name.contains("omnibox");

                let Ok(pattern_unk) = elem.GetCurrentPattern(UIA_ValuePatternId) else {
                    continue;
                };
                let Ok(val_pattern) = pattern_unk.cast::<IUIAutomationValuePattern>() else {
                    continue;
                };
                let Ok(val) = val_pattern.CurrentValue() else {
                    continue;
                };
                let url_str = val.to_string();
                let trimmed = url_str.trim();
                if trimmed.is_empty() {
                    continue;
                }

                if is_address_bar {
                    return Some(trimmed.to_string());
                }
                if fallback_url.is_none() && looks_like_url(trimmed) {
                    fallback_url = Some(trimmed.to_string());
                }
            }

            fallback_url
        }
    }

    impl Drop for WindowsMonitor {
        fn drop(&mut self) {
            self.automation = None;
            if self.com_initialized {
                unsafe { CoUninitialize() };
            }
        }
    }

    fn looks_like_url(s: &str) -> bool {
        let lower = s.to_ascii_lowercase();
        lower.starts_with("http://")
            || lower.starts_with("https://")
            || (lower.contains('.') && !lower.contains(' ') && lower.len() >= 4)
    }

    unsafe fn read_window_title(hwnd: HWND) -> String {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return String::new();
        }
        OsString::from_wide(&buf[..copied as usize])
            .to_string_lossy()
            .into_owned()
    }

    unsafe fn query_process_exe_name(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; MAX_PATH as usize * 2];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || len == 0 {
            return None;
        }
        let full = OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .into_owned();
        std::path::Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    }

    fn find_running_blocked_processes(blocked_processes: &[String]) -> Vec<(u32, String)> {
        let blocked_set: HashSet<String> = blocked_processes
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        if blocked_set.is_empty() {
            return Vec::new();
        }

        let mut matches = Vec::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return matches;
            };

            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };

            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let nul = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = OsString::from_wide(&entry.szExeFile[..nul])
                        .to_string_lossy()
                        .into_owned();
                    let lower = name.to_ascii_lowercase();
                    if blocked_set.contains(&lower) {
                        matches.push((entry.th32ProcessID, name));
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }

            let _ = CloseHandle(snapshot);
        }
        matches
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub struct WindowsMonitor;

    impl WindowsMonitor {
        pub fn new() -> Self {
            Self
        }

        pub fn capture_snapshot(&self, _blocked_processes: &[String]) -> ForegroundSnapshot {
            ForegroundSnapshot {
                pid: 0,
                exe_name: String::new(),
                window_title: String::new(),
                browser_url: None,
                hwnd: 0,
                running_blocked_processes: Vec::new(),
            }
        }
    }
}

pub use platform::WindowsMonitor;
