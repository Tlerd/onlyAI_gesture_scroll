from __future__ import annotations

from dataclasses import replace
import json
from pathlib import Path

import pytest

from gesture_scroll.app import create_gesture_engine
from gesture_scroll.config import default_config, load_config, validate_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.modes import ModesGestureEngine
from gesture_scroll.pinch import PinchGestureEngine


def test_load_missing_file_uses_defaults(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.json"
    cfg = load_config(missing)
    assert cfg == default_config()


def test_load_partial_json_merges_defaults(tmp_path: Path) -> None:
    cfg_path = tmp_path / "config.json"
    cfg_path.write_text(
        json.dumps({"sensitivity": 25.0, "invert_scroll": True}),
        encoding="utf-8",
    )

    cfg = load_config(cfg_path)
    expected_default = default_config()

    assert cfg.sensitivity == 25.0
    assert cfg.invert_scroll is True
    assert cfg.deadzone == expected_default.deadzone
    assert cfg.fps == expected_default.fps
    assert cfg.smoothing_alpha == expected_default.smoothing_alpha


@pytest.mark.parametrize(
    "overrides",
    [
        {"fps": 0},
        {"fps": -5},
        {"deadzone": -0.01},
        {"smoothing_alpha": 0.0},
        {"smoothing_alpha": -0.2},
        {"smoothing_alpha": 1.5},
        {"sensitivity": 0.0},
        {"palm_hold_seconds": 0.0},
        {"swipe_threshold": 0.0},
        {"swipe_window_seconds": 0.0},
        {"swipe_cooldown_seconds": -0.1},
        {"camera_index": -1},
        {"preview_width": 0},
        {"preview_height": -100},
    ],
)
def test_validate_rejects_invalid_values(overrides: dict[str, object]) -> None:
    cfg = replace(default_config(), **overrides)
    with pytest.raises(ValueError):
        validate_config(cfg)


def test_malformed_json_raises_clear_error(tmp_path: Path) -> None:
    bad_path = tmp_path / "bad_config.json"
    bad_path.write_text("{not valid json", encoding="utf-8")

    with pytest.raises(ValueError) as exc_info:
        load_config(bad_path)

    assert "bad_config.json" in str(exc_info.value)


def test_default_gesture_mode_is_modes() -> None:
    cfg = default_config()
    assert cfg.gesture_mode == "modes"
    assert cfg.pinch_ambiguity_margin == pytest.approx(0.15)
    assert cfg.mode_select_hold_s == pytest.approx(1.0)
    assert cfg.mode_exit_hold_s == pytest.approx(0.3)
    assert cfg.mode_timeout_s == pytest.approx(0.0)
    assert cfg.arrow_threshold == pytest.approx(0.08)
    assert cfg.wake_hold_s == pytest.approx(1.0)
    assert cfg.sleep_after_idle_s == pytest.approx(10.0)
    assert cfg.sleep_fist_hold_s == pytest.approx(1.0)
    assert cfg.sleep_fps == 10
    assert cfg.bunch_ratio == pytest.approx(0.25)
    assert cfg.clutch_hold_s == pytest.approx(1.0)
    assert cfg.esc_hold_s == pytest.approx(0.3)
    assert not hasattr(cfg, "arrow_repeat")
    assert not hasattr(cfg, "arrow_repeat_delay_s")
    assert not hasattr(cfg, "arrow_repeat_interval_s")


@pytest.mark.parametrize(
    "overrides",
    [
        {"gesture_mode": "invalid"},
        {"pinch_close_ratio": 0.0},
        {"pinch_close_ratio": -0.1},
        {"pinch_open_ratio": 0.35},
        {"pinch_open_ratio": 0.2},
        {"pinch_ambiguity_margin": -0.01},
        {"pinch_sensitivity": 0.0},
        {"pinch_max_speed": 0.0},
        {"lost_hand_grace_s": -0.05},
        {"step_timeout_s": 0.0},
        {"pinch_min_hand_size": 0.0},
    ],
)
def test_validate_rejects_invalid_gesture_mode_and_pinch_thresholds(
    overrides: dict[str, object],
) -> None:
    cfg = replace(default_config(), **overrides)
    with pytest.raises(ValueError):
        validate_config(cfg)


def test_load_config_ignores_legacy_horizontal_and_tilt_keys(tmp_path: Path) -> None:
    cfg_path = tmp_path / "legacy_config.json"
    cfg_path.write_text(
        json.dumps(
            {
                "pinch_horizontal_tolerance_deg": 20.0,
                "pinch_tilt_threshold_deg": 25.0,
                "pinch_close_ratio": 0.30,
                "sensitivity": 22.0,
            }
        ),
        encoding="utf-8",
    )

    cfg = load_config(cfg_path)
    assert cfg.pinch_close_ratio == pytest.approx(0.30)
    assert cfg.sensitivity == pytest.approx(22.0)
    assert cfg.pinch_ambiguity_margin == pytest.approx(0.15)
    assert not hasattr(cfg, "pinch_horizontal_tolerance_deg")
    assert not hasattr(cfg, "pinch_tilt_threshold_deg")


def test_create_gesture_engine_selects_by_mode() -> None:
    modes_cfg = replace(default_config(), gesture_mode="modes")
    pinch_cfg = replace(default_config(), gesture_mode="pinch")
    classic_cfg = replace(default_config(), gesture_mode="classic")

    assert isinstance(create_gesture_engine(modes_cfg), ModesGestureEngine)
    assert isinstance(create_gesture_engine(pinch_cfg), PinchGestureEngine)
    assert isinstance(create_gesture_engine(classic_cfg), GestureEngine)


@pytest.mark.parametrize(
    "overrides",
    [
        {"mode_select_hold_s": 0.0},
        {"mode_select_hold_s": -0.1},
        {"mode_exit_hold_s": 0.0},
        {"mode_exit_hold_s": -0.1},
        {"mode_timeout_s": -1.0},
        {"arrow_threshold": 0.0},
        {"arrow_threshold": -0.05},
        {"wake_hold_s": 0.0},
        {"wake_hold_s": -0.1},
        {"sleep_after_idle_s": -0.1},
        {"sleep_fist_hold_s": 0.0},
        {"sleep_fist_hold_s": -0.1},
        {"sleep_fps": 0},
        {"sleep_fps": -1},
        {"bunch_ratio": 0.0},
        {"bunch_ratio": -0.1},
        {"clutch_hold_s": 0.0},
        {"clutch_hold_s": -0.1},
        {"esc_hold_s": 0.0},
        {"esc_hold_s": -0.1},
    ],
)
def test_validate_rejects_invalid_modes_thresholds(
    overrides: dict[str, object],
) -> None:
    cfg = replace(default_config(), **overrides)
    with pytest.raises(ValueError):
        validate_config(cfg)


def test_load_old_config_json_without_modes_keys(tmp_path: Path) -> None:
    # Old config without gesture_mode and without the modes/wake keys
    old_no_mode = tmp_path / "old_no_mode.json"
    old_no_mode.write_text(
        json.dumps({"pinch_close_ratio": 0.32, "sensitivity": 20.0}),
        encoding="utf-8",
    )
    cfg1 = load_config(old_no_mode)
    assert cfg1.gesture_mode == "modes"
    assert cfg1.pinch_close_ratio == pytest.approx(0.32)
    assert cfg1.mode_select_hold_s == pytest.approx(1.0)
    assert cfg1.mode_exit_hold_s == pytest.approx(0.3)
    assert cfg1.mode_timeout_s == pytest.approx(0.0)
    assert cfg1.arrow_threshold == pytest.approx(0.08)
    assert cfg1.wake_hold_s == pytest.approx(1.0)
    assert cfg1.sleep_after_idle_s == pytest.approx(10.0)
    assert cfg1.sleep_fist_hold_s == pytest.approx(1.0)
    assert cfg1.sleep_fps == 10
    assert cfg1.bunch_ratio == pytest.approx(0.25)
    assert cfg1.clutch_hold_s == pytest.approx(1.0)
    assert cfg1.esc_hold_s == pytest.approx(0.3)

    # Old config explicitly setting gesture_mode to "pinch" or "classic"
    old_pinch = tmp_path / "old_pinch.json"
    old_pinch.write_text(
        json.dumps({"gesture_mode": "pinch", "pinch_horizontal_tolerance_deg": 15.0}),
        encoding="utf-8",
    )
    cfg2 = load_config(old_pinch)
    assert cfg2.gesture_mode == "pinch"
    assert cfg2.arrow_threshold == pytest.approx(0.08)


def test_load_config_ignores_removed_arrow_repeat_keys(tmp_path: Path) -> None:
    cfg_path = tmp_path / "legacy_arrow_repeat.json"
    cfg_path.write_text(
        json.dumps(
            {
                "gesture_mode": "modes",
                "arrow_repeat": True,
                "arrow_repeat_delay_s": 0.5,
                "arrow_repeat_interval_s": 0.15,
            }
        ),
        encoding="utf-8",
    )
    cfg = load_config(cfg_path)
    assert cfg.gesture_mode == "modes"
    assert not hasattr(cfg, "arrow_repeat")
    assert not hasattr(cfg, "arrow_repeat_delay_s")
    assert not hasattr(cfg, "arrow_repeat_interval_s")
