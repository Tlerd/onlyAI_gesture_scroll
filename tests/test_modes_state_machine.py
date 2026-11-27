from __future__ import annotations

from dataclasses import replace

import pytest

from gesture_scroll.app import FrameRateLimiter, target_fps_for_action
from gesture_scroll.config import default_config
from gesture_scroll.modes import (
    ModesGestureEngine,
    count_extended_fingers,
    fingertip_centroid,
    is_bunched_pose,
    is_thumbs_up,
)
from gesture_scroll.pinch import is_fist_pose
from gesture_scroll.types import (
    ActionType,
    AppMode,
    GestureAction,
    GesturePhase,
    LockedMode,
)
from gesture_scroll.win_input import (
    INPUT_KEYBOARD,
    KEYEVENTF_KEYUP,
    VK_DOWN,
    VK_ESCAPE,
    VK_LEFT,
    VK_RIGHT,
    VK_UP,
    WindowsSendInputController,
)
from tests.conftest import (
    make_bunch,
    make_fingers,
    make_fist,
    make_one_finger_middle_on_thumb,
    make_open_palm,
    make_pinch_hand,
    make_thumbs_up,
)


def _wake_engine(engine: ModesGestureEngine, t0: float = 0.0) -> float:
    thumb = make_thumbs_up()
    a0 = engine.update(thumb, timestamp_s=t0)
    assert a0.phase == GesturePhase.SLEEPING
    t_awake = t0 + engine.config.wake_hold_s
    a1 = engine.update(thumb, timestamp_s=t_awake)
    assert a1.phase == GesturePhase.IDLE
    assert a1.mode == AppMode.ENABLED
    return t_awake


def _lock_mode(
    engine: ModesGestureEngine,
    finger_count: int,
    t0: float = 0.0,
) -> float:
    t_awake = _wake_engine(engine, t0=t0)
    t_sel = t_awake + 0.1
    hand = make_fingers(finger_count)
    a0 = engine.update(hand, timestamp_s=t_sel)
    assert a0.phase == GesturePhase.SELECTING
    t_locked = t_sel + engine.config.mode_select_hold_s
    a1 = engine.update(hand, timestamp_s=t_locked)
    assert a1.active_mode is not None
    return t_locked


def _arm_bunch_clutch(
    engine: ModesGestureEngine,
    cx: float = 0.5,
    cy: float = 0.5,
    t0: float = 3.0,
) -> float:
    bunch = make_bunch(cx=cx, cy=cy)
    a0 = engine.update(bunch, timestamp_s=t0)
    assert a0.action_type == ActionType.NONE
    assert "HOLD" in a0.status_text
    t_armed = t0 + engine.config.clutch_hold_s
    a1 = engine.update(bunch, timestamp_s=t_armed)
    assert a1.action_type == ActionType.NONE
    assert a1.anchor_x == pytest.approx(cx)
    assert a1.anchor_y == pytest.approx(cy)
    assert "ARMED" in a1.status_text
    return t_armed


def test_finger_counting_ignores_thumb() -> None:
    for count in range(5):
        assert count_extended_fingers(make_fingers(count, thumb_extended=True)) == count
        assert count_extended_fingers(make_fingers(count, thumb_extended=False)) == count


def test_starts_asleep_and_ignores_all_gestures(
    modes_engine: ModesGestureEngine,
) -> None:
    t = 0.0
    for pose in (
        None,
        make_fingers(1),
        make_fingers(2),
        make_fingers(3),
        make_fingers(4),
        make_fist(),
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70),
        make_bunch(),
    ):
        for dt in (0.0, 1.5):
            act = modes_engine.update(pose, timestamp_s=t + dt)
            assert act.phase == GesturePhase.SLEEPING
            assert act.mode == AppMode.DISABLED
            assert act.action_type == ActionType.NONE
            assert act.active_mode is None
            assert "Thumbs up 1s" in act.status_text
        t += 2.0


def test_thumbs_up_hold_wakes_and_shorter_hold_does_not(
    modes_engine: ModesGestureEngine,
) -> None:
    a0 = modes_engine.update(make_thumbs_up(cx=0.5, cy=0.5), timestamp_s=0.0)
    assert a0.phase == GesturePhase.SLEEPING
    assert a0.hold_progress == pytest.approx(0.0)

    a_mid = modes_engine.update(make_thumbs_up(cx=0.5, cy=0.5), timestamp_s=0.5)
    assert a_mid.phase == GesturePhase.SLEEPING
    assert a_mid.hold_progress == pytest.approx(0.5)

    a_almost = modes_engine.update(make_thumbs_up(cx=0.5, cy=0.5), timestamp_s=0.9)
    assert a_almost.phase == GesturePhase.SLEEPING
    assert a_almost.hold_progress == pytest.approx(0.9)

    # Strong hand movement resets the wake hold timer.
    a_moved = modes_engine.update(make_thumbs_up(cx=0.7, cy=0.5), timestamp_s=1.0)
    assert a_moved.phase == GesturePhase.SLEEPING
    assert a_moved.hold_progress == pytest.approx(0.0)

    # Dropping thumbs-up resets the wake hold timer.
    a_drop = modes_engine.update(make_fingers(4), timestamp_s=1.5)
    assert a_drop.phase == GesturePhase.SLEEPING
    assert a_drop.hold_progress == pytest.approx(0.0)

    # Holding steady for wake_hold_s (1.0s) wakes to AWAKE IDLE.
    modes_engine.update(make_thumbs_up(cx=0.5, cy=0.5), timestamp_s=2.0)
    a_awake = modes_engine.update(make_thumbs_up(cx=0.5, cy=0.5), timestamp_s=3.0)
    assert a_awake.phase == GesturePhase.IDLE
    assert a_awake.mode == AppMode.ENABLED
    assert a_awake.active_mode is None
    assert a_awake.status_text == "AWAKE | SELECT"


