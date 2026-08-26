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
    fn key_press(&self, key: &str) -> Result<(), PlatformError> {
        let key_code = mac_key_code(key)?;
        let down = CGEvent::new_keyboard_event(Self::source()?, key_code, true)
            .map_err(|_| platform_error("key", "无法创建 macOS 按下事件", true))?;
        let up = CGEvent::new_keyboard_event(Self::source()?, key_code, false)
            .map_err(|_| platform_error("key", "无法创建 macOS 释放事件", true))?;
        down.post(CGEventTapLocation::HID);
        up.post(CGEventTapLocation::HID);
        Ok(())
    }
}

fn mac_key_code(key: &str) -> Result<u16, PlatformError> {
    let code = match key.trim().to_ascii_uppercase().as_str() {
        "A" => 0,
        "S" => 1,
        "D" => 2,
        "F" => 3,
        "H" => 4,
        "G" => 5,
        "Z" => 6,
        "X" => 7,
        "C" => 8,
        "V" => 9,
        "B" => 11,
        "Q" => 12,
        "W" => 13,
        "E" => 14,
        "R" => 15,
        "Y" => 16,
        "T" => 17,
        "1" => 18,
        "2" => 19,
        "3" => 20,
        "4" => 21,
        "6" => 22,
        "5" => 23,
        "9" => 25,
        "7" => 26,
        "8" => 28,
        "0" => 29,
        "O" => 31,
        "U" => 32,
        "I" => 34,
        "P" => 35,
        "L" => 37,
        "J" => 38,
        "K" => 40,
        "N" => 45,
        "M" => 46,
        "SPACE" => 49,
        "TAB" => 48,
        "ENTER" => 36,
        "BACKSPACE" => 51,
        "ESCAPE" => 53,
        "LEFT" => 123,
        "RIGHT" => 124,
        "DOWN" => 125,
        "UP" => 126,
        _ => {
            return Err(platform_error(
                "key",
                format!("不支持的 macOS 键位：{key}"),
                false,
            ))
        }
    };
    Ok(code)
}
