from __future__ import annotations

import json
from dataclasses import asdict, dataclass, fields
from pathlib import Path


@dataclass(frozen=True, slots=True)
class AppConfig:
    """Configuration parameters for gesture-scroll."""

    sensitivity: float = 18.0
    deadzone: float = 0.04
    camera_index: int = 0
    fps: int = 30
    smoothing_alpha: float = 0.35
    palm_hold_seconds: float = 1.0
    swipe_threshold: float = 0.22
    swipe_window_seconds: float = 0.35
    swipe_cooldown_seconds: float = 0.8
    invert_scroll: bool = False
    flip_horizontal: bool = True
    preview_width: int = 320
    preview_height: int = 240
    pose_debounce_frames: int = 2
    palm_stability_threshold: float = 0.06
    gesture_mode: str = "modes"
    mode_select_hold_s: float = 1.0
    mode_exit_hold_s: float = 0.3
    mode_timeout_s: float = 0.0  # 0 = never leave a mode when the hand is gone; only a fist exits
    arrow_threshold: float = 0.08
    wake_hold_s: float = 1.0
    sleep_after_idle_s: float = 10.0
    sleep_fist_hold_s: float = 1.0
    sleep_fps: int = 10
    bunch_ratio: float = 0.25
    clutch_hold_s: float = 1.0
    esc_hold_s: float = 0.3
    pinch_close_ratio: float = 0.35
    pinch_open_ratio: float = 0.45
    pinch_ambiguity_margin: float = 0.15
    pinch_sensitivity: float = 12.0
    pinch_max_speed: float = 12.0
    lost_hand_grace_s: float = 0.3
    step_timeout_s: float = 2.0
    pinch_min_hand_size: float = 0.03


def default_config() -> AppConfig:
    """Return a validated default AppConfig instance."""
    return AppConfig()


