use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum RepeatAction {
    Mouse { button: MouseButton },
    Keyboard { key: String },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ClickConfig {
    pub action: RepeatAction,
    pub interval_ms: u64,
    pub click_limit: Option<u64>,
    pub max_duration_ms: Option<u64>,
}

impl ClickConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if matches!(&self.action, RepeatAction::Keyboard { key } if key.trim().is_empty()) {
            return Err(ConfigError::MissingKeyboardKey);
        }
        if self.interval_ms == 0 {
            return Err(ConfigError::InvalidInterval);
        }
        if matches!(self.click_limit, Some(0)) {
            return Err(ConfigError::InvalidClickLimit);
        }
        if matches!(self.max_duration_ms, Some(0)) {
            return Err(ConfigError::InvalidMaxDuration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    Idle,
    Configured,
    Starting,
    Running,
    Stopping,
    Completed,
    Stopped,
    Error,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskStatus {
    pub state: TaskState,
    pub click_count: u64,
    pub message: Option<String>,
}

impl Default for TaskStatus {
    fn default() -> Self {
        Self {
            state: TaskState::Idle,
            click_count: 0,
            message: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PermissionStatus {
    Granted,
    Missing {
        reason: String,
        #[serde(rename = "settingsUrl")]
        settings_url: Option<String>,
    },
    Unsupported {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PlatformError {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}

impl PlatformError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, recoverable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            recoverable,
        }
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for PlatformError {}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub modifiers: u32,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyStatus {
    Unregistered,
    Active {
        binding: HotkeyBinding,
    },
    Conflict {
        binding: HotkeyBinding,
    },
    PermissionMissing {
        binding: HotkeyBinding,
        reason: String,
    },
    Error {
        binding: HotkeyBinding,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppSnapshot {
    pub task: TaskStatus,
    pub config: Option<ClickConfig>,
    pub permission: PermissionStatus,
    pub hotkey: HotkeyStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    InvalidInterval,
    InvalidClickLimit,
    InvalidMaxDuration,
    MissingKeyboardKey,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidInterval => "点击间隔必须大于 0 毫秒",
            Self::InvalidClickLimit => "点击次数必须大于 0",
            Self::InvalidMaxDuration => "最大运行时长必须大于 0 毫秒",
            Self::MissingKeyboardKey => "请选择一个键盘键位",
        };
        f.write_str(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_payload_uses_stable_camel_case_shapes() {
        let task = serde_json::to_value(TaskStatus {
            state: TaskState::Running,
            click_count: 4,
            message: None,
        })
        .unwrap();
        assert_eq!(task["clickCount"], 4);
        assert_eq!(task["state"], "running");

        let missing = serde_json::to_value(PermissionStatus::Missing {
            reason: "需要辅助功能权限".into(),
            settings_url: Some("settings://accessibility".into()),
        })
        .unwrap();
        assert_eq!(missing["status"], "missing");
        assert_eq!(missing["reason"], "需要辅助功能权限");
        assert_eq!(missing["settingsUrl"], "settings://accessibility");
    }
}
impl std::error::Error for ConfigError {}
