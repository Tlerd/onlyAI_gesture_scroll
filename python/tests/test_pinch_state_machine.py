from __future__ import annotations

from dataclasses import replace

import pytest

from gesture_scroll.config import default_config
from gesture_scroll.gesture import GestureEngine, classify_pose
from gesture_scroll.pinch import (
    PinchGestureEngine,
    compute_pinch_scroll_speed,
    detect_pinch_pair,
    hand_axis_vector,
    hand_size,
    is_fist_pose,
    pair_ratio,
)
from gesture_scroll.types import ActionType, AppMode, GesturePhase, HandPose, Landmark
from gesture_scroll.win_input import WHEEL_DELTA, WindowsSendInputController
from tests.conftest import (
    make_fist,
    make_open_palm,
    make_other,
    make_pinch_hand,
    make_v_sign,
)


def _enter_pinched(
    engine: PinchGestureEngine,
    direction: int,
    t0: float = 0.0,
) -> None:
    hand = (
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70)
        if direction < 0
        else make_pinch_hand(index_ratio=0.70, middle_ratio=0.20)
    )
    action = engine.update(hand, timestamp_s=t0)
    assert action.phase == GesturePhase.PINCHED
    assert action.locked_direction == direction


def _enter_scrolling(
    engine: PinchGestureEngine,
    direction: int,
    spread_ratio: float = 0.80,
    t0: float = 0.0,
) -> None:
    _enter_pinched(engine, direction=direction, t0=t0)
    hand = (
        make_pinch_hand(index_ratio=spread_ratio, middle_ratio=0.70)
        if direction < 0
        else make_pinch_hand(index_ratio=0.70, middle_ratio=spread_ratio)
    )
    action = engine.update(hand, timestamp_s=t0 + 0.1)
    assert action.phase == GesturePhase.SCROLLING
    assert action.locked_direction == direction


def test_geometry_pair_ratios_and_speed() -> None:
    lm = make_pinch_hand(index_ratio=0.25, middle_ratio=0.75)

    dx, dy = hand_axis_vector(lm)
    assert dx == pytest.approx(0.0)
    assert dy < 0.0
    assert hand_size(lm) == pytest.approx(0.16)
    assert pair_ratio(lm, 4, 8) == pytest.approx(0.25)
    assert pair_ratio(lm, 4, 12) == pytest.approx(0.75)

    cfg = default_config()
    assert detect_pinch_pair(0.25, 0.75, cfg) == "index"
    assert detect_pinch_pair(0.75, 0.25, cfg) == "middle"
    assert detect_pinch_pair(0.20, 0.42, cfg) == "ambiguous"
    assert detect_pinch_pair(0.42, 0.20, cfg) == "ambiguous"
    assert detect_pinch_pair(0.20, 0.25, cfg) == "ambiguous"
    assert detect_pinch_pair(0.40, 0.70, cfg) is None

    assert compute_pinch_scroll_speed(0.2, cfg) == 0.0
    assert compute_pinch_scroll_speed(0.35, cfg) == 0.0
    assert compute_pinch_scroll_speed(0.55, cfg) == pytest.approx(
        (0.55 - cfg.pinch_close_ratio) * cfg.pinch_sensitivity
    )
    assert compute_pinch_scroll_speed(5.0, cfg) == pytest.approx(cfg.pinch_max_speed)


def test_index_pinch_then_spread_scrolls_down(
    pinch_engine: PinchGestureEngine,
) -> None:
    pinched = pinch_engine.update(
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70),
        timestamp_s=0.0,
    )
    assert pinched.phase == GesturePhase.PINCHED
    assert pinched.locked_direction == -1
    assert pinched.scroll_delta == 0.0
    assert pinched.action_type == ActionType.NONE
    assert pinched.status_text == "PINCHED (DOWN)"

    scrolling = pinch_engine.update(
        make_pinch_hand(index_ratio=0.60, middle_ratio=0.70),
        timestamp_s=0.1,
    )
    assert scrolling.phase == GesturePhase.SCROLLING
    assert scrolling.locked_direction == -1
    assert scrolling.action_type == ActionType.SCROLL
    assert scrolling.scroll_delta < 0.0
    assert scrolling.status_text.startswith("SCROLLING (DOWN) ")