def validate_config(cfg: AppConfig) -> AppConfig:
    """Validate configuration ranges and raise ValueError on invalid values."""
    if cfg.sensitivity <= 0:
        raise ValueError(f"sensitivity must be > 0, got {cfg.sensitivity}")
    if cfg.deadzone < 0:
        raise ValueError(f"deadzone must be >= 0, got {cfg.deadzone}")
    if cfg.camera_index < 0:
        raise ValueError(f"camera_index must be >= 0, got {cfg.camera_index}")
    if cfg.fps <= 0:
        raise ValueError(f"fps must be > 0, got {cfg.fps}")
    if not (0.0 < cfg.smoothing_alpha <= 1.0):
        raise ValueError(
            f"smoothing_alpha must be in (0, 1], got {cfg.smoothing_alpha}"
        )
    if cfg.palm_hold_seconds <= 0:
        raise ValueError(
            f"palm_hold_seconds must be > 0, got {cfg.palm_hold_seconds}"
        )
    if cfg.swipe_threshold <= 0:
        raise ValueError(f"swipe_threshold must be > 0, got {cfg.swipe_threshold}")
    if cfg.swipe_window_seconds <= 0:
        raise ValueError(
            f"swipe_window_seconds must be > 0, got {cfg.swipe_window_seconds}"
        )
    if cfg.swipe_cooldown_seconds < 0:
        raise ValueError(
            f"swipe_cooldown_seconds must be >= 0, got {cfg.swipe_cooldown_seconds}"
        )
    if cfg.preview_width <= 0 or cfg.preview_height <= 0:
        raise ValueError(
            f"preview dimensions must be > 0, got {cfg.preview_width}x{cfg.preview_height}"
        )
    if cfg.pose_debounce_frames < 0:
        raise ValueError(
            f"pose_debounce_frames must be >= 0, got {cfg.pose_debounce_frames}"
        )
    if cfg.palm_stability_threshold <= 0:
        raise ValueError(
            f"palm_stability_threshold must be > 0, got {cfg.palm_stability_threshold}"
        )
    if cfg.gesture_mode not in ("modes", "pinch", "classic"):
        raise ValueError(
            "gesture_mode must be 'modes', 'pinch', or 'classic', "
            f"got {cfg.gesture_mode!r}"
        )
    if cfg.mode_select_hold_s <= 0.0:
        raise ValueError(
            f"mode_select_hold_s must be > 0, got {cfg.mode_select_hold_s}"
        )
    if cfg.mode_exit_hold_s <= 0.0:
        raise ValueError(
            f"mode_exit_hold_s must be > 0, got {cfg.mode_exit_hold_s}"
        )
    if cfg.mode_timeout_s < 0.0:
        raise ValueError(
            f"mode_timeout_s must be >= 0 (0 = never), got {cfg.mode_timeout_s}"
        )
    if cfg.arrow_threshold <= 0.0:
        raise ValueError(
            f"arrow_threshold must be > 0, got {cfg.arrow_threshold}"
        )
    if cfg.wake_hold_s <= 0.0:
        raise ValueError(f"wake_hold_s must be > 0, got {cfg.wake_hold_s}")
    if cfg.sleep_after_idle_s < 0.0:
        raise ValueError(
            f"sleep_after_idle_s must be >= 0, got {cfg.sleep_after_idle_s}"
        )
    if cfg.sleep_fist_hold_s <= 0.0:
        raise ValueError(
            f"sleep_fist_hold_s must be > 0, got {cfg.sleep_fist_hold_s}"
        )
    if cfg.sleep_fps <= 0:
        raise ValueError(f"sleep_fps must be > 0, got {cfg.sleep_fps}")
    if cfg.bunch_ratio <= 0.0:
        raise ValueError(f"bunch_ratio must be > 0, got {cfg.bunch_ratio}")
    if cfg.clutch_hold_s <= 0.0:
        raise ValueError(f"clutch_hold_s must be > 0, got {cfg.clutch_hold_s}")
    if cfg.esc_hold_s <= 0.0:
        raise ValueError(f"esc_hold_s must be > 0, got {cfg.esc_hold_s}")
    if cfg.pinch_close_ratio <= 0.0:
        raise ValueError(
            f"pinch_close_ratio must be > 0, got {cfg.pinch_close_ratio}"
        )
    if cfg.pinch_open_ratio <= cfg.pinch_close_ratio:
        raise ValueError(
            "pinch_open_ratio must be > pinch_close_ratio "
            f"({cfg.pinch_close_ratio}), got {cfg.pinch_open_ratio}"
        )
    if cfg.pinch_ambiguity_margin < 0.0:
        raise ValueError(
            f"pinch_ambiguity_margin must be >= 0, got {cfg.pinch_ambiguity_margin}"
        )
    if cfg.pinch_sensitivity <= 0.0:
        raise ValueError(
            f"pinch_sensitivity must be > 0, got {cfg.pinch_sensitivity}"
        )
    if cfg.pinch_max_speed <= 0.0:
        raise ValueError(
            f"pinch_max_speed must be > 0, got {cfg.pinch_max_speed}"
        )
    if cfg.lost_hand_grace_s < 0.0:
        raise ValueError(
            f"lost_hand_grace_s must be >= 0, got {cfg.lost_hand_grace_s}"
        )
    if cfg.step_timeout_s <= 0.0:
        raise ValueError(
            f"step_timeout_s must be > 0, got {cfg.step_timeout_s}"
        )
    if cfg.pinch_min_hand_size <= 0.0:
        raise ValueError(
            f"pinch_min_hand_size must be > 0, got {cfg.pinch_min_hand_size}"
        )
    return cfg


def load_config(path: Path | str) -> AppConfig:
    """Load config JSON from path, merging missing fields with defaults."""
    cfg_path = Path(path)
    if not cfg_path.exists():
        return default_config()

    try:
        raw_text = cfg_path.read_text(encoding="utf-8")
        raw_data = json.loads(raw_text)
    except json.JSONDecodeError as exc:
        raise ValueError(f"Invalid JSON in config file '{cfg_path}': {exc}") from exc

    if not isinstance(raw_data, dict):
        raise ValueError(
            f"Config file '{cfg_path}' must contain a JSON object at top level."
        )

    merged = asdict(default_config())
    known_fields = {f.name for f in fields(AppConfig)}
    for key, value in raw_data.items():
        if key in known_fields:
            merged[key] = value

    return validate_config(AppConfig(**merged))
