use crate::domain::ViolationTarget;
use anyhow::{anyhow, Result};

#[cfg(windows)]
pub fn enforce_violation(target: &ViolationTarget) -> Result<String> {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, VK_CONTROL, VK_W,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsWindow, SetForegroundWindow, ShowWindow, SW_MINIMIZE,
    };

    match target {
        ViolationTarget::Process { pid, exe_name } => unsafe {
            let mut target_pids = vec![*pid];
            if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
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
                        if name.eq_ignore_ascii_case(exe_name) && !target_pids.contains(&entry.th32ProcessID) {
                            target_pids.push(entry.th32ProcessID);
                        }
                        if Process32NextW(snapshot, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(snapshot);
            }

            let mut closed_count = 0usize;
            let mut last_err = None;
            for target_pid in target_pids {
                match OpenProcess(PROCESS_TERMINATE, false, target_pid) {
                    Ok(handle) => {
                        let res = TerminateProcess(handle, 1);
                        let _ = CloseHandle(handle);
                        match res {
                            Ok(()) => closed_count += 1,
                            Err(e) => last_err = Some(anyhow!("Failed to terminate {exe_name}: {e}")),
                        }
                    }
                    Err(e) => {
                        last_err = Some(anyhow!(
                            "Cannot open {exe_name} (PID {target_pid}) for termination: {e}"
                        ));
                    }
                }
            }

            if closed_count > 0 {
                Ok(format!("Terminated {exe_name} ({closed_count} process)"))
            } else {
                Err(last_err.unwrap_or_else(|| anyhow!("Failed to terminate {exe_name}")))
            }
        },
        ViolationTarget::BrowserTab { hwnd, browser, .. } => unsafe {
            let target_hwnd = HWND(*hwnd as *mut c_void);
            if !IsWindow(target_hwnd).as_bool() {
                return Ok(format!("{browser} window already closed"));
            }

            let _ = SetForegroundWindow(target_hwnd);
            std::thread::sleep(std::time::Duration::from_millis(60));

            if GetForegroundWindow() == target_hwnd {
                let inputs = [
                    key_input(VK_CONTROL, false),
                    key_input(VK_W, false),
                    key_input(VK_W, true),
                    key_input(VK_CONTROL, true),
                ];
                let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                if sent == inputs.len() as u32 {
                    return Ok(format!("Closed distracting tab in {browser}"));
                }
            }

            let _ = ShowWindow(target_hwnd, SW_MINIMIZE);
            Ok(format!("Minimized distracting {browser} window"))
        },
    }
}

#[cfg(windows)]
fn key_input(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY, key_up: bool) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(not(windows))]
pub fn enforce_violation(target: &ViolationTarget) -> Result<String> {
    Ok(format!("Simulated enforcement for {}", target.display_name()))
}