def test_middle_pinch_then_spread_scrolls_up(
    pinch_engine: PinchGestureEngine,
) -> None:
    pinched = pinch_engine.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.20),
        timestamp_s=0.0,
    )
    assert pinched.phase == GesturePhase.PINCHED
    assert pinched.locked_direction == 1
    assert pinched.scroll_delta == 0.0
    assert pinched.action_type == ActionType.NONE
    assert pinched.status_text == "PINCHED (UP)"

    scrolling = pinch_engine.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.60),
        timestamp_s=0.1,
    )
    assert scrolling.phase == GesturePhase.SCROLLING
    assert scrolling.locked_direction == 1
    assert scrolling.action_type == ActionType.SCROLL
    assert scrolling.scroll_delta > 0.0
    assert scrolling.status_text.startswith("SCROLLING (UP) ")


@pytest.mark.parametrize(
    ("index_ratio", "middle_ratio"),
    [
        (0.20, 0.25),
        (0.20, 0.42),
        (0.42, 0.20),
    ],
)
def test_bunched_fingers_ambiguous_waits_without_direction(
    pinch_engine: PinchGestureEngine,
    index_ratio: float,
    middle_ratio: float,
) -> None:
    act = pinch_engine.update(
        make_pinch_hand(index_ratio=index_ratio, middle_ratio=middle_ratio),
        timestamp_s=0.0,
    )
    assert act.phase == GesturePhase.IDLE
    assert act.locked_direction is None
    assert act.scroll_delta == 0.0
    assert act.action_type == ActionType.NONE
    assert act.status_text == "AMBIGUOUS"


def test_spread_increases_speed_with_ema_and_cap() -> None:
    raw_cfg = replace(default_config(), smoothing_alpha=1.0, pinch_max_speed=12.0)
    smooth_cfg = replace(raw_cfg, smoothing_alpha=0.35)
    inv_cfg = replace(raw_cfg, invert_scroll=True)

    eng_small = PinchGestureEngine(raw_cfg)
    _enter_pinched(eng_small, direction=1, t0=0.0)
    a_small = eng_small.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.55),
        timestamp_s=0.1,
    )

    eng_large = PinchGestureEngine(raw_cfg)
    _enter_pinched(eng_large, direction=1, t0=0.0)
    a_large = eng_large.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.95),
        timestamp_s=0.1,
    )

    assert a_small.scroll_speed > 0.0
    assert a_large.scroll_speed > a_small.scroll_speed
    assert a_large.scroll_delta > a_small.scroll_delta > 0.0

    e_smooth = PinchGestureEngine(smooth_cfg)
    e_raw = PinchGestureEngine(raw_cfg)
    e_inv = PinchGestureEngine(inv_cfg)

    _enter_pinched(e_smooth, direction=1, t0=0.0)
    _enter_pinched(e_raw, direction=1, t0=0.0)
    _enter_pinched(e_inv, direction=1, t0=0.0)

    huge = make_pinch_hand(index_ratio=0.70, middle_ratio=5.0)
    a_smooth = e_smooth.update(huge, timestamp_s=0.1)
    a_raw = e_raw.update(huge, timestamp_s=0.1)
    a_inv = e_inv.update(huge, timestamp_s=0.1)

    assert a_raw.scroll_speed == pytest.approx(12.0)
    assert a_raw.scroll_delta == pytest.approx(12.0 * 0.1)
    assert a_smooth.scroll_speed == pytest.approx(12.0 * 0.35)
    assert a_smooth.scroll_delta == pytest.approx(a_raw.scroll_delta * 0.35)
    assert a_inv.scroll_delta == pytest.approx(-a_raw.scroll_delta)


