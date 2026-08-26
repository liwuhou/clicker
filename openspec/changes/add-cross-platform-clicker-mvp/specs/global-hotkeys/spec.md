## Purpose

为连点器提供跨 Windows 和 macOS 的全局开始/停止控制，使用户在应用失去焦点或隐藏到托盘后仍能安全切换点击任务状态。

## ADDED Requirements

### Requirement: User can configure a global toggle hotkey

The application SHALL provide a configurable global hotkey that starts an eligible click task when idle and stops the active task when running.

#### Scenario: Start from another application
- **WHEN** the clicker is configured, permitted, and the user presses the registered hotkey while another application is focused
- **THEN** the clicker SHALL start the configured task without requiring its window to be focused

#### Scenario: Stop from another application
- **WHEN** a click task is running and the user presses the registered hotkey while another application is focused
- **THEN** the clicker SHALL stop issuing clicks without requiring its window to be focused

#### Scenario: Toggle with no eligible task
- **WHEN** the user presses the hotkey while no valid task configuration exists
- **THEN** the application SHALL remain stopped and show why the task cannot start

### Requirement: Global hotkey registration is observable and recoverable

The application SHALL register the configured hotkey at startup or when the setting changes, show its registration state, and report actionable errors when registration fails.

#### Scenario: Hotkey registers successfully
- **WHEN** the configured combination is available and platform requirements are satisfied
- **THEN** the application SHALL show the hotkey as active and accept it while the application is unfocused

#### Scenario: Hotkey conflicts with another application
- **WHEN** the operating system rejects the combination because it is already registered
- **THEN** the application SHALL identify the conflict, keep the task stopped, and allow the user to choose another combination

#### Scenario: Hotkey permission is unavailable
- **WHEN** the platform requires permission for the selected global-hotkey mechanism and that permission is absent
- **THEN** the application SHALL explain the required permission and provide a retry path after the user changes system settings

### Requirement: Hotkey input is safe and deterministic

The application SHALL treat one physical hotkey activation as one state transition and SHALL not start a task while the application is in a stopping or error state.

#### Scenario: Repeated key signal
- **WHEN** the operating system delivers repeated signals for one held hotkey activation
- **THEN** the application SHALL debounce them so they do not cause multiple unintended toggles

#### Scenario: Stop has priority
- **WHEN** a running task receives the global toggle hotkey
- **THEN** the application SHALL prioritize stopping the task over starting a new one

### Requirement: Local stop controls remain available

The global hotkey SHALL not be the sole stop mechanism; the application SHALL keep a visible stop control available while its window or tray/menu-bar surface is accessible.

#### Scenario: Global hotkey is unavailable
- **WHEN** global registration fails or the user has not granted required permission
- **THEN** the application SHALL keep the task stopped and expose the visible stop control and registration error

#### Scenario: User stops from the application surface
- **WHEN** the user activates the visible stop control during a running task
- **THEN** the application SHALL stop the task regardless of the global hotkey registration state
