use crate::model::{ClickConfig, ConfigError, RepeatAction, TaskState, TaskStatus};
use crate::platform::PlatformAdapter;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    InvalidConfiguration(String),
    NotReady(String),
    AlreadyRunning,
    Platform(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfiguration(message)
            | Self::NotReady(message)
            | Self::Platform(message) => f.write_str(message),
            Self::AlreadyRunning => f.write_str("点击任务正在运行"),
        }
    }
}

impl std::error::Error for EngineError {}

struct Shared {
    config: Option<ClickConfig>,
    status: TaskStatus,
    cancel: Option<Arc<AtomicBool>>,
}

pub type StatusSink = Arc<dyn Fn(TaskStatus) + Send + Sync + 'static>;

pub struct ClickerEngine {
    shared: Arc<Mutex<Shared>>,
    platform: Arc<dyn PlatformAdapter>,
    sink: StatusSink,
}

impl ClickerEngine {
    pub fn new(platform: Arc<dyn PlatformAdapter>, sink: StatusSink) -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared {
                config: None,
                status: TaskStatus::default(),
                cancel: None,
            })),
            platform,
            sink,
        }
    }

    pub fn configure(&self, config: ClickConfig) -> Result<TaskStatus, EngineError> {
        config
            .validate()
            .map_err(|error| EngineError::InvalidConfiguration(error.to_string()))?;
        let status = {
            let mut shared = self.shared.lock().expect("clicker state lock poisoned");
            if matches!(
                shared.status.state,
                TaskState::Starting | TaskState::Running | TaskState::Stopping
            ) {
                return Err(EngineError::AlreadyRunning);
            }
            shared.config = Some(config);
            shared.status = TaskStatus {
                state: TaskState::Configured,
                click_count: 0,
                message: None,
            };
            shared.status.clone()
        };
        self.publish(status.clone());
        Ok(status)
    }

    pub fn snapshot(&self) -> TaskStatus {
        self.shared
            .lock()
            .expect("clicker state lock poisoned")
            .status
            .clone()
    }

    pub fn start(&self) -> Result<TaskStatus, EngineError> {
        let cancel = Arc::new(AtomicBool::new(false));
        let config = {
            let mut shared = self.shared.lock().expect("clicker state lock poisoned");
            if matches!(
                shared.status.state,
                TaskState::Starting | TaskState::Running | TaskState::Stopping
            ) {
                return Err(EngineError::AlreadyRunning);
            }
            let config = shared
                .config
                .clone()
                .ok_or_else(|| EngineError::NotReady("请先完成点击配置".into()))?;
            shared.cancel = Some(Arc::clone(&cancel));
            shared.status = TaskStatus {
                state: TaskState::Starting,
                click_count: 0,
                message: Some("正在准备点击任务".into()),
            };
            self.publish(shared.status.clone());
            config
        };

        if let Err(error) = config.validate() {
            return Err(self.fail_start(
                &cancel,
                EngineError::InvalidConfiguration(error.to_string()),
            ));
        }
        if !matches!(
            self.platform.permission_status(),
            crate::model::PermissionStatus::Granted
        ) {
            return Err(self.fail_start(
                &cancel,
                EngineError::NotReady("当前平台没有可用的点击权限".into()),
            ));
        }

        let status = {
            let mut shared = self.shared.lock().expect("clicker state lock poisoned");
            if cancel.load(Ordering::Acquire) || shared.status.state == TaskState::Stopping {
                None
            } else {
                shared.status = TaskStatus {
                    state: TaskState::Running,
                    click_count: 0,
                    message: None,
                };
                Some(shared.status.clone())
            }
        };
        let status = match status {
            Some(status) => status,
            None => return Err(self.fail_start(&cancel, EngineError::NotReady("已停止".into()))),
        };
        self.publish(status);

        let shared = Arc::clone(&self.shared);
        let platform = Arc::clone(&self.platform);
        let sink = Arc::clone(&self.sink);
        thread::spawn(move || {
            let started = Instant::now();
            loop {
                if cancel.load(Ordering::Acquire) {
                    finish(&shared, &sink, TaskState::Stopped, Some("已停止".into()));
                    return;
                }
                if config
                    .max_duration_ms
                    .is_some_and(|limit| started.elapsed() >= Duration::from_millis(limit))
                {
                    finish(
                        &shared,
                        &sink,
                        TaskState::Stopped,
                        Some("达到最大运行时长，已安全停止".into()),
                    );
                    return;
                }
                let action_result = match &config.action {
                    RepeatAction::Mouse { button } => {
                        let point = match platform.current_pointer() {
                            Ok(point) => point,
                            Err(error) => {
                                finish(&shared, &sink, TaskState::Error, Some(error.message));
                                return;
                            }
                        };
                        platform.click(point, *button)
                    }
                    RepeatAction::Keyboard { key } => platform.key_press(key),
                };
                if let Err(error) = action_result {
                    finish(&shared, &sink, TaskState::Error, Some(error.message));
                    return;
                }
                if cancel.load(Ordering::Acquire) {
                    finish(&shared, &sink, TaskState::Stopped, Some("已停止".into()));
                    return;
                }
                let (_click_count, reached_limit, cancelled) = {
                    let mut state = shared.lock().expect("clicker state lock poisoned");
                    if cancel.load(Ordering::Acquire) || state.status.state == TaskState::Stopping {
                        (state.status.click_count, false, true)
                    } else {
                        state.status.click_count += 1;
                        let count = state.status.click_count;
                        (
                            count,
                            config.click_limit.is_some_and(|limit| count >= limit),
                            false,
                        )
                    }
                };
                if cancelled {
                    finish(&shared, &sink, TaskState::Stopped, Some("已停止".into()));
                    return;
                }
                publish_shared(&shared, &sink);
                if reached_limit {
                    finish(&shared, &sink, TaskState::Completed, Some("已完成".into()));
                    return;
                }
                if wait_or_cancel(&cancel, Duration::from_millis(config.interval_ms)) {
                    finish(&shared, &sink, TaskState::Stopped, Some("已停止".into()));
                    return;
                }
            }
        });
        Ok(self.snapshot())
    }

    pub fn stop(&self) -> TaskStatus {
        let status = {
            let mut shared = self.shared.lock().expect("clicker state lock poisoned");
            if matches!(
                shared.status.state,
                TaskState::Starting | TaskState::Running
            ) {
                if let Some(cancel) = &shared.cancel {
                    cancel.store(true, Ordering::Release);
                }
                shared.status.state = TaskState::Stopping;
                shared.status.message = Some("正在停止".into());
            }
            shared.status.clone()
        };
        self.publish(status.clone());
        status
    }
    fn fail_start(&self, cancel: &Arc<AtomicBool>, error: EngineError) -> EngineError {
        if cancel.load(Ordering::Acquire) {
            finish(
                &self.shared,
                &self.sink,
                TaskState::Stopped,
                Some("已停止".into()),
            );
            EngineError::NotReady("已停止".into())
        } else {
            finish(
                &self.shared,
                &self.sink,
                TaskState::Error,
                Some(error.to_string()),
            );
            error
        }
    }

    fn publish(&self, status: TaskStatus) {
        (self.sink)(status);
    }
}