@pytest.mark.parametrize("direction", [1, -1])
def test_close_locked_pair_sets_speed_zero_and_keeps_lock(
    pinch_engine: PinchGestureEngine,
    direction: int,
) -> None:
    _enter_scrolling(pinch_engine, direction=direction, spread_ratio=0.80, t0=0.0)

    # Close locked pair <= pinch_close_ratio (0.35) across > step_timeout_s (2.0s)
    t = 0.2
    while t <= 3.0:
        closed_hand = (
            make_pinch_hand(index_ratio=0.30, middle_ratio=0.70)
            if direction < 0
            else make_pinch_hand(index_ratio=0.70, middle_ratio=0.30)
        )
        paused = pinch_engine.update(closed_hand, timestamp_s=t)
        assert paused.phase == GesturePhase.SCROLLING
        assert paused.locked_direction == direction
        assert paused.scroll_speed == 0.0
        assert paused.scroll_delta == 0.0
        assert paused.action_type == ActionType.NONE
        t += 0.5

    reopen_hand = (
        make_pinch_hand(index_ratio=0.80, middle_ratio=0.70)
        if direction < 0
        else make_pinch_hand(index_ratio=0.70, middle_ratio=0.80)
    )
    resumed = pinch_engine.update(reopen_hand, timestamp_s=3.5)
    assert resumed.phase == GesturePhase.SCROLLING
    assert resumed.locked_direction == direction
    assert resumed.action_type == ActionType.SCROLL
    assert (resumed.scroll_delta > 0.0) if direction > 0 else (resumed.scroll_delta < 0.0)


def test_switch_pair_from_pinched_and_scrolling() -> None:
    # From PINCHED (DOWN) -> PINCHED (UP), verify step_timeout_s resets
    eng1 = PinchGestureEngine(default_config())
    _enter_pinched(eng1, direction=-1, t0=0.0)
    # Wait 1.5s in PINCHED (DOWN), then switch to middle pinch
    switched_up = eng1.update(
        make_pinch_hand(index_ratio=0.55, middle_ratio=0.20),
        timestamp_s=1.5,
    )
    assert switched_up.phase == GesturePhase.PINCHED
    assert switched_up.locked_direction == 1
    assert switched_up.scroll_speed == 0.0
    assert switched_up.status_text == "PINCHED (UP)"

    # At t=2.5 (1.0s after switch, 2.5s since original pinch), must still be PINCHED (UP)
    still_pinched = eng1.update(
        make_pinch_hand(index_ratio=0.55, middle_ratio=0.20),
        timestamp_s=2.5,
    )
    assert still_pinched.phase == GesturePhase.PINCHED
    assert still_pinched.locked_direction == 1

    # From SCROLLING (UP) -> PINCHED (DOWN)
    switched_scroll = eng1.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.80),
        timestamp_s=2.6,
    )
    assert switched_scroll.phase == GesturePhase.SCROLLING
    assert switched_scroll.locked_direction == 1

    switched_down = eng1.update(
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.55),
        timestamp_s=2.7,
    )
    assert switched_down.phase == GesturePhase.PINCHED
    assert switched_down.locked_direction == -1
    assert switched_down.scroll_speed == 0.0
    assert switched_down.status_text == "PINCHED (DOWN)"

    # From SCROLLING (DOWN) -> PINCHED (UP)
    eng2 = PinchGestureEngine(default_config())
    _enter_scrolling(eng2, direction=-1, spread_ratio=0.80, t0=0.0)
    back_to_up = eng2.update(
        make_pinch_hand(index_ratio=0.55, middle_ratio=0.20),
        timestamp_s=0.2,
    )
    assert back_to_up.phase == GesturePhase.PINCHED
    assert back_to_up.locked_direction == 1
    assert back_to_up.scroll_speed == 0.0

    # From SCROLLING (DOWN), closing both pairs (0.30, 0.30) must NOT switch; stops speed to 0.0
    eng3 = PinchGestureEngine(default_config())
    _enter_scrolling(eng3, direction=-1, spread_ratio=0.80, t0=0.0)
    both_closed = eng3.update(
        make_pinch_hand(index_ratio=0.30, middle_ratio=0.30),
        timestamp_s=0.2,
    )
    assert both_closed.phase == GesturePhase.SCROLLING
    assert both_closed.locked_direction == -1
    assert both_closed.scroll_speed == 0.0
    assert both_closed.scroll_delta == 0.0
    assert both_closed.action_type == ActionType.NONE


