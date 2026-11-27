use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::config::AppConfig;
use crate::types::{GestureAction, GesturePhase};

/// Resolve base directory: prefer exe directory if it contains `models/` or `config.json`,
/// otherwise fall back to `cwd`.
pub fn resolve_base_dir(exe_dir: Option<&Path>, cwd: &Path) -> PathBuf {
    if let Some(dir) = exe_dir
        && (dir.join("models").exists() || dir.join("config.json").exists())
    {
        return dir.to_path_buf();
    }
    cwd.to_path_buf()
}

/// Folder that holds config.json and models/.
pub fn app_base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    resolve_base_dir(exe_dir.as_deref(), &cwd)
}

/// Return sleep_fps (capped by cfg.fps) when sleeping, else cfg.fps.
pub fn target_fps_for_action(cfg: &AppConfig, action: &GestureAction) -> i32 {
    if action.phase == GesturePhase::Sleeping {
        cfg.sleep_fps.min(cfg.fps)
    } else {
        cfg.fps
    }
}

/// Sleep helper to maintain a target frame rate with minimal CPU usage.
pub struct FrameRateLimiter {
    interval: Duration,
    last_tick: Instant,
}

impl FrameRateLimiter {
    pub fn new(target_fps: i32) -> Result<Self, String> {
        if target_fps <= 0 {
            return Err(format!("target_fps must be > 0, got {target_fps}"));
        }
        Ok(Self {
            interval: Duration::from_secs_f64(1.0 / target_fps as f64),
            last_tick: Instant::now(),
        })
    }

    pub fn set_fps(&mut self, target_fps: i32) -> Result<(), String> {
        if target_fps <= 0 {
            return Err(format!("target_fps must be > 0, got {target_fps}"));
        }
        self.interval = Duration::from_secs_f64(1.0 / target_fps as f64);
        Ok(())
    }

    pub fn interval_secs(&self) -> f64 {
        self.interval.as_secs_f64()
    }

    pub fn wait(&mut self) -> f64 {
        let elapsed = self.last_tick.elapsed();
        if let Some(remaining) = self.interval.checked_sub(elapsed)
            && !remaining.is_zero()
        {
            std::thread::sleep(remaining);
        }
        let new_now = Instant::now();
        let dt = (new_now.duration_since(self.last_tick).as_secs_f64()).max(1e-6);
        self.last_tick = new_now;
        dt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;
    use crate::types::{ActionType, AppMode};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "gesture_scroll_pacing_test_{prefix}_{}_{}",
                std::process::id(),
                seq
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self { path: dir }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn test_base_dir_falls_back_to_cwd_when_exe_dir_has_no_assets() {
        let tmp = TempDir::new("cwd_fallback");
        let exe_dir = tmp.path.join("target").join("release");
        let cwd = tmp.path.join("workspace");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::create_dir_all(&cwd).unwrap();

        assert_eq!(resolve_base_dir(Some(&exe_dir), &cwd), cwd);
    }

    #[test]
    fn test_base_dir_prefers_exe_folder_when_models_or_config_present() {
        let tmp = TempDir::new("exe_dir");
        let exe_dir = tmp.path.join("gesture-scroll");
        let cwd = tmp.path.join("elsewhere");
        fs::create_dir_all(exe_dir.join("models")).unwrap();
        fs::create_dir_all(&cwd).unwrap();

        assert_eq!(resolve_base_dir(Some(&exe_dir), &cwd), exe_dir);

        let exe_dir_cfg = tmp.path.join("gesture-scroll-cfg");
        fs::create_dir_all(&exe_dir_cfg).unwrap();
        fs::write(exe_dir_cfg.join("config.json"), "{}").unwrap();
        assert_eq!(resolve_base_dir(Some(&exe_dir_cfg), &cwd), exe_dir_cfg);
    }

    #[test]
    fn test_sleep_fps_selected_when_asleep_and_normal_fps_when_awake() {
        let cfg = default_config();
        let sleeping_action = GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Sleeping,
            mode: AppMode::Disabled,
            ..Default::default()
        };
        let awake_action = GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Idle,
            mode: AppMode::Enabled,
            ..Default::default()
        };

        assert_eq!(target_fps_for_action(&cfg, &sleeping_action), 10);
        assert_eq!(target_fps_for_action(&cfg, &awake_action), 30);

        let low_fps_cfg = AppConfig {
            fps: 8,
            sleep_fps: 10,
            ..cfg
        };
        assert_eq!(target_fps_for_action(&low_fps_cfg, &sleeping_action), 8);
        assert_eq!(target_fps_for_action(&low_fps_cfg, &awake_action), 8);

        let mut limiter = FrameRateLimiter::new(30).unwrap();
        assert!((limiter.interval_secs() - 1.0 / 30.0).abs() < 1e-9);
        limiter.set_fps(10).unwrap();
        assert!((limiter.interval_secs() - 1.0 / 10.0).abs() < 1e-9);
        assert!(limiter.set_fps(0).is_err());
    }
}