def test_thumbs_up_is_not_treated_as_fist() -> None:
    assert is_thumbs_up(make_thumbs_up())
    assert not is_fist_pose(make_thumbs_up(), 0.35)
    assert not is_thumbs_up(make_fist())
    assert is_fist_pose(make_fist(), 0.35)

    # Holding thumbs-up long in AWAKE must not trigger fist sleep.
    eng = ModesGestureEngine(default_config())
    t = _wake_engine(eng, t0=0.0)
    for dt in (0.5, 1.0, 2.0):
        act = eng.update(make_thumbs_up(), timestamp_s=t + dt)
        assert act.phase == GesturePhase.IDLE
        assert act.mode == AppMode.ENABLED

    # Holding thumbs-up long in a locked mode must not trigger fist exit.
    for count, expected_mode in (
        (1, LockedMode.SCROLL),
        (2, LockedMode.ARROWS),
        (3, LockedMode.NAVIGATE),
    ):
        eng_m = ModesGestureEngine(default_config())
        t_locked = _lock_mode(eng_m, count, t0=0.0)
        for dt in (0.2, 0.5, 1.0):
            act = eng_m.update(make_thumbs_up(), timestamp_s=t_locked + dt)
            assert act.active_mode == expected_mode
            assert act.phase != GesturePhase.SLEEPING


def test_auto_sleep_after_idle_drops_locked_mode() -> None:
    # 1. Unlocked AWAKE sleeps after 10s idle (stays awake before 10s).
    eng = ModesGestureEngine(default_config())
    t_awake = _wake_engine(eng, t0=0.0)
    still_awake = eng.update(make_fingers(4), timestamp_s=t_awake + 9.9)
    assert still_awake.phase == GesturePhase.IDLE
    slept = eng.update(make_fingers(4), timestamp_s=t_awake + 10.0)
    assert slept.phase == GesturePhase.SLEEPING
    assert slept.active_mode is None

    # 2. Each locked mode stays locked < 10s idle and sleeps at >= 10s idle (even with no hand & mode_timeout_s=0).
    for count, expected_mode in (
        (1, LockedMode.SCROLL),
        (2, LockedMode.ARROWS),
        (3, LockedMode.NAVIGATE),
    ):
        eng_m = ModesGestureEngine(default_config())
        assert eng_m.config.mode_timeout_s == 0.0
        t_locked = _lock_mode(eng_m, count, t0=0.0)

        keep = eng_m.update(None, timestamp_s=t_locked + 9.9)
        assert keep.active_mode == expected_mode
        assert keep.phase != GesturePhase.SLEEPING

        auto_slept = eng_m.update(None, timestamp_s=t_locked + 10.0)
        assert auto_slept.phase == GesturePhase.SLEEPING
        assert auto_slept.active_mode is None
        assert auto_slept.mode == AppMode.DISABLED


def test_auto_sleep_paused_while_clutch_armed_or_pinch_active() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0)

    # 1. Holding selection pauses idle timer until selection ends.
    eng_sel = ModesGestureEngine(cfg)
    t_awake = _wake_engine(eng_sel, t0=0.0)
    eng_sel.update(make_fingers(4), timestamp_s=t_awake + 9.0)
    sel = eng_sel.update(make_fingers(1), timestamp_s=t_awake + 9.5)
    assert sel.phase == GesturePhase.SELECTING
    # Switch finger count to stay in SELECTING past 10s since wake.
    sel2 = eng_sel.update(make_fingers(2), timestamp_s=t_awake + 10.2)
    assert sel2.phase == GesturePhase.SELECTING

    # 2. ARROWS & NAVIGATE: clutch HOLDING and ARMED pause auto-sleep across > 10s.
    for count in (2, 3):
        eng_c = ModesGestureEngine(cfg)
        t_locked = _lock_mode(eng_c, count, t0=0.0)
        # Hold bunch for clutch_hold_s (1.0s) starting at +9.5s -> arms at +10.5s.
        hold1 = eng_c.update(make_bunch(), timestamp_s=t_locked + 9.5)
        assert "HOLD" in hold1.status_text
        armed = eng_c.update(make_bunch(), timestamp_s=t_locked + 10.5)
        assert "ARMED" in armed.status_text
        # Stay ARMED well past 10s more without sleeping.
        still_armed = eng_c.update(make_bunch(), timestamp_s=t_locked + 25.0)
        assert still_armed.phase == GesturePhase.ACTIVE
        assert "ARMED" in still_armed.status_text
        # Release clutch (2 unbunched frames -> cancel), then idle 10s -> sleeps.
        eng_c.update(make_bunch(spread_ratio=0.40), timestamp_s=t_locked + 25.1)
        eng_c.update(make_bunch(spread_ratio=0.40), timestamp_s=t_locked + 25.2)
        not_yet = eng_c.update(make_fingers(4), timestamp_s=t_locked + 35.1)
        assert not_yet.phase == GesturePhase.ACTIVE
        slept = eng_c.update(make_fingers(4), timestamp_s=t_locked + 35.2)
        assert slept.phase == GesturePhase.SLEEPING

    # 3. SCROLL: PINCHED and SCROLLING (even at speed 0.0) pause auto-sleep across > 10s.
    eng_s = ModesGestureEngine(cfg)
    t_s = _lock_mode(eng_s, 1, t0=0.0)
    pinched = eng_s.update(
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70), timestamp_s=t_s + 9.5
    )
    assert pinched.phase == GesturePhase.PINCHED
    scrolling = eng_s.update(
        make_pinch_hand(index_ratio=0.60, middle_ratio=0.70), timestamp_s=t_s + 10.5
    )
    assert scrolling.phase == GesturePhase.SCROLLING
    # Closed pair (speed 0.0) for 15s stays active and does not sleep.
    paused_zero = eng_s.update(
        make_pinch_hand(index_ratio=0.30, middle_ratio=0.70), timestamp_s=t_s + 25.5
    )
    assert paused_zero.phase == GesturePhase.SCROLLING
    assert paused_zero.scroll_speed == 0.0

    # Release to IDLE (after lost_hand_grace_s), then idle 10s since last active frame (t_s + 25.6) -> sleeps.
    eng_s.update(make_fingers(4), timestamp_s=t_s + 25.6)
    eng_s.update(None, timestamp_s=t_s + 26.0)  # > lost_hand_grace_s -> PinchGestureEngine resets to IDLE
    still_in_scroll = eng_s.update(None, timestamp_s=t_s + 35.5)
    assert still_in_scroll.active_mode == LockedMode.SCROLL
    slept_s = eng_s.update(None, timestamp_s=t_s + 35.6)
    assert slept_s.phase == GesturePhase.SLEEPING