@pytest.mark.parametrize(
    ("phase_name", "direction"),
    [
        ("AMBIGUOUS", None),
        ("PINCHED", -1),
        ("PINCHED", 1),
        ("SCROLLING", -1),
        ("SCROLLING", 1),
    ],
)
def test_fist_cancels_from_every_state(
    phase_name: str,
    direction: int | None,
) -> None:
    eng = PinchGestureEngine(default_config())
    if phase_name == "AMBIGUOUS":
        act = eng.update(make_pinch_hand(index_ratio=0.20, middle_ratio=0.25), timestamp_s=0.0)
        assert act.status_text == "AMBIGUOUS"
    elif phase_name == "PINCHED":
        assert direction is not None
        _enter_pinched(eng, direction=direction, t0=0.0)
    else:
        assert direction is not None
        _enter_scrolling(eng, direction=direction, spread_ratio=0.80, t0=0.0)

    reset_act = eng.update(make_fist(), timestamp_s=0.5)
    assert reset_act.phase == GesturePhase.IDLE
    assert reset_act.locked_direction is None
    assert reset_act.scroll_delta == 0.0
    assert reset_act.action_type == ActionType.NONE
    assert reset_act.status_text == "IDLE"


def test_pinch_poses_not_misclassified_as_fist() -> None:
    cfg = default_config()

    # Case 1: Index pinch (4, 8) where all 4 fingers appear folded to classify_pose,
    # while index tip (8) stays outside MCP (5).
    lm_idx = make_pinch_hand(index_ratio=0.15, middle_ratio=0.75)
    # Curl middle finger inside wrist->PIP so classify_pose sees middle as folded
    lm_idx[10] = Landmark(lm_idx[9].x, lm_idx[9].y - 0.04, 0.0)
    lm_idx[12] = Landmark(lm_idx[9].x, lm_idx[9].y + 0.02, 0.0)
    # Place index PIP (6) slightly farther from wrist (0) than tip (8), while tip (8) > MCP (5)
    lm_idx[6] = Landmark(
        lm_idx[5].x + (lm_idx[8].x - lm_idx[5].x) * 1.15,
        lm_idx[5].y + (lm_idx[8].y - lm_idx[5].y) * 1.15,
        0.0,
    )
    assert classify_pose(lm_idx) == HandPose.FIST
    assert not is_fist_pose(lm_idx, cfg.pinch_close_ratio)

    eng_idx = PinchGestureEngine(cfg)
    act_idx = eng_idx.update(lm_idx, timestamp_s=0.0)
    assert act_idx.phase == GesturePhase.PINCHED
    assert act_idx.locked_direction == -1

    # Case 2: Middle pinch (4, 12) where all 4 fingers appear folded to classify_pose,
    # while middle tip (12) stays outside MCP (9).
    lm_mid = make_pinch_hand(index_ratio=0.75, middle_ratio=0.15)
    # Curl index finger inside wrist->PIP so classify_pose sees index as folded
    lm_mid[6] = Landmark(lm_mid[5].x, lm_mid[5].y - 0.04, 0.0)
    lm_mid[8] = Landmark(lm_mid[5].x, lm_mid[5].y + 0.02, 0.0)
    # Place middle PIP (10) slightly farther from wrist (0) than tip (12), while tip (12) > MCP (9)
    lm_mid[10] = Landmark(
        lm_mid[9].x + (lm_mid[12].x - lm_mid[9].x) * 1.15,
        lm_mid[9].y + (lm_mid[12].y - lm_mid[9].y) * 1.15,
        0.0,
    )
    assert classify_pose(lm_mid) == HandPose.FIST
    assert not is_fist_pose(lm_mid, cfg.pinch_close_ratio)

    eng_mid = PinchGestureEngine(cfg)
    act_mid = eng_mid.update(lm_mid, timestamp_s=0.0)
    assert act_mid.phase == GesturePhase.PINCHED
    assert act_mid.locked_direction == 1


