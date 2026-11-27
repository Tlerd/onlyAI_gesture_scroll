from __future__ import annotations

from dataclasses import replace

import pytest

from gesture_scroll.config import default_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.types import ActionType, AppMode, GesturePhase
from tests.conftest import make_fist, make_open_palm, make_other, make_v_sign


def test_v_sign_sets_anchor_and_scrolls_zero_initially(
    default_engine: GestureEngine,
) -> None:
    action = default_engine.update(make_v_sign(cx=0.5, cy=0.5), timestamp_s=1.0)
    assert action.phase == GesturePhase.SCROLLING
    assert action.mode == AppMode.ENABLED
    assert action.anchor_y == pytest.approx(0.5)
    assert action.scroll_delta == 0.0
    assert action.action_type == ActionType.NONE


def test_scroll_within_deadzone_is_zero(default_engine: GestureEngine) -> None:
    default_engine.update(make_v_sign(cx=0.5, cy=0.50), timestamp_s=0.0)
    action = default_engine.update(make_v_sign(cx=0.5, cy=0.53), timestamp_s=0.1)
    assert action.phase == GesturePhase.SCROLLING
    assert action.scroll_delta == 0.0
    assert action.action_type == ActionType.NONE


def test_scroll_speed_proportional_to_offset() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0, deadzone=0.04, sensitivity=18.0)

    eng_small_up = GestureEngine(cfg)
    eng_small_up.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    small_up = eng_small_up.update(make_v_sign(0.5, 0.40), timestamp_s=0.1)

    eng_large_up = GestureEngine(cfg)
    eng_large_up.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    large_up = eng_large_up.update(make_v_sign(0.5, 0.30), timestamp_s=0.1)

    eng_down = GestureEngine(cfg)
    eng_down.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    down = eng_down.update(make_v_sign(0.5, 0.65), timestamp_s=0.1)

    assert small_up.action_type == ActionType.SCROLL
    assert large_up.action_type == ActionType.SCROLL
    assert down.action_type == ActionType.SCROLL
    assert small_up.scroll_delta > 0.0
    assert large_up.scroll_delta > small_up.scroll_delta
    assert down.scroll_delta < 0.0


def test_scroll_invert_flag() -> None:
    normal_cfg = replace(default_config(), smoothing_alpha=1.0, invert_scroll=False)
    invert_cfg = replace(default_config(), smoothing_alpha=1.0, invert_scroll=True)

    e_norm = GestureEngine(normal_cfg)
    e_inv = GestureEngine(invert_cfg)

    e_norm.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    e_inv.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)

    a_norm = e_norm.update(make_v_sign(0.5, 0.35), timestamp_s=0.1)
    a_inv = e_inv.update(make_v_sign(0.5, 0.35), timestamp_s=0.1)

    assert a_norm.scroll_delta == pytest.approx(-a_inv.scroll_delta)
    assert a_norm.scroll_delta != 0.0


def test_ema_smoothing_dampens_spike() -> None:
    cfg = replace(default_config(), smoothing_alpha=0.35, deadzone=0.0, sensitivity=10.0)
    raw_cfg = replace(cfg, smoothing_alpha=1.0)

    e_smooth = GestureEngine(cfg)
    e_raw = GestureEngine(raw_cfg)

    e_smooth.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    e_raw.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)

    a_smooth = e_smooth.update(make_v_sign(0.5, 0.20), timestamp_s=0.1)
    a_raw = e_raw.update(make_v_sign(0.5, 0.20), timestamp_s=0.1)

    assert abs(a_smooth.scroll_delta) < abs(a_raw.scroll_delta)
    assert a_smooth.scroll_delta == pytest.approx(a_raw.scroll_delta * 0.35)


def test_fist_pauses_scrolling_and_clears_anchor(default_engine: GestureEngine) -> None:
    default_engine.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    scrolling = default_engine.update(make_v_sign(0.5, 0.30), timestamp_s=0.1)
    assert scrolling.phase == GesturePhase.SCROLLING
    assert scrolling.anchor_y is not None

    paused = default_engine.update(make_fist(0.5, 0.30), timestamp_s=0.2)
    assert paused.phase == GesturePhase.PAUSED
    assert paused.anchor_y is None
    assert paused.scroll_delta == 0.0
    assert paused.action_type == ActionType.NONE

    re_anchored = default_engine.update(make_v_sign(0.5, 0.70), timestamp_s=0.3)
    assert re_anchored.phase == GesturePhase.SCROLLING
    assert re_anchored.anchor_y == pytest.approx(0.70)
    assert re_anchored.scroll_delta == 0.0


def test_open_palm_hold_toggles_disabled_and_enabled(
    default_engine: GestureEngine,
) -> None:
    a0 = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=0.0)
    assert a0.phase == GesturePhase.HOLDING_PALM
    assert a0.mode == AppMode.ENABLED
    assert a0.hold_progress == pytest.approx(0.0)

    a_mid = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=0.5)
    assert a_mid.phase == GesturePhase.HOLDING_PALM
    assert a_mid.mode == AppMode.ENABLED
    assert a_mid.hold_progress == pytest.approx(0.5)
    assert a_mid.action_type == ActionType.NONE

    a_toggle_off = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=1.0)
    assert a_toggle_off.action_type == ActionType.TOGGLE_ENABLED
    assert a_toggle_off.mode == AppMode.DISABLED
    assert a_toggle_off.phase == GesturePhase.DISABLED

    # Holding continuously must stay latched and not toggle again.
    a_latched = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=2.5)
    assert a_latched.action_type == ActionType.NONE
    assert a_latched.mode == AppMode.DISABLED

    # Release palm for at least one frame to unlatch.
    a_release = default_engine.update(make_other(0.5, 0.5), timestamp_s=2.6)
    assert a_release.mode == AppMode.DISABLED
    assert a_release.phase == GesturePhase.DISABLED

    # Hold again for 1.0s to re-enable.
    default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=3.0)
    a_toggle_on = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=4.0)
    assert a_toggle_on.action_type == ActionType.TOGGLE_ENABLED
    assert a_toggle_on.mode == AppMode.ENABLED
    assert a_toggle_on.phase == GesturePhase.IDLE


