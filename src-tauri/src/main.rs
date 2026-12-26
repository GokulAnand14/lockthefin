#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod domain;
mod enforcer;
mod engine;
mod storage;
mod win_monitor;

use domain::AppRules;
use engine::{reveal_window, spawn_monitor_loop, FocusEngine, UiStateSnapshot};
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};

struct AppState {
    engine: Arc<Mutex<FocusEngine>>,
}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> Result<UiStateSnapshot, String> {
    let guard = state.engine.lock().map_err(|e| e.to_string())?;
    Ok(guard.snapshot())
}

#[tauri::command]
fn start_focus(
    subject: String,
    minutes: u32,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.start_focus(&subject, minutes);
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn end_focus_early(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.end_focus_early(Some(&app));
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn start_break(
    minutes: u32,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.start_break(minutes);
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn finish_break_early(
    subject: String,
    minutes: u32,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.finish_break_early(&subject, minutes);
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn mark_resisted(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.mark_resisted(Some(&app));
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn allow_lecture_once(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.allow_lecture_once(Some(&app));
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn update_settings(
    jee_date: String,
    daily_goal_minutes: u32,
    warning_seconds: u32,
    strict_youtube: bool,
    always_guard: bool,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.update_settings(
        &jee_date,
        daily_goal_minutes,
        warning_seconds,
        strict_youtube,
        always_guard,
    );
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn update_rules(
    rules: AppRules,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.update_rules(rules);
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn clear_status(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.clear_status();
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

#[tauri::command]
fn hide_to_tray(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn minimize_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
}

#[tauri::command]
fn set_mini_mode(
    enabled: bool,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<UiStateSnapshot, String> {
    let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
    guard.set_mini_mode(enabled, Some(&app));
    let snap = guard.snapshot();
    let _ = app.emit("state-update", &snap);
    Ok(snap)
}

fn main() {
    let shared_blocked_procs = Arc::new(RwLock::new(Vec::new()));
    let engine = Arc::new(Mutex::new(
        FocusEngine::new(Arc::clone(&shared_blocked_procs))
            .expect("Failed to initialize LockTheFin local engine"),
    ));

    let engine_for_setup = Arc::clone(&engine);
    let procs_for_setup = Arc::clone(&shared_blocked_procs);

    tauri::Builder::default()
        .manage(AppState {
            engine: Arc::clone(&engine),
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            start_focus,
            end_focus_early,
            start_break,
            finish_break_early,
            mark_resisted,
            allow_lecture_once,
            update_settings,
            update_rules,
            clear_status,
            hide_to_tray,
            minimize_window,
            set_mini_mode,
        ])
        .setup(move |app| {
            let open_i = MenuItem::with_id(app, "open", "Open LockTheFin", true, None::<&str>)?;
            let start_i =
                MenuItem::with_id(app, "start45", "Start 45m Focus", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_i, &start_i, &sep, &quit_i])?;

            let engine_tray = Arc::clone(&engine_for_setup);
            let engine_tray_open = Arc::clone(&engine_for_setup);
            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("LockTheFin — Local JEE Focus Guard")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => {
                        if let Ok(mut guard) = engine_tray_open.lock() {
                            guard.set_mini_mode(false, Some(app));
                            let _ = app.emit("state-update", guard.snapshot());
                        }
                        reveal_window(Some(app), false);
                    }
                    "start45" => {
                        if let Ok(mut guard) = engine_tray.lock() {
                            guard.set_mini_mode(false, Some(app));
                            guard.start_focus("physics", 45);
                            let _ = app.emit("state-update", guard.snapshot());
                        }
                        reveal_window(Some(app), false);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        reveal_window(Some(tray.app_handle()), false);
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                builder = builder.icon(icon);
            }
            let _tray = builder.build(app)?;

            spawn_monitor_loop(
                engine_for_setup,
                procs_for_setup,
                app.handle().clone(),
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Failed to run LockTheFin");
}
