mod clicker;
mod model;
mod platform;

use clicker::{ClickerEngine, EngineError};
use model::{
    AppSnapshot, ClickConfig, HotkeyBinding, HotkeyStatus, PermissionStatus, Point, TaskStatus,
};
use platform::{GlobalHotkeyAdapter, PlatformAdapter, TauriGlobalHotkeyAdapter};
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, State};

pub struct AppState {
    pub engine: ClickerEngine,
    pub platform: Arc<dyn PlatformAdapter>,
    pub hotkeys: Arc<dyn GlobalHotkeyAdapter>,
    pub hotkey_binding: Mutex<Option<String>>,
    pub hotkey_status: Mutex<HotkeyStatus>,
}

impl AppState {
    fn new(handle: tauri::AppHandle) -> Self {
        let platform: Arc<dyn PlatformAdapter> = Arc::from(platform::current());
        let sink_handle = handle.clone();
        let sink = Arc::new(move |status: TaskStatus| {
            let _ = sink_handle.emit("task-status", status);
        });
        Self {
            engine: ClickerEngine::new(Arc::clone(&platform), sink),
            platform,
            hotkeys: Arc::new(TauriGlobalHotkeyAdapter::new(handle)),
            hotkey_binding: Mutex::new(None),
            hotkey_status: Mutex::new(HotkeyStatus::Unregistered),
        }
    }
}

fn engine_error(error: EngineError) -> String {
    error.to_string()
}

fn hotkey_binding(value: &str) -> HotkeyBinding {
    HotkeyBinding {
        modifiers: 0,
        key: value.to_owned(),
    }
}

#[tauri::command]
fn configure(config: ClickConfig, state: State<'_, AppState>) -> Result<TaskStatus, String> {
    state.engine.configure(config).map_err(engine_error)
}

#[tauri::command]
fn start(state: State<'_, AppState>) -> Result<TaskStatus, String> {
    if !matches!(
        *state
            .hotkey_status
            .lock()
            .expect("hotkey state lock poisoned"),
        HotkeyStatus::Active { .. }
    ) {
        return Err("请先注册可用的全局热键".into());
    }
    state.engine.start().map_err(engine_error)
}

#[tauri::command]
fn stop(state: State<'_, AppState>) -> TaskStatus {
    state.engine.stop()
}

#[tauri::command]
fn snapshot(state: State<'_, AppState>) -> TaskStatus {
    state.engine.snapshot()
}

#[tauri::command]
fn capture_pointer(state: State<'_, AppState>) -> Result<Point, String> {
    state
        .platform
        .current_pointer()
        .map_err(|error| error.message)
}

#[tauri::command]
fn permission_status(state: State<'_, AppState>) -> PermissionStatus {
    state.platform.permission_status()
}

#[tauri::command]
fn open_permission_settings(state: State<'_, AppState>) -> Result<(), String> {
    state
        .platform
        .open_permission_settings()
        .map_err(|error| error.message)
}

#[tauri::command]
fn register_hotkey(binding: String, state: State<'_, AppState>) -> Result<HotkeyStatus, String> {
    if let Some(previous) = state
        .hotkey_binding
        .lock()
        .expect("hotkey state lock poisoned")
        .clone()
    {
        let _ = state.hotkeys.unregister(&previous);
    }
    let value = hotkey_binding(&binding);
    let next = match state.hotkeys.register(&binding) {
        Ok(()) => HotkeyStatus::Active { binding: value },
        Err(error) => HotkeyStatus::Error {
            binding: value,
            reason: error.message,
        },
    };
    let active = matches!(next, HotkeyStatus::Active { .. });
    *state
        .hotkey_binding
        .lock()
        .expect("hotkey state lock poisoned") = active.then_some(binding);
    *state
        .hotkey_status
        .lock()
        .expect("hotkey state lock poisoned") = next.clone();
    if !active {
        return Err(serde_json::to_string(&next).unwrap_or_else(|_| "全局热键注册失败".into()));
    }
    Ok(next)
}

#[tauri::command]
fn unregister_hotkey(state: State<'_, AppState>) -> HotkeyStatus {
    if let Some(binding) = state
        .hotkey_binding
        .lock()
        .expect("hotkey state lock poisoned")
        .take()
    {
        let _ = state.hotkeys.unregister(&binding);
    }
    let next = HotkeyStatus::Unregistered;
    *state
        .hotkey_status
        .lock()
        .expect("hotkey state lock poisoned") = next.clone();
    next
}

#[tauri::command]
fn app_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    AppSnapshot {
        task: state.engine.snapshot(),
        config: None,
        permission: state.platform.permission_status(),
        hotkey: state
            .hotkey_status
            .lock()
            .expect("hotkey state lock poisoned")
            .clone(),
    }
}

#[tauri::command]
fn health() -> &'static str {
    "ok"
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            configure,
            start,
            stop,
            snapshot,
            capture_pointer,
            permission_status,
            open_permission_settings,
            register_hotkey,
            unregister_hotkey,
            app_snapshot,
            health
        ])
        .setup(|app| {
            app.manage(AppState::new(app.handle().clone()));
            let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "停止点击", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出 Clicker", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &stop, &quit])?;
            let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;
            let show_id = show.id().clone();
            let stop_id = stop.id().clone();
            let quit_id = quit.id().clone();
            TrayIconBuilder::with_id("clicker-tray")
                .icon(icon)
                .menu(&menu)
                .on_menu_event(move |app, event| {
                    if event.id == show_id {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    } else if event.id == stop_id {
                        let _ = app.state::<AppState>().engine.stop();
                    } else if event.id == quit_id {
                        app.exit(0);
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running clicker application");
}
