## 1. Foundation

- [x] 1.1 Scaffold the Tauri desktop shell and Rust core, then verify the application starts and the development build succeeds on the host platform
- [x] 1.2 Define click configuration, task states, platform results, and cancellation contracts, then verify valid and invalid state transitions with focused unit tests
- [x] 1.3 Define platform adapter boundaries for click injection, pointer capture, permission checks, settings navigation, and global hotkeys, then verify both platform implementations can satisfy the contracts at compile time

## 2. Platform Integration

- [ ] 2.1 Implement the Windows mouse injection adapter with left/right click support and structured failure reporting, then verify clicks and denied-input errors on Windows
- [ ] 2.2 Implement the macOS mouse event adapter with Accessibility permission detection and system-settings navigation, then verify authorized clicks and missing-permission guidance on macOS
- [ ] 2.3 Implement live-pointer capture before every click, then verify moving the pointer changes the click location on both platforms
- [ ] 2.4 Implement configurable native global hotkey registration, conflict reporting, permission retry, and one-activation debouncing, then verify unfocused start/stop behavior on Windows and macOS
- [x] 2.5 Implement Windows single-key injection with key-down/key-up pairing, then verify selected keys repeat and are released on stop
- [x] 2.6 Implement macOS single-key event injection with permission/error handling, then verify selected keys repeat and are released on stop

## 3. Clicker Runtime

- [x] 3.1 Implement the cancellable click loop for finite and continuous tasks, then verify interval execution, exact finite counts, and immediate stop behavior with focused tests
- [x] 3.2 Add watchdog checks, maximum-duration handling, and failure shutdown paths, then verify safety stops prevent further clicks and expose their reasons
- [x] 3.3 Wire the shared task state machine to the start, stop, configuration, and permission UI, then verify each state and invalid-configuration message is visible
- [x] 3.4 Add tray/menu-bar presence, hide-on-close behavior, and local stop actions, then verify the task state remains consistent across window and tray surfaces
- [ ] 3.5 Wire the registered global toggle hotkey to the shared start/stop transitions, then verify stop priority and that registration failure keeps tasks stopped
- [x] 3.6 Extend the shared repetition loop for mouse and keyboard modes, then verify each mode honors interval, count, cancellation, and safety limits

## 4. Packaging and Acceptance

- [x] 4.1 Add Windows and macOS development packaging configuration with required permission metadata, then verify each platform produces an installable application artifact
- [ ] 4.2 Document platform permission setup and recovery messages in the application, then verify a fresh install can reach an actionable ready state on each platform
- [ ] 4.3 Run the end-to-end acceptance matrix for mouse and keyboard modes, foreground/background hotkey control, completion, safety stop, and permission failure, then record results for both platforms
