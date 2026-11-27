from __future__ import annotations

from dataclasses import replace
import json
from pathlib import Path

import pytest

from gesture_scroll.app import create_gesture_engine
from gesture_scroll.config import default_config, load_config, validate_config
from gesture_scroll.gesture import GestureEngine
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


def test_default_gesture_mode_is_pinch() -> None:
    cfg = default_config()
    assert cfg.gesture_mode == "pinch"
    assert cfg.pinch_ambiguity_margin == pytest.approx(0.15)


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
    pinch_cfg = replace(default_config(), gesture_mode="pinch")
    classic_cfg = replace(default_config(), gesture_mode="classic")

    assert isinstance(create_gesture_engine(pinch_cfg), PinchGestureEngine)
    assert isinstance(create_gesture_engine(classic_cfg), GestureEngine)
