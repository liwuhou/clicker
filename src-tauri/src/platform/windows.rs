use super::platform_error;
use crate::model::{MouseButton, PermissionStatus, PlatformError, Point};
use crate::platform::PlatformAdapter;
use std::mem::size_of;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

pub struct WindowsPlatform;

impl PlatformAdapter for WindowsPlatform {
    fn permission_status(&self) -> PermissionStatus {
        PermissionStatus::Granted
    }

    fn open_permission_settings(&self) -> Result<(), PlatformError> {
        Ok(())
    }

    fn current_pointer(&self) -> Result<Point, PlatformError> {
        let mut point = POINT { x: 0, y: 0 };
        let success = unsafe { GetCursorPos(&mut point) };
        if success == 0 {
            return Err(platform_error("pointer", "无法读取 Windows 指针位置", true));
        }
        Ok(Point {
            x: point.x,
            y: point.y,
        })
    }

    fn click(&self, point: Point, button: MouseButton) -> Result<(), PlatformError> {
        let moved = unsafe { SetCursorPos(point.x, point.y) };
        if moved == 0 {
            return Err(platform_error(
                "pointer",
                "无法移动到 Windows 点击位置",
                true,
            ));
        }
        let (down, up) = match button {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        };
        let events = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: down,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: up,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let sent = unsafe {
            SendInput(
                events.len() as u32,
                events.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if sent != events.len() as u32 {
            return Err(platform_error("click", "Windows 拒绝了鼠标输入事件", true));
        }
        Ok(())
    }

    fn key_press(&self, key: &str) -> Result<(), PlatformError> {
        let virtual_key = windows_virtual_key(key)?;
        let events = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: virtual_key,
                        wScan: 0,
                        dwFlags: 0,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: virtual_key,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let sent = unsafe {
            SendInput(
                events.len() as u32,
                events.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if sent != events.len() as u32 {
            return Err(platform_error("key", "Windows 拒绝了键盘输入事件", true));
        }
        Ok(())
    }
}

fn windows_virtual_key(key: &str) -> Result<u16, PlatformError> {
    let normalized = key.trim().to_ascii_uppercase();
    let value = match normalized.as_str() {
        "SPACE" => 0x20,
        "ENTER" => 0x0D,
        "TAB" => 0x09,
        "BACKSPACE" => 0x08,
        "ESCAPE" => 0x1B,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        _ if normalized.len() == 1 && (b'A'..=b'Z').contains(&normalized.as_bytes()[0]) => {
            normalized.as_bytes()[0] as u16
        }
        _ if normalized.len() == 1 && (b'0'..=b'9').contains(&normalized.as_bytes()[0]) => {
            normalized.as_bytes()[0] as u16
        }
        _ if normalized.starts_with('F')
            && normalized[1..].parse::<u16>().is_ok()
            && (1..=12).contains(&normalized[1..].parse::<u16>().unwrap()) =>
        {
            0x70 + normalized[1..].parse::<u16>().unwrap() - 1
        }
        _ => {
            return Err(platform_error(
                "key",
                format!("不支持的 Windows 键位：{key}"),
                false,
            ))
        }
    };
    Ok(value)
}