def test_hand_lost_grace_period_keeps_then_resets() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0)

    # In PINCHED: loss <= 0.3s keeps phase and locked_direction
    eng_pinch = PinchGestureEngine(cfg)
    _enter_pinched(eng_pinch, direction=-1, t0=0.0)
    lost_pinch = eng_pinch.update(None, timestamp_s=0.25)
    assert lost_pinch.phase == GesturePhase.PINCHED
    assert lost_pinch.locked_direction == -1
    assert lost_pinch.scroll_delta == 0.0
    assert lost_pinch.action_type == ActionType.NONE

    # In SCROLLING: loss <= 0.3s keeps state and avoids dt spike on return
    eng_scroll = PinchGestureEngine(cfg)
    _enter_scrolling(eng_scroll, direction=1, spread_ratio=0.85, t0=0.0)  # hand seen at t=0.1

    lost1 = eng_scroll.update(None, timestamp_s=0.25)
    lost2 = eng_scroll.update(None, timestamp_s=0.35)  # 0.25s since t=0.1 <= 0.3s
    assert lost1.phase == GesturePhase.SCROLLING
    assert lost2.phase == GesturePhase.SCROLLING
    assert lost2.locked_direction == 1
    assert lost2.scroll_delta == 0.0
    assert lost2.action_type == ActionType.NONE

    # Hand returns at t=0.40 -> dt from prev_timestamp (0.35) must be 0.05s, not 0.30s
    resumed = eng_scroll.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.85),
        timestamp_s=0.40,
    )
    expected_speed = compute_pinch_scroll_speed(0.85, cfg)
    assert resumed.phase == GesturePhase.SCROLLING
    assert resumed.locked_direction == 1
    assert resumed.scroll_delta == pytest.approx(expected_speed * 0.05)

    # Loss > 0.3s (0.35s since t=0.40 -> t=0.75) resets to IDLE
    expired = eng_scroll.update(None, timestamp_s=0.75)
    assert expired.phase == GesturePhase.IDLE
    assert expired.locked_direction is None
    assert expired.scroll_delta == 0.0


def test_step_timeout_applies_only_to_pinched(
    pinch_engine: PinchGestureEngine,
) -> None:
    _enter_pinched(pinch_engine, direction=-1, t0=0.0)
    pinched_hand = make_pinch_hand(index_ratio=0.20, middle_ratio=0.70)

    still_pinched = pinch_engine.update(pinched_hand, timestamp_s=1.5)
    assert still_pinched.phase == GesturePhase.PINCHED

    timed_out = pinch_engine.update(pinched_hand, timestamp_s=2.0)
    assert timed_out.phase == GesturePhase.IDLE
    assert timed_out.locked_direction is None
    assert timed_out.scroll_delta == 0.0

    # SCROLLING: neither open scrolling nor closed-paused times out over > 5.0s
    eng_scroll = PinchGestureEngine(default_config())
    _enter_scrolling(eng_scroll, direction=1, spread_ratio=0.85, t0=0.0)

    t = 0.2
    while t <= 5.5:
        act = eng_scroll.update(
            make_pinch_hand(index_ratio=0.70, middle_ratio=0.85),
            timestamp_s=t,
        )
        assert act.phase == GesturePhase.SCROLLING
        assert act.action_type == ActionType.SCROLL
        t += 0.5

    while t <= 11.0:
        paused = eng_scroll.update(
            make_pinch_hand(index_ratio=0.70, middle_ratio=0.25),
            timestamp_s=t,
        )
        assert paused.phase == GesturePhase.SCROLLING
        assert paused.locked_direction == 1
        assert paused.scroll_speed == 0.0
        t += 0.5