fn publish_shared(shared: &Arc<Mutex<Shared>>, sink: &StatusSink) {
    let status = shared
        .lock()
        .expect("clicker state lock poisoned")
        .status
        .clone();
    sink(status);
}

fn finish(
    shared: &Arc<Mutex<Shared>>,
    sink: &StatusSink,
    state: TaskState,
    message: Option<String>,
) {
    let status = {
        let mut shared = shared.lock().expect("clicker state lock poisoned");
        let cancelled = shared
            .cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Acquire))
            || shared.status.state == TaskState::Stopping;
        let final_state = if cancelled { TaskState::Stopped } else { state };
        let final_message = if cancelled {
            Some("已停止".into())
        } else {
            message
        };
        shared.cancel = None;
        shared.status.state = final_state;
        shared.status.message = final_message;
        shared.status.clone()
    };
    sink(status);
}

fn wait_or_cancel(cancel: &AtomicBool, duration: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < duration {
        if cancel.load(Ordering::Acquire) {
            return true;
        }
        thread::sleep(Duration::from_millis(
            duration.min(Duration::from_millis(10)).as_millis() as u64,
        ));
    }
    cancel.load(Ordering::Acquire)
}

impl From<ConfigError> for EngineError {
    fn from(error: ConfigError) -> Self {
        Self::InvalidConfiguration(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MouseButton, PermissionStatus, PlatformError, Point, RepeatAction};
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64};
    use std::sync::{Arc, Mutex, Weak};

