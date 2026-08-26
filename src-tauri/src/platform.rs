use crate::model::{ClickConfig, MouseButton, PermissionStatus, PlatformError, Point};
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub trait PlatformAdapter: Send + Sync {
    fn permission_status(&self) -> PermissionStatus;
    fn open_permission_settings(&self) -> Result<(), PlatformError>;
    fn current_pointer(&self) -> Result<Point, PlatformError>;
    fn click(&self, point: Point, button: MouseButton) -> Result<(), PlatformError>;
    fn resolve_target(&self, config: &ClickConfig) -> Result<Point, PlatformError> {
        match &config.target {
            crate::model::ClickTarget::Fixed { point } => Ok(*point),
            crate::model::ClickTarget::CurrentPointer => self.current_pointer(),
        }
    }
}

pub trait GlobalHotkeyAdapter: Send + Sync {
    fn register(&self, binding: &str) -> Result<(), PlatformError>;
    fn unregister(&self, binding: &str) -> Result<(), PlatformError>;
    fn is_registered(&self, binding: &str) -> bool;
}

pub struct TauriGlobalHotkeyAdapter<R: Runtime> {
    handle: AppHandle<R>,
}

impl<R: Runtime> TauriGlobalHotkeyAdapter<R> {
    pub fn new(handle: AppHandle<R>) -> Self {
        Self { handle }
    }
}

impl<R: Runtime> GlobalHotkeyAdapter for TauriGlobalHotkeyAdapter<R> {
    fn register(&self, binding: &str) -> Result<(), PlatformError> {
        let event_name = "global-hotkey-pressed";
        self.handle
            .global_shortcut()
            .on_shortcut(binding, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = app.emit(event_name, ());
                }
            })
            .map_err(|error| platform_error("hotkey-register", error.to_string(), true))
    }

    fn unregister(&self, binding: &str) -> Result<(), PlatformError> {
        self.handle
            .global_shortcut()
            .unregister(binding)
            .map_err(|error| platform_error("hotkey-unregister", error.to_string(), true))
    }

    fn is_registered(&self, binding: &str) -> bool {
        self.handle.global_shortcut().is_registered(binding)
    }
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::MacosPlatform;
#[cfg(target_os = "windows")]
pub use windows::WindowsPlatform;

#[cfg(target_os = "windows")]
pub fn current() -> Box<dyn PlatformAdapter> {
    Box::new(WindowsPlatform)
}

#[cfg(target_os = "macos")]
pub fn current() -> Box<dyn PlatformAdapter> {
    Box::new(MacosPlatform)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn current() -> Box<dyn PlatformAdapter> {
    Box::new(UnsupportedPlatform)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
struct UnsupportedPlatform;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
impl PlatformAdapter for UnsupportedPlatform {
    fn permission_status(&self) -> PermissionStatus {
        PermissionStatus::Unsupported {
            reason: "当前平台不受支持".into(),
        }
    }

    fn open_permission_settings(&self) -> Result<(), PlatformError> {
        Err(PlatformError::new("unsupported", "当前平台不受支持", false))
    }

    fn current_pointer(&self) -> Result<Point, PlatformError> {
        Err(PlatformError::new("unsupported", "当前平台不受支持", false))
    }

    fn click(&self, _point: Point, _button: MouseButton) -> Result<(), PlatformError> {
        Err(PlatformError::new("unsupported", "当前平台不受支持", false))
    }
}

pub fn platform_error(code: &str, message: impl Into<String>, recoverable: bool) -> PlatformError {
    PlatformError::new(code, message, recoverable)
}
