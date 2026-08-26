## Purpose

为 Windows 和 macOS 用户提供一个可控、可停止、可反馈状态的基础桌面连点器，支持常见点击目标与持续时间配置，并为后续自动化动作扩展保留清晰边界。

## ADDED Requirements

### Requirement: User can configure a mouse or keyboard repetition task

The application SHALL let the user choose mouse or keyboard mode, configure the selected mouse button or one keyboard key, interval, and execution limit before starting a task.

#### Scenario: Configure the live-pointer mouse task
- **WHEN** the user chooses mouse mode with a valid button, interval, and execution limit
- **THEN** the application SHALL show the task as ready and follow the current global pointer position for every click

#### Scenario: Configure the keyboard task
- **WHEN** the user chooses keyboard mode and selects one supported key with a valid interval and execution limit
- **THEN** the application SHALL show the task as ready without requiring a mouse coordinate

#### Scenario: Reject invalid configuration
- **WHEN** the user attempts to start with a non-positive interval, invalid execution limit, or missing keyboard key
- **THEN** the application SHALL refuse to start and identify the invalid setting

### Requirement: Keyboard repetition emits complete key cycles

The application SHALL emit one key-down followed by one key-up for each keyboard repetition, and SHALL stop emitting key events when the task stops or reaches a safety condition.

#### Scenario: Keyboard task repeats
- **WHEN** a keyboard task is running
- **THEN** the application SHALL emit complete key cycles at the configured interval

#### Scenario: Keyboard task stops
- **WHEN** the user stops a keyboard task
- **THEN** the application SHALL not leave the selected key held down and SHALL emit no further key events

### Requirement: User can run a bounded or continuous repetition task

The application SHALL execute the configured mouse clicks or keyboard cycles at the configured interval until the requested count is reached, the user stops the task, or a safety condition stops it.

#### Scenario: Bounded task completes
- **WHEN** a task has a finite repetition count and starts successfully
- **THEN** the application SHALL stop after that number of repetitions and show a completed state

#### Scenario: Continuous task runs
- **WHEN** a task is configured for continuous execution and starts successfully
- **THEN** the application SHALL continue the selected action until an explicit or safety stop occurs

#### Scenario: Task is stopped by the user
- **WHEN** the user activates the stop control during execution
- **THEN** the application SHALL stop issuing mouse or keyboard events and show a stopped state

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