def test_fist_hold_1s_when_unlocked_sleeps_and_shorter_does_not() -> None:
    eng = ModesGestureEngine(default_config())
    t_awake = _wake_engine(eng, t0=0.0)

    f0 = eng.update(make_fist(), timestamp_s=t_awake + 0.1)
    assert f0.phase == GesturePhase.IDLE
    assert f0.hold_progress == pytest.approx(0.0)

    f_mid = eng.update(make_fist(), timestamp_s=t_awake + 0.6)
    assert f_mid.phase == GesturePhase.IDLE
    assert f_mid.hold_progress == pytest.approx(0.5)
    assert "SLEEP" in f_mid.status_text

    # Releasing fist resets timer.
    rel = eng.update(make_fingers(4), timestamp_s=t_awake + 0.8)
    assert rel.phase == GesturePhase.IDLE
    assert rel.hold_progress == pytest.approx(0.0)

    # Holding fist for full 1.0s sleeps.
    eng.update(make_fist(), timestamp_s=t_awake + 1.0)
    f_almost = eng.update(make_fist(), timestamp_s=t_awake + 1.9)
    assert f_almost.phase == GesturePhase.IDLE
    slept = eng.update(make_fist(), timestamp_s=t_awake + 2.0)
    assert slept.phase == GesturePhase.SLEEPING
    assert slept.active_mode is None


def test_fist_hold_0_3s_in_locked_mode_exits_to_selection_only() -> None:
    for finger_count, expected_mode in (
        (1, LockedMode.SCROLL),
        (2, LockedMode.ARROWS),
        (3, LockedMode.NAVIGATE),
    ):
        eng = ModesGestureEngine(default_config())
        t_locked = _lock_mode(eng, finger_count, t0=0.0)

        # Short fist (< 0.3s) stays in mode.
        f0 = eng.update(make_fist(), timestamp_s=t_locked + 0.1)
        assert f0.active_mode == expected_mode
        assert f0.action_type == ActionType.NONE

        f_short = eng.update(make_fist(), timestamp_s=t_locked + 0.3)
        assert f_short.active_mode == expected_mode
        assert f_short.action_type == ActionType.NONE

        # Release fist -> resets exit timer.
        rel = eng.update(make_fingers(4), timestamp_s=t_locked + 0.4)
        assert rel.active_mode == expected_mode

        # Hold fist >= 0.3s -> exits to AWAKE selection (never directly to SLEEP).
        eng.update(make_fist(), timestamp_s=t_locked + 0.5)
        f_mid = eng.update(make_fist(), timestamp_s=t_locked + 0.7)
        assert f_mid.active_mode == expected_mode
        assert f_mid.hold_progress > 0.0

        exited = eng.update(make_fist(), timestamp_s=t_locked + 0.8)
        assert exited.phase == GesturePhase.IDLE
        assert exited.mode == AppMode.ENABLED
        assert exited.active_mode is None
        assert exited.action_type == ActionType.NONE

        # Keeping the fist held right after exit must NOT sleep because of latch.
        for dt in (0.9, 1.5, 2.5):
            latched = eng.update(make_fist(), timestamp_s=t_locked + dt)
            assert latched.phase == GesturePhase.IDLE
            assert latched.mode == AppMode.ENABLED

        # Releasing fist unlatches; a fresh 1.0s fist then sleeps.
        eng.update(make_fingers(4), timestamp_s=t_locked + 2.6)
        eng.update(make_fist(), timestamp_s=t_locked + 2.7)
        slept = eng.update(make_fist(), timestamp_s=t_locked + 3.7)
        assert slept.phase == GesturePhase.SLEEPING

    # Holding thumb-index or thumb-middle pinch for > 0.3s must NOT be misclassified as fist exit.
    eng_pinch = ModesGestureEngine(default_config())
    t_p = _lock_mode(eng_pinch, 1, t0=0.0)
    for idx_r, mid_r in ((0.20, 0.70), (0.70, 0.20)):
        hand = make_pinch_hand(
            index_ratio=idx_r, middle_ratio=mid_r, other_fingers_extended=False
        )
        for dt in (0.1, 0.3, 0.5, 0.7):
            act = eng_pinch.update(hand, timestamp_s=t_p + dt)
            assert act.active_mode == LockedMode.SCROLL


def test_mode_selection_requires_1_0s_hold(
    modes_engine: ModesGestureEngine,
) -> None:
    t_awake = _wake_engine(modes_engine, t0=0.0)
    hand2 = make_fingers(2)

    a0 = modes_engine.update(hand2, timestamp_s=t_awake + 0.1)
    assert a0.phase == GesturePhase.SELECTING
    assert a0.active_mode is None
    assert a0.hold_progress == pytest.approx(0.0)
    assert a0.status_text == "SELECT: 2 fingers 0%"

    a_half = modes_engine.update(hand2, timestamp_s=t_awake + 0.6)
    assert a_half.phase == GesturePhase.SELECTING
    assert a_half.hold_progress == pytest.approx(0.5)
    assert a_half.status_text == "SELECT: 2 fingers 50%"

    a_nine = modes_engine.update(hand2, timestamp_s=t_awake + 1.0)
    assert a_nine.phase == GesturePhase.SELECTING
    assert a_nine.hold_progress == pytest.approx(0.9)

    # Switching finger count resets the hold timer.
    hand1 = make_fingers(1)
    a_switch = modes_engine.update(hand1, timestamp_s=t_awake + 1.1)
    assert a_switch.phase == GesturePhase.SELECTING
    assert a_switch.active_mode is None
    assert a_switch.hold_progress == pytest.approx(0.0)
    assert a_switch.status_text == "SELECT: 1 finger 0%"

    # Still < 1.0s since switching at t_awake + 1.1.
    a_not_yet = modes_engine.update(hand1, timestamp_s=t_awake + 2.0)
    assert a_not_yet.phase == GesturePhase.SELECTING
    assert a_not_yet.active_mode is None

    # Reaches 1.0s since t_awake + 1.1 -> locks SCROLL.
    a_locked = modes_engine.update(hand1, timestamp_s=t_awake + 2.1)
    assert a_locked.active_mode == LockedMode.SCROLL
    assert a_locked.action_type == ActionType.NONE


