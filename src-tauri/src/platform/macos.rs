use super::platform_error;
use crate::model::{MouseButton, PermissionStatus, PlatformError, Point};
use crate::platform::PlatformAdapter;
use core_graphics::event::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;
use std::process::Command;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

pub struct MacosPlatform;

impl MacosPlatform {
    fn source() -> Result<CGEventSource, PlatformError> {
        CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|_| platform_error("event-source", "无法创建 macOS 输入事件源", true))
    }
}

impl PlatformAdapter for MacosPlatform {
    fn permission_status(&self) -> PermissionStatus {
        let trusted = unsafe { AXIsProcessTrusted() };
        if trusted {
            PermissionStatus::Granted
        } else {
            PermissionStatus::Missing {
                reason: "需要在系统设置的辅助功能中允许 Clicker 控制电脑".into(),
                settings_url: Some(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
                        .into(),
                ),
            }
        }
    }

    fn open_permission_settings(&self) -> Result<(), PlatformError> {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                platform_error("settings", format!("无法打开辅助功能设置：{error}"), true)
            })
    }

    fn current_pointer(&self) -> Result<Point, PlatformError> {
        let event = CGEvent::new(Self::source()?)
            .map_err(|_| platform_error("pointer", "无法读取 macOS 指针位置", true))?;
        let location = event.location();
        Ok(Point {
            x: location.x.round() as i32,
            y: location.y.round() as i32,
        })
    }

    fn click(&self, point: Point, button: MouseButton) -> Result<(), PlatformError> {
        let (mouse_button, down, up) = match button {
            MouseButton::Left => (
                CGMouseButton::Left,
                CGEventType::LeftMouseDown,
                CGEventType::LeftMouseUp,
            ),
            MouseButton::Right => (
                CGMouseButton::Right,
                CGEventType::RightMouseDown,
                CGEventType::RightMouseUp,
            ),
        };
        let location = CGPoint::new(point.x as f64, point.y as f64);
        let down_event = CGEvent::new_mouse_event(Self::source()?, down, location, mouse_button)
            .map_err(|_| platform_error("click", "无法创建 macOS 按下事件", true))?;
        let up_event = CGEvent::new_mouse_event(Self::source()?, up, location, mouse_button)
            .map_err(|_| platform_error("click", "无法创建 macOS 释放事件", true))?;
        down_event.post(CGEventTapLocation::HID);
        up_event.post(CGEventTapLocation::HID);
        Ok(())
    }
}