    struct FakePlatform {
        clicks: Arc<AtomicU64>,
    }

    impl PlatformAdapter for FakePlatform {
        fn permission_status(&self) -> PermissionStatus {
            PermissionStatus::Granted
        }
        fn open_permission_settings(&self) -> Result<(), PlatformError> {
            Ok(())
        }
        fn current_pointer(&self) -> Result<Point, PlatformError> {
            Ok(Point { x: 10, y: 20 })
        }
        fn click(&self, _point: Point, _button: MouseButton) -> Result<(), PlatformError> {
            self.clicks.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn key_press(&self, _key: &str) -> Result<(), PlatformError> {
            self.clicks.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    fn config(limit: Option<u64>) -> ClickConfig {
        ClickConfig {
            action: RepeatAction::Mouse {
                button: MouseButton::Left,
            },
            interval_ms: 5,
            click_limit: limit,
            max_duration_ms: Some(500),
        }
    }

    #[test]
    fn rejects_zero_interval() {
        let mut value = config(Some(1));
        value.interval_ms = 0;
        assert!(value.validate().is_err());
    }

    #[test]
    fn completes_finite_task() {
        let clicks = Arc::new(AtomicU64::new(0));
        let platform = Arc::new(FakePlatform {
            clicks: Arc::clone(&clicks),
        });
        let engine = ClickerEngine::new(platform, Arc::new(|_| {}));
        engine.configure(config(Some(3))).unwrap();
        engine.start().unwrap();
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Completed {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(clicks.load(Ordering::Relaxed), 3);
        assert_eq!(engine.snapshot().state, TaskState::Completed);
    }

    #[test]
    fn repeats_keyboard_key() {
        let presses = Arc::new(AtomicU64::new(0));
        let platform = Arc::new(FakePlatform {
            clicks: Arc::clone(&presses),
        });
        let engine = ClickerEngine::new(platform, Arc::new(|_| {}));
        let mut value = config(Some(2));
        value.action = RepeatAction::Keyboard {
            key: "SPACE".into(),
        };
        engine.configure(value).unwrap();
        engine.start().unwrap();
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Completed {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(presses.load(Ordering::Relaxed), 2);
        assert_eq!(engine.snapshot().state, TaskState::Completed);
    }

    #[test]
    fn stop_cancels_continuous_task() {
        let clicks = Arc::new(AtomicU64::new(0));
        let platform = Arc::new(FakePlatform {
            clicks: Arc::clone(&clicks),
        });
        let engine = ClickerEngine::new(platform, Arc::new(|_| {}));
        engine.configure(config(None)).unwrap();
        engine.start().unwrap();
        thread::sleep(Duration::from_millis(20));
        engine.stop();
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Stopped {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(engine.snapshot().state, TaskState::Stopped);
        let count = clicks.load(Ordering::Relaxed);
        thread::sleep(Duration::from_millis(20));
        assert_eq!(clicks.load(Ordering::Relaxed), count);
    }

    struct MovingPointerPlatform {
        next_x: AtomicI32,
        points: Arc<Mutex<Vec<Point>>>,
    }

    impl PlatformAdapter for MovingPointerPlatform {
        fn permission_status(&self) -> PermissionStatus {
            PermissionStatus::Granted
        }
        fn open_permission_settings(&self) -> Result<(), PlatformError> {
            Ok(())
        }
        fn current_pointer(&self) -> Result<Point, PlatformError> {
            Ok(Point {
                x: self.next_x.fetch_add(1, Ordering::Relaxed),
                y: 20,
            })
        }
        fn click(&self, point: Point, _button: MouseButton) -> Result<(), PlatformError> {
            self.points
                .lock()
                .expect("points lock poisoned")
                .push(point);
            Ok(())
        }
        fn key_press(&self, _key: &str) -> Result<(), PlatformError> {
            Ok(())
        }
    }

    #[test]
    fn reads_pointer_before_each_click() {
        let points = Arc::new(Mutex::new(Vec::new()));
        let platform = Arc::new(MovingPointerPlatform {
            next_x: AtomicI32::new(10),
            points: Arc::clone(&points),
        });
        let engine = ClickerEngine::new(platform, Arc::new(|_| {}));
        engine.configure(config(Some(3))).unwrap();
        engine.start().unwrap();
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Completed {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            points.lock().expect("points lock poisoned").as_slice(),
            &[
                Point { x: 10, y: 20 },
                Point { x: 11, y: 20 },
                Point { x: 12, y: 20 },
            ]
        );
    }

    struct SlowPointerPlatform {
        entered: Arc<AtomicBool>,
        release: Arc<AtomicBool>,
        clicks: Arc<AtomicU64>,
    }

    impl PlatformAdapter for SlowPointerPlatform {
        fn permission_status(&self) -> PermissionStatus {
            PermissionStatus::Granted
        }
        fn open_permission_settings(&self) -> Result<(), PlatformError> {
            Ok(())
        }
        fn current_pointer(&self) -> Result<Point, PlatformError> {
            self.entered.store(true, Ordering::Release);
            while !self.release.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(1));
            }
            Ok(Point { x: 10, y: 20 })
        }
        fn click(&self, _point: Point, _button: MouseButton) -> Result<(), PlatformError> {
            self.clicks.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn key_press(&self, _key: &str) -> Result<(), PlatformError> {
            Ok(())
        }
    }

    #[test]
    fn concurrent_start_reserves_one_run() {
        let entered = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        let clicks = Arc::new(AtomicU64::new(0));
        let platform = Arc::new(SlowPointerPlatform {
            entered: Arc::clone(&entered),
            release: Arc::clone(&release),
            clicks: Arc::clone(&clicks),
        });
        let engine = Arc::new(ClickerEngine::new(platform, Arc::new(|_| {})));
        let value = config(Some(1));
        engine.configure(value).unwrap();

        let first = Arc::clone(&engine);
        let handle = thread::spawn(move || first.start());
        while !entered.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(engine.start().unwrap_err(), EngineError::AlreadyRunning);
        release.store(true, Ordering::Release);
        assert!(handle.join().unwrap().is_ok());
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Completed {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(clicks.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn stop_wins_over_completion() {
        let clicks = Arc::new(AtomicU64::new(0));
        let owner: Arc<Mutex<Option<Weak<ClickerEngine>>>> = Arc::new(Mutex::new(None));
        let stop_once = Arc::new(AtomicBool::new(false));
        let sink_owner = Arc::clone(&owner);
        let sink_stop_once = Arc::clone(&stop_once);
        let sink: StatusSink = Arc::new(move |status| {
            if status.click_count == 1 && !sink_stop_once.swap(true, Ordering::AcqRel) {
                if let Some(engine) = sink_owner
                    .lock()
                    .expect("owner lock poisoned")
                    .as_ref()
                    .and_then(Weak::upgrade)
                {
                    engine.stop();
                }
            }
        });
        let platform = Arc::new(FakePlatform { clicks });
        let engine = Arc::new(ClickerEngine::new(platform, sink));
        *owner.lock().expect("owner lock poisoned") = Some(Arc::downgrade(&engine));
        engine.configure(config(Some(1))).unwrap();
        engine.start().unwrap();
        for _ in 0..50 {
            if engine.snapshot().state == TaskState::Stopped {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(engine.snapshot().state, TaskState::Stopped);
    }
}