@pytest.mark.parametrize(
    ("finger_count", "expected_mode"),
    [
        (1, LockedMode.SCROLL),
        (2, LockedMode.ARROWS),
        (3, LockedMode.NAVIGATE),
    ],
)
def test_each_finger_count_selects_expected_mode(
    finger_count: int,
    expected_mode: LockedMode,
) -> None:
    eng = ModesGestureEngine(default_config())
    t_awake = _wake_engine(eng, t0=0.0)
    a0 = eng.update(make_fingers(finger_count), timestamp_s=t_awake + 0.1)
    assert a0.phase == GesturePhase.SELECTING
    assert a0.active_mode is None

    a_lock = eng.update(make_fingers(finger_count), timestamp_s=t_awake + 1.1)
    assert a_lock.active_mode == expected_mode
    assert a_lock.action_type == ActionType.NONE


def test_zero_and_four_fingers_select_nothing(
    modes_engine: ModesGestureEngine,
) -> None:
    t_awake = _wake_engine(modes_engine, t0=0.0)
    # 4 fingers and thumbs-up never select a mode and never sleep before idle timeout.
    t = t_awake + 0.1
    for pose in (make_fingers(4), make_thumbs_up()):
        for step in (0.0, 0.5, 1.0, 1.5):
            act = modes_engine.update(pose, timestamp_s=t + step)
            assert act.phase == GesturePhase.IDLE
            assert act.active_mode is None
            assert act.action_type == ActionType.NONE
        t += 2.0

    # 0 fingers (make_fingers(0) = fist) selects nothing before 1.0s, and sleeps at 1.0s.
    fist = make_fingers(0)
    for step in (0.0, 0.5, 0.9):
        act = modes_engine.update(fist, timestamp_s=t + step)
        assert act.phase == GesturePhase.IDLE
        assert act.active_mode is None
        assert act.action_type == ActionType.NONE
    slept = modes_engine.update(fist, timestamp_s=t + 1.0)
    assert slept.phase == GesturePhase.SLEEPING


def test_locked_mode_ignores_hand_shape_changes_including_one_finger_middle_on_thumb() -> None:
    eng_scroll = ModesGestureEngine(default_config())
    t_awake = _wake_engine(eng_scroll, t0=0.0)
    tricky = make_one_finger_middle_on_thumb()
    s0 = eng_scroll.update(tricky, timestamp_s=t_awake + 0.1)
    assert s0.phase == GesturePhase.SELECTING
    assert s0.phase != GesturePhase.PINCHED
    assert "PINCHED" not in s0.status_text

    s_mid = eng_scroll.update(tricky, timestamp_s=t_awake + 0.6)
    assert s_mid.phase == GesturePhase.SELECTING
    assert "PINCHED" not in s_mid.status_text

    s_lock = eng_scroll.update(tricky, timestamp_s=t_awake + 1.1)
    assert s_lock.active_mode == LockedMode.SCROLL
    assert s_lock.action_type == ActionType.NONE
    assert "PINCHED" not in s_lock.status_text

    for finger_count, expected_mode in (
        (1, LockedMode.SCROLL),
        (2, LockedMode.ARROWS),
        (3, LockedMode.NAVIGATE),
    ):
        eng = ModesGestureEngine(default_config())
        ts = _lock_mode(eng, finger_count, t0=0.0) + 0.1
        for pose in (
            make_fingers(1),
            make_fingers(2),
            make_fingers(3),
            make_fingers(4),
            make_open_palm(),
            make_pinch_hand(index_ratio=0.20, middle_ratio=0.70),
            make_pinch_hand(index_ratio=0.70, middle_ratio=0.20),
            make_one_finger_middle_on_thumb(),
        ):
            act = eng.update(pose, timestamp_s=ts)
            assert act.active_mode == expected_mode
            ts += 0.1


def test_default_only_fist_exits_mode_never_hand_absence() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0)
    assert cfg.mode_timeout_s == 0.0
    eng = ModesGestureEngine(cfg)
    t_locked = _lock_mode(eng, 1, t0=0.0)

    # Hand gone < sleep_after_idle_s (10s): mode stays SCROLL.
    for dt in (1.0, 5.0, 9.5):
        lost = eng.update(None, timestamp_s=t_locked + dt)
        assert lost.active_mode == LockedMode.SCROLL

    # Hand returns before 10s showing 2 or 3 fingers: still SCROLL, no reselection.
    for i, count in enumerate((2, 3, 2, 3)):
        back = eng.update(make_fingers(count), timestamp_s=t_locked + 9.6 + i * 0.05)
        assert back.active_mode == LockedMode.SCROLL

    # Hand gone >= sleep_after_idle_s (10s): auto-sleeps and drops locked mode.
    slept = eng.update(None, timestamp_s=t_locked + 10.0)
    assert slept.phase == GesturePhase.SLEEPING
    assert slept.active_mode is None

    # With auto-sleep disabled (sleep_after_idle_s=0.0), long absence keeps mode and only fist exits.
    cfg_no_sleep = replace(cfg, sleep_after_idle_s=0.0)
    eng_ns = ModesGestureEngine(cfg_no_sleep)
    t_ns = _lock_mode(eng_ns, 1, t0=0.0)
    for dt in (1.0, 10.0, 30.0):
        assert eng_ns.update(None, timestamp_s=t_ns + dt).active_mode == LockedMode.SCROLL
    for i, count in enumerate((2, 3, 2, 3)):
        assert eng_ns.update(make_fingers(count), timestamp_s=t_ns + 30.1 + i * 0.4).active_mode == LockedMode.SCROLL
    eng_ns.update(make_fist(), timestamp_s=t_ns + 32.0)
    exited = eng_ns.update(make_fist(), timestamp_s=t_ns + 32.3)
    assert exited.active_mode is None
    assert exited.phase == GesturePhase.IDLE


