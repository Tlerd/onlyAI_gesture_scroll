use std::path::Path;

use serde::{Deserialize, Serialize};

/// Configuration parameters for gesture-scroll.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub sensitivity: f64,
    pub deadzone: f64,
    pub camera_index: i32,
    pub fps: i32,
    pub smoothing_alpha: f64,
    pub palm_hold_seconds: f64,
    pub swipe_threshold: f64,
    pub swipe_window_seconds: f64,
    pub swipe_cooldown_seconds: f64,
    pub invert_scroll: bool,
    pub flip_horizontal: bool,
    pub preview_width: i32,
    pub preview_height: i32,
    pub pose_debounce_frames: i32,
    pub palm_stability_threshold: f64,
    pub gesture_mode: String,
    pub mode_select_hold_s: f64,
    pub mode_exit_hold_s: f64,
    pub fist_grace_s: f64,
    pub mode_timeout_s: f64,
    pub arrow_threshold: f64,
    pub wake_hold_s: f64,
    pub sleep_after_idle_s: f64,
    pub sleep_fist_hold_s: f64,
    pub sleep_fps: i32,
    pub bunch_ratio: f64,
    pub clutch_hold_s: f64,
    pub esc_touch_ratio: f64,
    pub esc_spread_ratio: f64,
    pub esc_window_s: f64,
    pub landmark_min_cutoff: f64,
    pub landmark_beta: f64,
    pub pinch_close_ratio: f64,
    pub pinch_open_ratio: f64,
    pub pinch_ambiguity_margin: f64,
    pub pinch_sensitivity: f64,
    pub pinch_max_speed: f64,
    pub lost_hand_grace_s: f64,
    pub step_timeout_s: f64,
    pub pinch_min_hand_size: f64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            sensitivity: 18.0,
            deadzone: 0.04,
            camera_index: 0,
            fps: 30,
            smoothing_alpha: 0.35,
            palm_hold_seconds: 1.0,
            swipe_threshold: 0.22,
            swipe_window_seconds: 0.35,
            swipe_cooldown_seconds: 0.8,
            invert_scroll: false,
            flip_horizontal: true,
            preview_width: 320,
            preview_height: 240,
            pose_debounce_frames: 2,
            palm_stability_threshold: 0.06,
            gesture_mode: "modes".to_string(),
            mode_select_hold_s: 1.0,
            mode_exit_hold_s: 0.3,
            fist_grace_s: 0.2,
            mode_timeout_s: 0.0,
            arrow_threshold: 0.08,
            wake_hold_s: 1.0,
            sleep_after_idle_s: 10.0,
            sleep_fist_hold_s: 1.0,
            sleep_fps: 10,
            bunch_ratio: 0.25,
            clutch_hold_s: 1.0,
            esc_touch_ratio: 0.30,
            esc_spread_ratio: 0.55,
            esc_window_s: 1.5,
            landmark_min_cutoff: 0.5,
            landmark_beta: 10.0,
            pinch_close_ratio: 0.35,
            pinch_open_ratio: 0.45,
            pinch_ambiguity_margin: 0.15,
            pinch_sensitivity: 12.0,
            pinch_max_speed: 12.0,
            lost_hand_grace_s: 0.3,
            step_timeout_s: 2.0,
            pinch_min_hand_size: 0.03,
        }
    }
}

/// Return a validated default AppConfig instance.
pub fn default_config() -> AppConfig {
    AppConfig::default()
}

fn require_gt(val: f64, bound: f64, name: &str) -> Result<(), String> {
    if !val.is_finite() || val <= bound {
        return Err(format!("{name} must be > {bound}, got {val}"));
    }
    Ok(())
}

fn require_ge(val: f64, bound: f64, name: &str) -> Result<(), String> {
    if !val.is_finite() || val < bound {
        return Err(format!("{name} must be >= {bound}, got {val}"));
    }
    Ok(())
}

