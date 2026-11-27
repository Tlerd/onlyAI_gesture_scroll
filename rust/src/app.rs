use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::camera::{CameraStream, NokhwaCapture, mirror_rgb_horizontal};
use crate::config::{ensure_supported_gesture_mode, load_config};
use crate::modes::ModesGestureEngine;
use crate::pacing::{FrameRateLimiter, app_base_dir, target_fps_for_action};
use crate::preview::Preview;
use crate::smoothing::LandmarkSmoother;
use crate::tracker::{HandTracker, TrackOutput};
use crate::types::{ActionType, GestureAction};
use crate::win_input::{InputController, NavigateDirection, WindowsSendInputController};

#[derive(Debug, PartialEq)]
pub struct CliArgs {
    pub config_path: PathBuf,
    pub models_dir: PathBuf,
    pub verbose: bool,
    pub image_path: Option<PathBuf>,
    pub min_score: f32,
}

pub fn parse_cli_args(args: &[String], base_dir: &Path) -> Result<Option<CliArgs>, String> {
    let mut config_path = base_dir.join("config.json");
    let mut models_dir = base_dir.join("models");
    let mut verbose = false;
    let mut image_path: Option<PathBuf> = None;
    let mut min_score = 0.5f32;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                return Ok(None);
            }
            "--config" if i + 1 < args.len() => {
                config_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--models-dir" if i + 1 < args.len() => {
                models_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--verbose" => {
                verbose = true;
                i += 1;
            }
            "--image" if i + 1 < args.len() => {
                image_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--min-score" if i + 1 < args.len() => {
                min_score = args[i + 1]
                    .parse::<f32>()
                    .map_err(|e| format!("Invalid --min-score value {:?}: {e}", args[i + 1]))?;
                i += 2;
            }
            other => {
                return Err(format!(
                    "Unknown or incomplete argument: {other}\nUsage: gesture-scroll [--config <path>] [--models-dir <path>] [--verbose] [--image <path>]"
                ));
            }
        }
    }

    Ok(Some(CliArgs {
        config_path,
        models_dir,
        verbose,
        image_path,
        min_score,
    }))
}

pub fn dispatch_action<C: InputController>(controller: &mut C, action: &GestureAction) {
    match action.action_type {
        ActionType::Scroll => controller.scroll(action.scroll_delta),
        ActionType::SwipeBack => controller.navigate(NavigateDirection::Back),
        ActionType::SwipeForward => controller.navigate(NavigateDirection::Forward),
        ActionType::KeyPress => {
            if let Some(key) = action.key_name {
                controller.press_key(key);
            }
        }
        ActionType::None | ActionType::ToggleEnabled => {}
    }
}

fn print_image_json(out: &TrackOutput) {
    print!("{{\"landmarks\":");
    match out.raw_landmarks {
        Some(lms) => {
            print!("[");
            for (i, lm) in lms.iter().enumerate() {
                if i > 0 {
                    print!(",");
                }
                print!("[{:.6},{:.6},{:.6}]", lm[0], lm[1], lm[2]);
            }
            print!("]");
        }
        None => print!("null"),
    }
    println!(
        ",\"presence\":{:.6},\"ms_detect\":{:.3},\"ms_landmark\":{:.3}}}",
        out.presence, out.ms_detect, out.ms_landmark
    );
}

#[cfg(feature = "image-cli")]
fn run_image_mode(tracker: &mut HandTracker, image_path: &Path) -> Result<(), Box<dyn Error>> {
    // A directory runs every image in name order as one video, so ROI tracking carries over.
    let paths: Vec<PathBuf> = if image_path.is_dir() {
        let mut v: Vec<PathBuf> = std::fs::read_dir(image_path)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        v.sort();
        v
    } else {
        vec![image_path.to_path_buf()]
    };
    for path in paths {
        let img = image::open(&path)?.to_rgb8();
        let (w, h) = img.dimensions();
        let out = tracker.process_frame(img.as_raw(), w, h)?;
        print_image_json(&out);
    }
    Ok(())
}

#[cfg(not(feature = "image-cli"))]
fn run_image_mode(_tracker: &mut HandTracker, _image_path: &Path) -> Result<(), Box<dyn Error>> {
    Err("Built without 'image-cli' feature; rebuild with default features to use --image.".into())
}

fn resolve_model_file(models_dir: &Path, filename: &str) -> PathBuf {
    let direct = models_dir.join(filename);
    if direct.exists() {
        return direct;
    }
    let in_rust = Path::new("rust").join("models").join(filename);
    if in_rust.exists() {
        return in_rust;
    }
    direct
}