def test_hand_absence_short_keeps_mode_and_long_exits() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0, mode_timeout_s=3.0)

    # 1. SCROLL: short absence <= 0.3s keeps PINCHED/SCROLLING;
    #    medium absence (1.5s) keeps SCROLL mode but resets PinchGestureEngine to IDLE;
    #    long absence (> 3.0s) exits mode to AWAKE IDLE.
    eng_s = ModesGestureEngine(cfg)
    t_s = _lock_mode(eng_s, 1, t0=0.0)
    pinched = eng_s.update(
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70), timestamp_s=t_s + 0.1
    )
    assert pinched.phase == GesturePhase.PINCHED
    assert pinched.active_mode == LockedMode.SCROLL

    short_lost = eng_s.update(None, timestamp_s=t_s + 0.3)  # 0.2s <= 0.3s
    assert short_lost.active_mode == LockedMode.SCROLL
    assert short_lost.phase == GesturePhase.PINCHED

    med_lost = eng_s.update(None, timestamp_s=t_s + 1.6)  # 1.5s in (0.3, 3.0]
    assert med_lost.active_mode == LockedMode.SCROLL
    assert med_lost.phase == GesturePhase.IDLE

    long_lost = eng_s.update(None, timestamp_s=t_s + 3.2)  # 3.1s > 3.0s
    assert long_lost.active_mode is None
    assert long_lost.phase == GesturePhase.IDLE

    # 2. ARROWS: medium absence resets clutch; long absence exits.
    eng_a = ModesGestureEngine(cfg)
    t_a = _lock_mode(eng_a, 2, t0=0.0)
    t_armed = _arm_bunch_clutch(eng_a, cx=0.5, cy=0.5, t0=t_a + 0.1)
    # Lose hand for 1.5s (<= 3.0s, > 0.3s) -> resets clutch without firing arrow
    med_a = eng_a.update(None, timestamp_s=t_armed + 1.5)
    assert med_a.active_mode == LockedMode.ARROWS
    assert med_a.action_type == ActionType.NONE
    assert med_a.anchor_x is None
    # Hand returns at (0.8, 0.5) unbunched -> stays WAIT without firing
    back_a = eng_a.update(make_bunch(cx=0.8, cy=0.5, spread_ratio=0.40), timestamp_s=t_armed + 1.6)
    assert back_a.active_mode == LockedMode.ARROWS
    assert back_a.action_type == ActionType.NONE

    # Lose hand > 3.0s -> exits ARROWS
    long_a = eng_a.update(None, timestamp_s=t_armed + 4.7)
    assert long_a.active_mode is None
    assert long_a.phase == GesturePhase.IDLE


@pytest.mark.parametrize(
    ("dx", "dy", "expected_key"),
    [
        (0.10, 0.00, "right"),
        (-0.10, 0.00, "left"),
        (0.00, 0.10, "down"),
        (0.00, -0.10, "up"),
        (0.12, 0.09, "right"),   # dominant X
        (0.09, -0.12, "up"),     # dominant Y
        (-0.12, -0.09, "left"),  # dominant X
        (-0.09, 0.12, "down"),   # dominant Y
    ],
)
def test_arrows_bunch_hold_drag_each_direction_and_release_once(
    dx: float,
    dy: float,
    expected_key: str,
) -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=True)
    eng = ModesGestureEngine(cfg)
    t_locked = _lock_mode(eng, 2, t0=0.0)

    # Holding bunch < 1.0s stays in HOLD and does not arm.
    h0 = eng.update(make_bunch(cx=0.5, cy=0.5), timestamp_s=t_locked + 0.1)
    assert "HOLD" in h0.status_text
    assert h0.anchor_x is None
    h_mid = eng.update(make_bunch(cx=0.5, cy=0.5), timestamp_s=t_locked + 0.6)
    assert h_mid.hold_progress == pytest.approx(0.5)
    assert h_mid.anchor_x is None

    # At 1.0s -> ARMED with anchor at fingertip centroid (0.5, 0.5).
    armed = eng.update(make_bunch(cx=0.5, cy=0.5), timestamp_s=t_locked + 1.1)
    assert "ARMED" in armed.status_text
    assert armed.anchor_x == pytest.approx(0.5)
    assert armed.anchor_y == pytest.approx(0.5)
    assert armed.action_type == ActionType.NONE

    # Dragging while bunched updates preview direction without firing yet.
    drag = eng.update(make_bunch(cx=0.5 + dx, cy=0.5 + dy), timestamp_s=t_locked + 1.2)
    assert drag.action_type == ActionType.NONE
    assert f"ARMED -> {expected_key.upper()}" in drag.status_text

    # Unbunch frame 1: debounced, does NOT fire yet.
    unb1 = eng.update(
        make_bunch(cx=0.5 + dx, cy=0.5 + dy, spread_ratio=0.40),
        timestamp_s=t_locked + 1.3,
    )
    assert unb1.action_type == ActionType.NONE

    # Unbunch frame 2: fires KEY_PRESS exactly once and returns to WAIT.
    unb2 = eng.update(
        make_bunch(cx=0.5 + dx, cy=0.5 + dy, spread_ratio=0.40),
        timestamp_s=t_locked + 1.4,
    )
    assert unb2.action_type == ActionType.KEY_PRESS
    assert unb2.key_name == expected_key
    assert unb2.anchor_x is None

    # Next unbunched frames stay WAIT and never re-fire.
    after = eng.update(make_fingers(4), timestamp_s=t_locked + 1.5)
    assert after.action_type == ActionType.NONE
    assert "WAIT" in after.status_text