/// Validate configuration ranges and return an error on invalid values.
pub fn validate_config(cfg: &AppConfig) -> Result<AppConfig, String> {
    require_gt(cfg.sensitivity, 0.0, "sensitivity")?;
    require_ge(cfg.deadzone, 0.0, "deadzone")?;
    if cfg.camera_index < 0 {
        return Err(format!(
            "camera_index must be >= 0, got {}",
            cfg.camera_index
        ));
    }
    if cfg.fps <= 0 {
        return Err(format!("fps must be > 0, got {}", cfg.fps));
    }
    if !cfg.smoothing_alpha.is_finite() || cfg.smoothing_alpha <= 0.0 || cfg.smoothing_alpha > 1.0 {
        return Err(format!(
            "smoothing_alpha must be in (0, 1], got {}",
            cfg.smoothing_alpha
        ));
    }
    require_gt(cfg.palm_hold_seconds, 0.0, "palm_hold_seconds")?;
    require_gt(cfg.swipe_threshold, 0.0, "swipe_threshold")?;
    require_gt(cfg.swipe_window_seconds, 0.0, "swipe_window_seconds")?;
    require_ge(cfg.swipe_cooldown_seconds, 0.0, "swipe_cooldown_seconds")?;
    if cfg.preview_width <= 0 || cfg.preview_height <= 0 {
        return Err(format!(
            "preview dimensions must be > 0, got {}x{}",
            cfg.preview_width, cfg.preview_height
        ));
    }
    if cfg.pose_debounce_frames < 0 {
        return Err(format!(
            "pose_debounce_frames must be >= 0, got {}",
            cfg.pose_debounce_frames
        ));
    }
    require_gt(
        cfg.palm_stability_threshold,
        0.0,
        "palm_stability_threshold",
    )?;
    if !matches!(cfg.gesture_mode.as_str(), "modes" | "pinch" | "classic") {
        return Err(format!(
            "gesture_mode must be 'modes', 'pinch', or 'classic', got {:?}",
            cfg.gesture_mode
        ));
    }
    require_gt(cfg.mode_select_hold_s, 0.0, "mode_select_hold_s")?;
    require_gt(cfg.mode_exit_hold_s, 0.0, "mode_exit_hold_s")?;
    require_ge(cfg.mode_timeout_s, 0.0, "mode_timeout_s (0 = never)")?;
    require_gt(cfg.arrow_threshold, 0.0, "arrow_threshold")?;
    require_gt(cfg.wake_hold_s, 0.0, "wake_hold_s")?;
    require_ge(cfg.fist_grace_s, 0.0, "fist_grace_s")?;
    require_ge(cfg.sleep_after_idle_s, 0.0, "sleep_after_idle_s")?;
    require_gt(cfg.sleep_fist_hold_s, 0.0, "sleep_fist_hold_s")?;
    if cfg.sleep_fps <= 0 {
        return Err(format!("sleep_fps must be > 0, got {}", cfg.sleep_fps));
    }
    require_gt(cfg.bunch_ratio, 0.0, "bunch_ratio")?;
    require_gt(cfg.clutch_hold_s, 0.0, "clutch_hold_s")?;
    require_gt(cfg.esc_touch_ratio, 0.0, "esc_touch_ratio")?;
    if !cfg.esc_spread_ratio.is_finite() || cfg.esc_spread_ratio <= cfg.esc_touch_ratio {
        return Err(format!(
            "esc_spread_ratio must be > esc_touch_ratio ({}), got {}",
            cfg.esc_touch_ratio, cfg.esc_spread_ratio
        ));
    }
    require_gt(cfg.esc_window_s, 0.0, "esc_window_s")?;
    require_gt(cfg.landmark_min_cutoff, 0.0, "landmark_min_cutoff")?;
    require_ge(cfg.landmark_beta, 0.0, "landmark_beta")?;
    require_gt(cfg.pinch_close_ratio, 0.0, "pinch_close_ratio")?;
    if !cfg.pinch_open_ratio.is_finite() || cfg.pinch_open_ratio <= cfg.pinch_close_ratio {
        return Err(format!(
            "pinch_open_ratio must be > pinch_close_ratio ({}), got {}",
            cfg.pinch_close_ratio, cfg.pinch_open_ratio
        ));
    }
    require_ge(cfg.pinch_ambiguity_margin, 0.0, "pinch_ambiguity_margin")?;
    require_gt(cfg.pinch_sensitivity, 0.0, "pinch_sensitivity")?;
    require_gt(cfg.pinch_max_speed, 0.0, "pinch_max_speed")?;
    require_ge(cfg.lost_hand_grace_s, 0.0, "lost_hand_grace_s")?;
    require_gt(cfg.step_timeout_s, 0.0, "step_timeout_s")?;
    require_gt(cfg.pinch_min_hand_size, 0.0, "pinch_min_hand_size")?;
    Ok(cfg.clone())
}

