## Purpose

为 Windows 和 macOS 用户提供一个可控、可停止、可反馈状态的基础桌面连点器，支持常见点击目标与持续时间配置，并为后续自动化动作扩展保留清晰边界。

## ADDED Requirements

### Requirement: User can configure a click operation

The application SHALL let the user select the click target mode, mouse button, interval, and execution limit before starting a task.

#### Scenario: Configure a fixed-coordinate task
- **WHEN** the user selects fixed-coordinate mode and records a screen position
- **THEN** the application SHALL display the selected position and use it for subsequent clicks

#### Scenario: Configure a current-pointer task
- **WHEN** the user selects current-pointer mode and starts a task
- **THEN** the application SHALL click at the pointer position captured for that task

#### Scenario: Reject invalid configuration
- **WHEN** the user attempts to start with a non-positive interval or invalid execution limit
- **THEN** the application SHALL refuse to start and identify the invalid setting

### Requirement: User can run a bounded or continuous click task

The application SHALL execute clicks at the configured interval until the requested count is reached, the user stops the task, or a safety condition stops it.

#### Scenario: Bounded task completes
- **WHEN** a task has a finite click count and starts successfully
- **THEN** the application SHALL stop after that number of clicks and show a completed state

#### Scenario: Continuous task runs
- **WHEN** a task is configured for continuous execution and starts successfully
- **THEN** the application SHALL continue clicking until an explicit or safety stop occurs

#### Scenario: Task is stopped by the user
- **WHEN** the user activates the stop control during execution
- **THEN** the application SHALL stop issuing further clicks and show a stopped state

### Requirement: Application exposes reliable task state

The application SHALL clearly distinguish idle, configured, running, completed, stopped, and error states, and SHALL keep the stop control available while a task is running.

#### Scenario: Running state is visible
- **WHEN** a click task begins
- **THEN** the application SHALL show that it is running and expose the configured task summary

#### Scenario: Execution fails
- **WHEN** the platform rejects a click operation or the task encounters an unrecoverable error
- **THEN** the application SHALL stop the task and present an actionable error state

### Requirement: Application prevents uncontrolled clicking

The application SHALL provide a stop path independent of normal task completion and SHALL stop the task when its execution loop becomes invalid or exceeds a configured safety limit.

#### Scenario: Safety condition is reached
- **WHEN** a running task reaches a configured maximum duration or detects an invalid execution state
- **THEN** the application SHALL stop issuing clicks and explain the safety stop

#### Scenario: Application becomes unavailable
- **WHEN** the application cannot maintain the task's required runtime state
- **THEN** the application SHALL stop the click task rather than continue without state control

### Requirement: Application reports platform permission state

The application SHALL identify whether the current platform permits click injection and SHALL provide a path to the relevant system settings when permission is missing.

#### Scenario: Permission is missing
- **WHEN** the application detects that click injection is unavailable
- **THEN** it SHALL prevent task start, explain the required permission, and provide system-settings guidance

#### Scenario: Permission is granted
- **WHEN** required platform permission becomes available
- **THEN** the application SHALL refresh the state and allow the user to start a task