fn run_live(cli: &CliArgs) -> Result<(), Box<dyn Error>> {
    let cfg = load_config(&cli.config_path)?;
    ensure_supported_gesture_mode(&cfg)?;

    let env = ort::init().build()?;
    let det_path = resolve_model_file(&cli.models_dir, "hand_detector.onnx");
    let lm_path = resolve_model_file(&cli.models_dir, "hand_landmarks.onnx");
    let mut tracker = HandTracker::new(&env, &det_path, &lm_path, cli.min_score, cli.verbose)?;

    if let Some(ref img_path) = cli.image_path {
        return run_image_mode(&mut tracker, img_path);
    }

    let cam_idx = cfg.camera_index as u32;
    let target_fps = cfg.fps as u32;
    let mut camera = CameraStream::start_with(move || NokhwaCapture::open(cam_idx, target_fps))?;
    let mut engine = ModesGestureEngine::new(cfg.clone());
    let mut smoother = LandmarkSmoother::new(cfg.landmark_min_cutoff, cfg.landmark_beta);
    let mut controller = WindowsSendInputController::new();
    let mut preview = Preview::new(
        cfg.preview_width as usize,
        cfg.preview_height as usize,
        cfg.deadzone,
        cfg.arrow_threshold,
    )?;
    let mut limiter = FrameRateLimiter::new(cfg.fps)?;

    let start = Instant::now();
    let mut fps_actual = f64::from(cfg.fps);
    let mut mirrored = Vec::new();
    let mut last_report = Instant::now();
    let mut frames_since_report = 0u64;

    while let Some(frame) = camera.read(Duration::from_secs(2)) {
        let rgb: &[u8] = if cfg.flip_horizontal {
            mirror_rgb_horizontal(
                &frame.data,
                frame.width as usize,
                frame.height as usize,
                &mut mirrored,
            );
            &mirrored
        } else {
            &frame.data
        };

        let timestamp_s = start.elapsed().as_secs_f64();
        let track_out = tracker.process_frame(rgb, frame.width, frame.height)?;
        let landmarks = smoother.apply(track_out.landmarks.as_ref(), timestamp_s);
        let action = engine.update(landmarks.as_ref().map(|l| l.as_slice()), timestamp_s);
        dispatch_action(&mut controller, &action);

        if !preview.render(
            rgb,
            frame.width as usize,
            frame.height as usize,
            landmarks.as_ref(),
            &action,
            fps_actual,
        ) {
            break;
        }

        limiter.set_fps(target_fps_for_action(&cfg, &action))?;
        let dt = limiter.wait();
        fps_actual = 0.9 * fps_actual + 0.1 / dt;

        if cli.verbose {
            frames_since_report += 1;
            let report_elapsed = last_report.elapsed();
            if report_elapsed >= Duration::from_secs(2) {
                println!(
                    "fps: {:.1} | detect: {:.2} ms | landmark: {:.2} ms | status: {}",
                    frames_since_report as f64 / report_elapsed.as_secs_f64(),
                    track_out.ms_detect,
                    track_out.ms_landmark,
                    action.status_text
                );
                last_report = Instant::now();
                frames_since_report = 0;
            }
        }
    }

    camera.close();
    Ok(())
}

pub fn run() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let base = app_base_dir();
    let cli = match parse_cli_args(&args, &base) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => {
            println!(
                "Usage: gesture-scroll [--config <path>] [--models-dir <path>] [--verbose] [--image <path>]"
            );
            return 0;
        }
        Err(msg) => {
            eprintln!("{msg}");
            return 2;
        }
    };

    if let Err(err) = run_live(&cli) {
        eprintln!("Error: {err}");
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::KeyName;

    #[derive(Default)]
    struct MockController {
        scrolls: Vec<f64>,
        navs: Vec<NavigateDirection>,
        keys: Vec<KeyName>,
    }

    impl InputController for MockController {
        fn scroll(&mut self, delta: f64) {
            self.scrolls.push(delta);
        }

        fn navigate(&mut self, direction: NavigateDirection) {
            self.navs.push(direction);
        }

        fn press_key(&mut self, key: KeyName) {
            self.keys.push(key);
        }
    }

    #[test]
    fn test_parse_cli_args_defaults_and_flags() {
        let base = Path::new("C:\\app");
        let default_args = vec!["gesture-scroll.exe".to_string()];
        let parsed = parse_cli_args(&default_args, base).unwrap().unwrap();
        assert_eq!(parsed.config_path, base.join("config.json"));
        assert_eq!(parsed.models_dir, base.join("models"));
        assert!(!parsed.verbose);
        assert_eq!(parsed.image_path, None);

        let custom_args = vec![
            "gesture-scroll.exe".to_string(),
            "--config".to_string(),
            "custom.json".to_string(),
            "--models-dir".to_string(),
            "m".to_string(),
            "--verbose".to_string(),
            "--image".to_string(),
            "hand.png".to_string(),
        ];
        let parsed2 = parse_cli_args(&custom_args, base).unwrap().unwrap();
        assert_eq!(parsed2.config_path, PathBuf::from("custom.json"));
        assert_eq!(parsed2.models_dir, PathBuf::from("m"));
        assert!(parsed2.verbose);
        assert_eq!(parsed2.image_path, Some(PathBuf::from("hand.png")));
    }

    #[test]
    fn test_dispatch_action_routes_all_action_types() {
        let mut ctrl = MockController::default();
        dispatch_action(
            &mut ctrl,
            &GestureAction {
                action_type: ActionType::Scroll,
                scroll_delta: 1.5,
                ..Default::default()
            },
        );
        dispatch_action(
            &mut ctrl,
            &GestureAction {
                action_type: ActionType::SwipeBack,
                ..Default::default()
            },
        );
        dispatch_action(
            &mut ctrl,
            &GestureAction {
                action_type: ActionType::SwipeForward,
                ..Default::default()
            },
        );
        dispatch_action(
            &mut ctrl,
            &GestureAction {
                action_type: ActionType::KeyPress,
                key_name: Some(KeyName::Esc),
                ..Default::default()
            },
        );
        dispatch_action(&mut ctrl, &GestureAction::default());

        assert_eq!(ctrl.scrolls, vec![1.5]);
        assert_eq!(
            ctrl.navs,
            vec![NavigateDirection::Back, NavigateDirection::Forward]
        );
        assert_eq!(ctrl.keys, vec![KeyName::Esc]);
    }
}