/// Load config JSON from path, merging missing fields with defaults.
pub fn load_config(path: &Path) -> Result<AppConfig, String> {
    if !path.exists() {
        return Ok(default_config());
    }

    let raw_text = std::fs::read_to_string(path)
        .map_err(|exc| format!("Failed to read config file '{}': {exc}", path.display()))?;
    let raw_value: serde_json::Value = serde_json::from_str(&raw_text)
        .map_err(|exc| format!("Invalid JSON in config file '{}': {exc}", path.display()))?;

    if !raw_value.is_object() {
        return Err(format!(
            "Config file '{}' must contain a JSON object at top level.",
            path.display()
        ));
    }

    let cfg: AppConfig = serde_json::from_value(raw_value)
        .map_err(|exc| format!("Invalid config value in '{}': {exc}", path.display()))?;
    validate_config(&cfg)
}

/// Ensure configured gesture_mode is supported in Rust ("modes").
pub fn ensure_supported_gesture_mode(cfg: &AppConfig) -> Result<(), String> {
    if cfg.gesture_mode == "modes" {
        Ok(())
    } else {
        Err(format!(
            "Unsupported gesture_mode {:?}: Rust port only supports 'modes'.",
            cfg.gesture_mode
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "gesture_scroll_test_{prefix}_{}_{}",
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

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn test_load_missing_file_uses_defaults() {
        let tmp = TempDir::new("missing");
        let missing = tmp.path.join("does_not_exist.json");
        let cfg = load_config(&missing).expect("missing file should return defaults");
        assert_eq!(cfg, default_config());
    }

    #[test]
    fn test_load_partial_json_merges_defaults() {
        let tmp = TempDir::new("partial");
        let cfg_path = tmp.path.join("config.json");
        fs::write(
            &cfg_path,
            r#"{"sensitivity": 25.0, "invert_scroll": true, "sleep_after_idle_s": 10}"#,
        )
        .unwrap();

        let cfg = load_config(&cfg_path).unwrap();
        let expected_default = default_config();

        assert!(approx_eq(cfg.sensitivity, 25.0));
        assert!(cfg.invert_scroll);
        assert!(approx_eq(cfg.sleep_after_idle_s, 10.0));
        assert!(approx_eq(cfg.deadzone, expected_default.deadzone));
        assert_eq!(cfg.fps, expected_default.fps);
        assert!(approx_eq(
            cfg.smoothing_alpha,
            expected_default.smoothing_alpha
        ));
    }

    #[test]
    fn test_validate_rejects_invalid_values() {
        let mut cases: Vec<AppConfig> = Vec::new();
        macro_rules! push_case {
            ($field:ident = $val:expr) => {{
                let mut c = default_config();
                c.$field = $val;
                cases.push(c);
            }};
        }
        push_case!(fps = 0);
        push_case!(fps = -5);
        push_case!(deadzone = -0.01);
        push_case!(smoothing_alpha = 0.0);
        push_case!(smoothing_alpha = -0.2);
        push_case!(smoothing_alpha = 1.5);
        push_case!(sensitivity = 0.0);
        push_case!(palm_hold_seconds = 0.0);
        push_case!(swipe_threshold = 0.0);
        push_case!(swipe_window_seconds = 0.0);
        push_case!(swipe_cooldown_seconds = -0.1);
        push_case!(camera_index = -1);
        push_case!(preview_width = 0);
        push_case!(preview_height = -100);

        assert_eq!(cases.len(), 14);
        for cfg in cases {
            assert!(validate_config(&cfg).is_err(), "expected invalid: {cfg:?}");
        }
    }

    #[test]
    fn test_malformed_json_raises_clear_error() {
        let tmp = TempDir::new("malformed");
        let bad_path = tmp.path.join("bad_config.json");
        fs::write(&bad_path, "{not valid json").unwrap();

        let err = load_config(&bad_path).expect_err("malformed json must error");
        assert!(err.contains("bad_config.json"), "unexpected error: {err}");
    }

    #[test]
    fn test_default_gesture_mode_is_modes() {
        let cfg = default_config();
        assert_eq!(cfg.gesture_mode, "modes");
        assert!(approx_eq(cfg.pinch_ambiguity_margin, 0.15));
        assert!(approx_eq(cfg.mode_select_hold_s, 1.0));
        assert!(approx_eq(cfg.mode_exit_hold_s, 0.3));
        assert!(approx_eq(cfg.mode_timeout_s, 0.0));
        assert!(approx_eq(cfg.arrow_threshold, 0.08));
        assert!(approx_eq(cfg.wake_hold_s, 1.0));
        assert!(approx_eq(cfg.sleep_after_idle_s, 10.0));
        assert!(approx_eq(cfg.sleep_fist_hold_s, 1.0));
        assert_eq!(cfg.sleep_fps, 10);
        assert!(approx_eq(cfg.bunch_ratio, 0.25));
        assert!(approx_eq(cfg.clutch_hold_s, 1.0));
        assert!(approx_eq(cfg.esc_touch_ratio, 0.30));
        assert!(approx_eq(cfg.esc_spread_ratio, 0.55));
        assert!(approx_eq(cfg.landmark_min_cutoff, 0.5));
    }

    #[test]
    fn test_validate_rejects_invalid_gesture_mode_and_pinch_thresholds() {
        let mut cases: Vec<AppConfig> = Vec::new();
        macro_rules! push_case {
            ($field:ident = $val:expr) => {{
                let mut c = default_config();
                c.$field = $val;
                cases.push(c);
            }};
        }
        push_case!(gesture_mode = "invalid".to_string());
        push_case!(pinch_close_ratio = 0.0);
        push_case!(pinch_close_ratio = -0.1);
        push_case!(pinch_open_ratio = 0.35);
        push_case!(pinch_open_ratio = 0.2);
        push_case!(pinch_ambiguity_margin = -0.01);
        push_case!(pinch_sensitivity = 0.0);
        push_case!(pinch_max_speed = 0.0);
        push_case!(lost_hand_grace_s = -0.05);
        push_case!(step_timeout_s = 0.0);
        push_case!(pinch_min_hand_size = 0.0);

        assert_eq!(cases.len(), 11);
        for cfg in cases {
            assert!(validate_config(&cfg).is_err(), "expected invalid: {cfg:?}");
        }
    }

    #[test]
    fn test_load_config_ignores_legacy_horizontal_and_tilt_keys() {
        let tmp = TempDir::new("legacy_tilt");
        let cfg_path = tmp.path.join("legacy_config.json");
        fs::write(
            &cfg_path,
            r#"{
                "pinch_horizontal_tolerance_deg": 20.0,
                "pinch_tilt_threshold_deg": 25.0,
                "pinch_close_ratio": 0.30,
                "sensitivity": 22.0
            }"#,
        )
        .unwrap();

        let cfg = load_config(&cfg_path).unwrap();
        assert!(approx_eq(cfg.pinch_close_ratio, 0.30));
        assert!(approx_eq(cfg.sensitivity, 22.0));
        assert!(approx_eq(cfg.pinch_ambiguity_margin, 0.15));
    }

    #[test]
    fn test_create_gesture_engine_selects_by_mode() {
        let modes_cfg = default_config();
        assert!(ensure_supported_gesture_mode(&modes_cfg).is_ok());

        let pinch_cfg = AppConfig {
            gesture_mode: "pinch".to_string(),
            ..default_config()
        };
        let err_pinch = ensure_supported_gesture_mode(&pinch_cfg)
            .expect_err("pinch mode is unsupported in Rust port");
        assert!(err_pinch.contains("pinch"));

        let classic_cfg = AppConfig {
            gesture_mode: "classic".to_string(),
            ..default_config()
        };
        let err_classic = ensure_supported_gesture_mode(&classic_cfg)
            .expect_err("classic mode is unsupported in Rust port");
        assert!(err_classic.contains("classic"));
    }

    #[test]
    fn test_validate_rejects_invalid_modes_thresholds() {
        let mut cases: Vec<AppConfig> = Vec::new();
        macro_rules! push_case {
            ($field:ident = $val:expr) => {{
                let mut c = default_config();
                c.$field = $val;
                cases.push(c);
            }};
        }
        push_case!(mode_select_hold_s = 0.0);
        push_case!(mode_select_hold_s = -0.1);
        push_case!(mode_exit_hold_s = 0.0);
        push_case!(mode_exit_hold_s = -0.1);
        push_case!(mode_timeout_s = -1.0);
        push_case!(arrow_threshold = 0.0);
        push_case!(arrow_threshold = -0.05);
        push_case!(wake_hold_s = 0.0);
        push_case!(wake_hold_s = -0.1);
        push_case!(sleep_after_idle_s = -0.1);
        push_case!(sleep_fist_hold_s = 0.0);
        push_case!(sleep_fist_hold_s = -0.1);
        push_case!(sleep_fps = 0);
        push_case!(sleep_fps = -1);
        push_case!(bunch_ratio = 0.0);
        push_case!(bunch_ratio = -0.1);
        push_case!(clutch_hold_s = 0.0);
        push_case!(clutch_hold_s = -0.1);
        push_case!(esc_touch_ratio = 0.0);
        push_case!(esc_spread_ratio = 0.2);
        push_case!(esc_window_s = 0.0);
        push_case!(landmark_min_cutoff = 0.0);
        push_case!(landmark_beta = -1.0);
        push_case!(fist_grace_s = -0.1);

        assert_eq!(cases.len(), 24);
        for cfg in cases {
            assert!(validate_config(&cfg).is_err(), "expected invalid: {cfg:?}");
        }
    }

    #[test]
    fn test_load_old_config_json_without_modes_keys() {
        let tmp = TempDir::new("old_no_mode");
        let old_no_mode = tmp.path.join("old_no_mode.json");
        fs::write(
            &old_no_mode,
            r#"{"pinch_close_ratio": 0.32, "sensitivity": 20.0}"#,
        )
        .unwrap();

        let cfg1 = load_config(&old_no_mode).unwrap();
        assert_eq!(cfg1.gesture_mode, "modes");
        assert!(approx_eq(cfg1.pinch_close_ratio, 0.32));
        assert!(approx_eq(cfg1.mode_select_hold_s, 1.0));
        assert!(approx_eq(cfg1.mode_exit_hold_s, 0.3));
        assert!(approx_eq(cfg1.mode_timeout_s, 0.0));
        assert!(approx_eq(cfg1.arrow_threshold, 0.08));
        assert!(approx_eq(cfg1.wake_hold_s, 1.0));
        assert!(approx_eq(cfg1.sleep_after_idle_s, 10.0));
        assert!(approx_eq(cfg1.sleep_fist_hold_s, 1.0));
        assert_eq!(cfg1.sleep_fps, 10);
        assert!(approx_eq(cfg1.bunch_ratio, 0.25));
        assert!(approx_eq(cfg1.clutch_hold_s, 1.0));
        assert!(approx_eq(cfg1.esc_window_s, 1.5));

        let old_pinch = tmp.path.join("old_pinch.json");
        fs::write(
            &old_pinch,
            r#"{"gesture_mode": "pinch", "pinch_horizontal_tolerance_deg": 15.0}"#,
        )
        .unwrap();
        let cfg2 = load_config(&old_pinch).unwrap();
        assert_eq!(cfg2.gesture_mode, "pinch");
        assert!(approx_eq(cfg2.arrow_threshold, 0.08));
    }

    #[test]
    fn test_load_config_ignores_removed_arrow_repeat_keys() {
        let tmp = TempDir::new("arrow_repeat");
        let cfg_path = tmp.path.join("legacy_arrow_repeat.json");
        fs::write(
            &cfg_path,
            r#"{
                "gesture_mode": "modes",
                "arrow_repeat": true,
                "arrow_repeat_delay_s": 0.5,
                "arrow_repeat_interval_s": 0.15
            }"#,
        )
        .unwrap();
        let cfg = load_config(&cfg_path).unwrap();
        assert_eq!(cfg.gesture_mode, "modes");
    }

    #[test]
    fn test_repo_root_config_json_loads_cleanly() {
        let repo_cfg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("config.json");
        let cfg = load_config(&repo_cfg).expect("root config.json must load cleanly");
        assert_eq!(cfg.gesture_mode, "modes");
        assert!(approx_eq(cfg.mode_select_hold_s, 0.5));
        assert!(approx_eq(cfg.clutch_hold_s, 0.5));
    }
}