@pytest.mark.parametrize("pair", ["index", "middle"])
def test_arrows_thumb_pinch_hold_drag_release(pair: str) -> None:
    # Real pose from the user's webcam: thumb tip on the middle tip (ratio 0.06),
    # fingers curled, 5-tip bunch radius right at 0.25. A thumb-to-index or
    # thumb-to-middle pinch must arm the ARROWS clutch like a full bunch does.
    cfg = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=True)
    eng = ModesGestureEngine(cfg)
    t = _lock_mode(eng, 2, t0=0.0)

    def hand(ratio: float, cx: float = 0.5) -> list:
        if pair == "index":
            return make_pinch_hand(index_ratio=ratio, middle_ratio=0.8, cx=cx)
        return make_pinch_hand(index_ratio=0.8, middle_ratio=ratio, cx=cx)

    h0 = eng.update(hand(0.06), timestamp_s=t + 0.1)
    assert "HOLD" in h0.status_text
    armed = eng.update(hand(0.06), timestamp_s=t + 1.2)
    assert "ARMED" in armed.status_text

    # Loosening slightly (between close 0.35 and open 0.45) keeps the clutch.
    drag = eng.update(hand(0.40, cx=0.62), timestamp_s=t + 1.3)
    assert drag.action_type == ActionType.NONE
    assert "ARMED -> RIGHT" in drag.status_text

    eng.update(hand(0.8, cx=0.62), timestamp_s=t + 1.4)
    fired = eng.update(hand(0.8, cx=0.62), timestamp_s=t + 1.5)
    assert fired.action_type == ActionType.KEY_PRESS
    assert fired.key_name == "right"

    # A real fist still exits the mode.
    eng.update(make_fist(), timestamp_s=t + 2.0)
    exited = eng.update(make_fist(), timestamp_s=t + 2.4)
    assert exited.active_mode is None


def test_arrows_short_drag_cancels_mirror_and_other_poses_ignored() -> None:
    # 1. Short drag <= arrow_threshold (0.08) cancels on 2-frame release.
    cfg = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=True)
    eng = ModesGestureEngine(cfg)
    t_locked = _lock_mode(eng, 2, t0=0.0)
    t_armed = _arm_bunch_clutch(eng, cx=0.5, cy=0.5, t0=t_locked + 0.1)

    short_drag = eng.update(make_bunch(cx=0.56, cy=0.5), timestamp_s=t_armed + 0.1)
    assert short_drag.action_type == ActionType.NONE
    assert "CANCEL" in short_drag.status_text
    u1 = eng.update(make_bunch(cx=0.56, cy=0.5, spread_ratio=0.40), timestamp_s=t_armed + 0.2)
    u2 = eng.update(make_bunch(cx=0.56, cy=0.5, spread_ratio=0.40), timestamp_s=t_armed + 0.3)
    assert u1.action_type == ActionType.NONE
    assert u2.action_type == ActionType.NONE

    # 2. flip_horizontal = False mirrors horizontal direction.
    cfg_no_flip = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=False)
    eng_nf = ModesGestureEngine(cfg_no_flip)
    t_nf = _lock_mode(eng_nf, 2, t0=0.0)
    t_nf_arm = _arm_bunch_clutch(eng_nf, cx=0.5, cy=0.5, t0=t_nf + 0.1)
    eng_nf.update(make_bunch(cx=0.38, cy=0.5), timestamp_s=t_nf_arm + 0.1)
    eng_nf.update(make_bunch(cx=0.38, cy=0.5, spread_ratio=0.40), timestamp_s=t_nf_arm + 0.2)
    fired_right = eng_nf.update(
        make_bunch(cx=0.38, cy=0.5, spread_ratio=0.40), timestamp_s=t_nf_arm + 0.3
    )
    assert fired_right.action_type == ActionType.KEY_PRESS
    assert fired_right.key_name == "right"

    # 3. EMA smoothing_alpha=0.35 dampens a single jump: 0.35 * 0.12 = 0.042 <= 0.08 -> CANCEL.
    cfg_ema = replace(default_config(), smoothing_alpha=0.35, flip_horizontal=True)
    eng_ema = ModesGestureEngine(cfg_ema)
    t_ema = _lock_mode(eng_ema, 2, t0=0.0)
    t_ema_arm = _arm_bunch_clutch(eng_ema, cx=0.5, cy=0.5, t0=t_ema + 0.1)
    damped = eng_ema.update(make_bunch(cx=0.62, cy=0.5), timestamp_s=t_ema_arm + 0.1)
    assert "CANCEL" in damped.status_text
    eng_ema.update(make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t_ema_arm + 0.2)
    rel_damped = eng_ema.update(
        make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t_ema_arm + 0.3
    )
    assert rel_damped.action_type == ActionType.NONE

    # 4. Other non-bunch poses do nothing in ARROWS.
    ts = t_armed + 0.4
    for pose in (
        make_fingers(1),
        make_fingers(2, cx=0.7),
        make_fingers(3),
        make_fingers(4),
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70),
    ):
        act = eng.update(pose, timestamp_s=ts)
        assert act.action_type == ActionType.NONE
        ts += 0.1