def test_scroll_delta_sign_and_unit_matches_classic_and_win_input() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0, deadzone=0.04, sensitivity=18.0)

    # Classic GestureEngine convention: moving hand upward (y decreases) -> positive scroll_delta (scroll up),
    # moving hand downward (y increases) -> negative scroll_delta (scroll down), in wheel notches.
    classic = GestureEngine(cfg)
    classic.update(make_v_sign(0.5, 0.50), timestamp_s=0.0)
    classic_up = classic.update(make_v_sign(0.5, 0.40), timestamp_s=0.1)
    classic.reset()
    classic.update(make_v_sign(0.5, 0.50), timestamp_s=0.2)
    classic_down = classic.update(make_v_sign(0.5, 0.65), timestamp_s=0.3)

    assert classic_up.scroll_delta > 0.0
    assert classic_down.scroll_delta < 0.0

    # Pinch engine must match: middle pair (4, 12) = UP (+1) -> positive scroll_delta,
    # index pair (4, 8) = DOWN (-1) -> negative scroll_delta, in wheel notches (notches/sec * dt).
    pinch_up_eng = PinchGestureEngine(cfg)
    _enter_pinched(pinch_up_eng, direction=1, t0=0.0)
    pinch_up = pinch_up_eng.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.85),
        timestamp_s=0.1,
    )

    pinch_down_eng = PinchGestureEngine(cfg)
    _enter_pinched(pinch_down_eng, direction=-1, t0=0.0)
    pinch_down = pinch_down_eng.update(
        make_pinch_hand(index_ratio=0.85, middle_ratio=0.70),
        timestamp_s=0.1,
    )

    assert pinch_up.locked_direction == 1
    assert pinch_up.scroll_delta > 0.0
    assert pinch_down.locked_direction == -1
    assert pinch_down.scroll_delta < 0.0

    # Verify WindowsSendInputController.scroll treats +delta as +mouseData (scroll up)
    # and -delta as negative two's complement mouseData (scroll down), scaled by WHEEL_DELTA (120).
    sent_mouse_data: list[int] = []
    ctrl = object.__new__(WindowsSendInputController)
    ctrl._scroll_accumulator = 0.0
    ctrl._send = lambda inputs: sent_mouse_data.append(int(inputs[0].union.mi.mouseData))  # type: ignore[method-assign]

    ctrl.scroll(1.0)   # 1.0 notch up -> +120
    ctrl.scroll(-1.0)  # 1.0 notch down -> -120 (0xFFFFFF88)

    assert sent_mouse_data[0] == WHEEL_DELTA
    assert sent_mouse_data[1] == ((-WHEEL_DELTA) & 0xFFFFFFFF)


def test_tiny_hand_and_classic_gestures_ignored(
    pinch_engine: PinchGestureEngine,
) -> None:
    _enter_scrolling(pinch_engine, direction=1, spread_ratio=0.85, t0=0.0)
    tiny = make_pinch_hand(index_ratio=0.70, middle_ratio=0.85, scale=0.1)
    assert hand_size(tiny) < default_config().pinch_min_hand_size
    act_tiny = pinch_engine.update(tiny, timestamp_s=0.2)
    assert act_tiny.phase == GesturePhase.IDLE
    assert act_tiny.locked_direction is None

    # Classic OPEN_PALM hold never toggles DISABLED
    t = 1.0
    while t <= 3.0:
        act = pinch_engine.update(make_open_palm(0.5, 0.5), timestamp_s=t)
        assert act.action_type != ActionType.TOGGLE_ENABLED
        assert act.mode == AppMode.ENABLED
        t += 0.1

    t = 4.0
    while t <= 6.0:
        act = pinch_engine.update(
            make_pinch_hand(index_ratio=0.8, middle_ratio=0.8, other_fingers_extended=True),
            timestamp_s=t,
        )
        assert act.action_type != ActionType.TOGGLE_ENABLED
        assert act.mode == AppMode.ENABLED
        t += 0.1

    # Classic horizontal swipe never navigates
    for factory in (make_open_palm, make_other):
        for x_pos, ts in ((0.2, 7.0), (0.7, 7.1), (0.2, 7.2)):
            act = pinch_engine.update(factory(x_pos, 0.5), timestamp_s=ts)
            assert act.action_type not in (ActionType.SWIPE_BACK, ActionType.SWIPE_FORWARD)

    # Classic V_SIGN never scrolls
    for y_pos, ts in ((0.5, 8.0), (0.2, 8.1), (0.8, 8.2)):
        act = pinch_engine.update(make_v_sign(0.5, y_pos), timestamp_s=ts)
        assert act.action_type != ActionType.SCROLL
        assert act.scroll_delta == 0.0

    # Classic FIST never enters PAUSED
    fist_act = pinch_engine.update(make_fist(), timestamp_s=9.0)
    assert fist_act.phase != GesturePhase.PAUSED
    assert fist_act.phase == GesturePhase.IDLE