def test_disabled_mode_ignores_scroll_and_swipe(default_engine: GestureEngine) -> None:
    default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=0.0)
    disabled = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=1.0)
    assert disabled.mode == AppMode.DISABLED

    default_engine.update(make_other(0.5, 0.5), timestamp_s=1.1)

    v1 = default_engine.update(make_v_sign(0.5, 0.5), timestamp_s=1.2)
    v2 = default_engine.update(make_v_sign(0.5, 0.2), timestamp_s=1.3)
    assert v1.action_type == ActionType.NONE
    assert v2.action_type == ActionType.NONE
    assert v2.scroll_delta == 0.0
    assert v2.phase == GesturePhase.DISABLED

    default_engine.update(make_other(0.2, 0.5), timestamp_s=1.4)
    swipe_attempt = default_engine.update(make_other(0.6, 0.5), timestamp_s=1.5)
    assert swipe_attempt.action_type == ActionType.NONE
    assert swipe_attempt.mode == AppMode.DISABLED


def test_horizontal_swipe_left_and_right(default_engine: GestureEngine) -> None:
    default_engine.update(make_open_palm(0.7, 0.5), timestamp_s=0.0)
    back = default_engine.update(make_open_palm(0.4, 0.5), timestamp_s=0.15)
    assert back.action_type == ActionType.SWIPE_BACK

    # Wait past cooldown (0.8s)
    default_engine.update(make_open_palm(0.3, 0.5), timestamp_s=1.1)
    forward = default_engine.update(make_open_palm(0.6, 0.5), timestamp_s=1.25)
    assert forward.action_type == ActionType.SWIPE_FORWARD


def test_diagonal_or_slow_movement_does_not_swipe(
    default_engine: GestureEngine,
) -> None:
    # Diagonal: |dx| == 0.25, |dy| == 0.20 => |dx| <= 2 * |dy|
    default_engine.update(make_other(0.3, 0.3), timestamp_s=0.0)
    diag = default_engine.update(make_other(0.55, 0.5), timestamp_s=0.15)
    assert diag.action_type == ActionType.NONE

    # Slow: |dx| == 0.30 but outside 0.35s window
    default_engine.update(make_other(0.2, 0.5), timestamp_s=1.0)
    slow = default_engine.update(make_other(0.5, 0.5), timestamp_s=1.5)
    assert slow.action_type == ActionType.NONE


def test_swipe_respects_cooldown(default_engine: GestureEngine) -> None:
    default_engine.update(make_open_palm(0.2, 0.5), timestamp_s=0.0)
    first = default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=0.15)
    assert first.action_type == ActionType.SWIPE_FORWARD

    # Second swipe within 0.8s cooldown must be ignored.
    default_engine.update(make_open_palm(0.6, 0.5), timestamp_s=0.3)
    second = default_engine.update(make_open_palm(0.3, 0.5), timestamp_s=0.45)
    assert second.action_type == ActionType.NONE


def test_fast_horizontal_motion_cancels_palm_hold(
    default_engine: GestureEngine,
) -> None:
    a0 = default_engine.update(make_open_palm(0.25, 0.5), timestamp_s=0.0)
    assert a0.phase == GesturePhase.HOLDING_PALM

    a_hold = default_engine.update(make_open_palm(0.25, 0.5), timestamp_s=0.6)
    assert a_hold.phase == GesturePhase.HOLDING_PALM
    assert a_hold.hold_progress == pytest.approx(0.6)

    # Fast horizontal swipe cancels palm hold and emits swipe.
    a_mid = default_engine.update(make_open_palm(0.40, 0.5), timestamp_s=0.7)
    assert a_mid.hold_progress == pytest.approx(0.0)
    assert a_mid.mode == AppMode.ENABLED

    a_swipe = default_engine.update(make_open_palm(0.58, 0.5), timestamp_s=0.8)
    assert a_swipe.action_type == ActionType.SWIPE_FORWARD
    assert a_swipe.mode == AppMode.ENABLED
    assert a_swipe.hold_progress == pytest.approx(0.0)


def test_missing_hand_resets_transient_state_only(
    default_engine: GestureEngine,
) -> None:
    # Start scrolling
    default_engine.update(make_v_sign(0.5, 0.5), timestamp_s=0.0)
    lost = default_engine.update(None, timestamp_s=0.1)
    assert lost.anchor_y is None
    assert lost.hold_progress == 0.0
    assert lost.scroll_delta == 0.0
    assert lost.mode == AppMode.ENABLED
    assert lost.phase == GesturePhase.IDLE

    # Toggle to DISABLED, then lose hand -> DISABLED mode must persist.
    default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=1.0)
    default_engine.update(make_open_palm(0.5, 0.5), timestamp_s=2.0)
    lost_disabled = default_engine.update(None, timestamp_s=2.1)
    assert lost_disabled.mode == AppMode.DISABLED
    assert lost_disabled.phase == GesturePhase.DISABLED
    assert lost_disabled.anchor_y is None
    assert lost_disabled.hold_progress == 0.0