def test_navigate_bunch_drag_left_right_release_and_vertical_cancel() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=True)
    eng = ModesGestureEngine(cfg)
    t_locked = _lock_mode(eng, 3, t0=0.0)

    # 1. Drag left -> SWIPE_BACK on 2nd unbunch frame.
    t1 = _arm_bunch_clutch(eng, cx=0.5, cy=0.5, t0=t_locked + 0.1)
    drag_l = eng.update(make_bunch(cx=0.38, cy=0.5), timestamp_s=t1 + 0.1)
    assert "BACK" in drag_l.status_text
    assert eng.update(make_bunch(cx=0.38, cy=0.5, spread_ratio=0.40), timestamp_s=t1 + 0.2).action_type == ActionType.NONE
    back = eng.update(make_bunch(cx=0.38, cy=0.5, spread_ratio=0.40), timestamp_s=t1 + 0.3)
    assert back.action_type == ActionType.SWIPE_BACK
    assert back.active_mode == LockedMode.NAVIGATE

    # 2. Drag right -> SWIPE_FORWARD on 2nd unbunch frame.
    t2 = _arm_bunch_clutch(eng, cx=0.5, cy=0.5, t0=t1 + 0.4)
    drag_r = eng.update(make_bunch(cx=0.62, cy=0.5), timestamp_s=t2 + 0.1)
    assert "FWD" in drag_r.status_text
    assert eng.update(make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t2 + 0.2).action_type == ActionType.NONE
    fwd = eng.update(make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t2 + 0.3)
    assert fwd.action_type == ActionType.SWIPE_FORWARD
    assert fwd.active_mode == LockedMode.NAVIGATE

    # 3. Vertical drag (up or down) or short drag cancels.
    for dx, dy in ((0.0, -0.15), (0.0, 0.15), (0.06, 0.0)):
        t_v = _arm_bunch_clutch(eng, cx=0.5, cy=0.5, t0=t2 + 0.5)
        d = eng.update(make_bunch(cx=0.5 + dx, cy=0.5 + dy), timestamp_s=t_v + 0.1)
        assert "CANCEL" in d.status_text
        eng.update(make_bunch(cx=0.5 + dx, cy=0.5 + dy, spread_ratio=0.40), timestamp_s=t_v + 0.2)
        rel = eng.update(make_bunch(cx=0.5 + dx, cy=0.5 + dy, spread_ratio=0.40), timestamp_s=t_v + 0.3)
        assert rel.action_type == ActionType.NONE
        t2 = t_v

    # 4. flip_horizontal = False mirrors left/right.
    cfg_nf = replace(default_config(), smoothing_alpha=1.0, flip_horizontal=False)
    eng_nf = ModesGestureEngine(cfg_nf)
    t_nf = _lock_mode(eng_nf, 3, t0=0.0)
    t_nf_arm = _arm_bunch_clutch(eng_nf, cx=0.5, cy=0.5, t0=t_nf + 0.1)
    eng_nf.update(make_bunch(cx=0.62, cy=0.5), timestamp_s=t_nf_arm + 0.1)
    eng_nf.update(make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t_nf_arm + 0.2)
    nf_back = eng_nf.update(make_bunch(cx=0.62, cy=0.5, spread_ratio=0.40), timestamp_s=t_nf_arm + 0.3)
    assert nf_back.action_type == ActionType.SWIPE_BACK

    # 5. Classic fast horizontal swipe of open hand no longer navigates.
    eng.update(make_fingers(3, cx=0.7, cy=0.5), timestamp_s=t2 + 1.0)
    no_swipe = eng.update(make_fingers(3, cx=0.3, cy=0.5), timestamp_s=t2 + 1.15)
    assert no_swipe.action_type == ActionType.NONE


def test_navigate_esc_once_per_pinch_and_bunch_does_not_trigger_esc() -> None:
    eng = ModesGestureEngine(default_config())
    t_locked = _lock_mode(eng, 3, t0=0.0)

    # Thumb+index pinch (< 0.35) must be held steady for esc_hold_s (0.3s) before firing Esc.
    p0 = eng.update(
        make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 0.1,
    )
    assert p0.action_type == ActionType.NONE
    assert p0.hold_progress == pytest.approx(0.0)

    p_mid = eng.update(
        make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 0.3,
    )
    assert p_mid.action_type == ActionType.NONE
    assert p_mid.hold_progress == pytest.approx(0.2 / 0.3)

    esc1 = eng.update(
        make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 0.4,
    )
    assert esc1.action_type == ActionType.KEY_PRESS
    assert esc1.key_name == "esc"
    assert esc1.active_mode == LockedMode.NAVIGATE

    # Holding pinch or jittering < pinch_open_ratio (0.45) does NOT re-emit.
    for ratio, dt in ((0.25, 0.5), (0.36, 0.7), (0.30, 0.9), (0.44, 1.1), (0.20, 1.5)):
        act = eng.update(
            make_pinch_hand(index_ratio=ratio, middle_ratio=0.80, other_fingers_extended=True),
            timestamp_s=t_locked + dt,
        )
        assert act.action_type == ActionType.NONE

    # Release to >= 0.45 unlatches.
    rel = eng.update(
        make_pinch_hand(index_ratio=0.50, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 1.6,
    )
    assert rel.action_type == ActionType.NONE

    # Second steady pinch >= 0.3s emits Esc again.
    eng.update(
        make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 1.7,
    )
    esc2 = eng.update(
        make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True),
        timestamp_s=t_locked + 2.0,
    )
    assert esc2.action_type == ActionType.KEY_PRESS
    assert esc2.key_name == "esc"

    # Unlatch, then make_bunch() must NEVER trigger Esc even when held > esc_hold_s.
    eng.update(make_fingers(4), timestamp_s=t_locked + 2.1)
    assert is_bunched_pose(make_bunch(), eng.config.bunch_ratio)
    for dt in (2.2, 2.4, 2.6, 3.2):
        b = eng.update(make_bunch(), timestamp_s=t_locked + dt)
        assert b.key_name != "esc"
        assert b.action_type == ActionType.NONE


def test_navigate_esc_pinch_turning_into_bunch_within_hold_never_fires_esc() -> None:
    eng = ModesGestureEngine(default_config())
    t_locked = _lock_mode(eng, 3, t0=0.0)

    # User starts forming a 5-finger bunch and briefly passes through thumb+index pinch.
    pinch = make_pinch_hand(index_ratio=0.25, middle_ratio=0.80, other_fingers_extended=True)
    a0 = eng.update(pinch, timestamp_s=t_locked + 0.1)
    assert a0.action_type == ActionType.NONE

    a1 = eng.update(pinch, timestamp_s=t_locked + 0.3)  # 0.2s < 0.3s
    assert a1.action_type == ActionType.NONE

    # Within 0.3s, the hand completes the 5-finger bunch.
    bunch = make_bunch()
    for dt in (0.35, 0.45, 0.65, 1.0, 1.35):
        b = eng.update(bunch, timestamp_s=t_locked + dt)
        assert b.action_type == ActionType.NONE
        assert b.key_name != "esc"

    # Opening back out without dragging must also never fire Esc.
    u1 = eng.update(make_bunch(spread_ratio=0.40), timestamp_s=t_locked + 1.45)
    u2 = eng.update(make_bunch(spread_ratio=0.40), timestamp_s=t_locked + 1.55)
    assert u1.action_type == ActionType.NONE and u1.key_name != "esc"
    assert u2.action_type == ActionType.NONE and u2.key_name != "esc"


def test_scroll_mode_delegates_to_pinch_engine() -> None:
    cfg = replace(default_config(), smoothing_alpha=1.0)
    eng = ModesGestureEngine(cfg)
    t_locked = _lock_mode(eng, 1, t0=0.0)

    p_down = eng.update(
        make_pinch_hand(index_ratio=0.20, middle_ratio=0.70), timestamp_s=t_locked + 0.1
    )
    assert p_down.active_mode == LockedMode.SCROLL
    assert p_down.phase == GesturePhase.PINCHED
    assert p_down.locked_direction == -1

    s_down = eng.update(
        make_pinch_hand(index_ratio=0.65, middle_ratio=0.70), timestamp_s=t_locked + 0.2
    )
    assert s_down.active_mode == LockedMode.SCROLL
    assert s_down.phase == GesturePhase.SCROLLING
    assert s_down.action_type == ActionType.SCROLL
    assert s_down.scroll_delta < 0.0

    s_stop = eng.update(
        make_pinch_hand(index_ratio=0.30, middle_ratio=0.70), timestamp_s=t_locked + 0.3
    )
    assert s_stop.phase == GesturePhase.SCROLLING
    assert s_stop.scroll_speed == 0.0
    assert s_stop.scroll_delta == 0.0

    p_up = eng.update(
        make_pinch_hand(index_ratio=0.55, middle_ratio=0.20), timestamp_s=t_locked + 0.4
    )
    assert p_up.active_mode == LockedMode.SCROLL
    assert p_up.phase == GesturePhase.PINCHED
    assert p_up.locked_direction == 1

    s_up = eng.update(
        make_pinch_hand(index_ratio=0.70, middle_ratio=0.65), timestamp_s=t_locked + 0.5
    )
    assert s_up.active_mode == LockedMode.SCROLL
    assert s_up.phase == GesturePhase.SCROLLING
    assert s_up.action_type == ActionType.SCROLL
    assert s_up.scroll_delta > 0.0
    assert s_up.mode == AppMode.ENABLED


def test_sleep_fps_selected_when_asleep_and_normal_fps_when_awake() -> None:
    cfg = default_config()
    sleeping_action = GestureAction(
        action_type=ActionType.NONE,
        phase=GesturePhase.SLEEPING,
        mode=AppMode.DISABLED,
    )
    awake_action = GestureAction(
        action_type=ActionType.NONE,
        phase=GesturePhase.IDLE,
        mode=AppMode.ENABLED,
    )
    assert target_fps_for_action(cfg, sleeping_action) == cfg.sleep_fps == 10
    assert target_fps_for_action(cfg, awake_action) == cfg.fps == 30

    # Capped by cfg.fps when cfg.fps < cfg.sleep_fps
    low_fps_cfg = replace(cfg, fps=8, sleep_fps=10)
    assert target_fps_for_action(low_fps_cfg, sleeping_action) == 8
    assert target_fps_for_action(low_fps_cfg, awake_action) == 8

    limiter = FrameRateLimiter(30)
    assert limiter.interval == pytest.approx(1.0 / 30)
    limiter.set_fps(10)
    assert limiter.interval == pytest.approx(1.0 / 10)
    with pytest.raises(ValueError):
        limiter.set_fps(0)


def test_bunch_geometry_helpers() -> None:
    b = make_bunch(cx=0.62, cy=0.45, spread_ratio=0.12)
    cx, cy = fingertip_centroid(b)
    assert cx == pytest.approx(0.62)
    assert cy == pytest.approx(0.45)
    assert is_bunched_pose(b, 0.25)
    assert not is_bunched_pose(make_bunch(cx=0.62, cy=0.45, spread_ratio=0.40), 0.25)


def test_win_input_press_key_sends_atomic_down_and_up() -> None:
    sent_batches: list[list[tuple[int, int, int]]] = []
    ctrl = object.__new__(WindowsSendInputController)
    ctrl._scroll_accumulator = 0.0
    ctrl._send = lambda inputs: sent_batches.append(  # type: ignore[method-assign]
        [
            (int(inp.type), int(inp.union.ki.wVk), int(inp.union.ki.dwFlags))
            for inp in inputs
        ]
    )

    expected_vks = {
        "left": VK_LEFT,
        "right": VK_RIGHT,
        "up": VK_UP,
        "down": VK_DOWN,
        "esc": VK_ESCAPE,
    }

    for key_name, expected_vk in expected_vks.items():
        sent_batches.clear()
        ctrl.press_key(key_name)  # type: ignore[arg-type]
        assert len(sent_batches) == 1
        assert sent_batches[0] == [
            (INPUT_KEYBOARD, expected_vk, 0),
            (INPUT_KEYBOARD, expected_vk, KEYEVENTF_KEYUP),
        ]

    with pytest.raises(ValueError):
        ctrl.press_key("space")  # type: ignore[arg-type]
