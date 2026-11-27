from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass, replace

from gesture_scroll.config import AppConfig
from gesture_scroll.gesture import (
    _FINGER_INDICES,
    _validate_landmarks,
    apply_ema,
    hand_anchor_point,
    is_finger_extended,
)
from gesture_scroll.pinch import (
    PinchGestureEngine,
    detect_pinch_pair,
    hand_size,
    is_fist_pose,
    is_thumbs_up,
    pair_ratio,
)
from gesture_scroll.types import (
    ActionType,
    AppMode,
    GestureAction,
    GesturePhase,
    Landmark,
    LockedMode,
)

__all__ = [
    "ModesGestureEngine",
    "count_extended_fingers",
    "fingertip_centroid",
    "is_bunched_pose",
    "is_thumbs_up",
]

_TIME_EPS = 1e-9
_FINGERTIP_INDICES: tuple[int, ...] = (4, 8, 12, 16, 20)
_UNBUNCH_RELEASE_FRAMES = 2
_ACTIVE_ACTION_TYPES: tuple[ActionType, ...] = (
    ActionType.SCROLL,
    ActionType.KEY_PRESS,
    ActionType.SWIPE_BACK,
    ActionType.SWIPE_FORWARD,
)
_MODE_BY_FINGER_COUNT: dict[int, LockedMode] = {
    1: LockedMode.SCROLL,
    2: LockedMode.ARROWS,
    3: LockedMode.NAVIGATE,
}


def count_extended_fingers(landmarks: Sequence[Landmark]) -> int:
    """Count extended non-thumb fingers (index, middle, ring, pinky)."""
    _validate_landmarks(landmarks)
    return sum(
        1
        for tip_idx, pip_idx in _FINGER_INDICES
        if is_finger_extended(landmarks, tip_idx, pip_idx)
    )


def fingertip_centroid(landmarks: Sequence[Landmark]) -> tuple[float, float]:
    """Compute the 2D centroid (x, y) of all five fingertips (4, 8, 12, 16, 20)."""
    _validate_landmarks(landmarks)
    count = float(len(_FINGERTIP_INDICES))
    cx = sum(landmarks[idx].x for idx in _FINGERTIP_INDICES) / count
    cy = sum(landmarks[idx].y for idx in _FINGERTIP_INDICES) / count
    return cx, cy


def is_bunched_pose(landmarks: Sequence[Landmark], bunch_ratio: float) -> bool:
    """Return True when all five fingertips lie within bunch_ratio * hand_size of their centroid."""
    _validate_landmarks(landmarks)
    size = hand_size(landmarks)
    if size <= 0.0:
        return False
    cx, cy = fingertip_centroid(landmarks)
    max_radius = bunch_ratio * size
    return all(
        math.hypot(landmarks[idx].x - cx, landmarks[idx].y - cy) <= max_radius
        for idx in _FINGERTIP_INDICES
    )


def is_thumb_pinch_clutch(
    landmarks: Sequence[Landmark], config: AppConfig, *, loose: bool = False
) -> bool:
    """Return True when the thumb tip touches the index or middle tip and it is not a fist.

    This is the easy ARROWS clutch: curled fingers with the thumb on a fingertip.
    With loose=True the threshold is pinch_open_ratio (hysteresis while armed).
    """
    threshold = config.pinch_open_ratio if loose else config.pinch_close_ratio
    closest = min(pair_ratio(landmarks, 4, 8), pair_ratio(landmarks, 4, 12))
    if closest >= threshold:
        return False
    return not is_fist_pose(landmarks, config.pinch_close_ratio)


@dataclass(frozen=True, slots=True)
class _ClutchStep:
    event: str  # "no_hand", "wait", "holding", "armed", "released"
    hold_progress: float = 0.0
    direction: str | None = None
    dom_offset: float = 0.0


class _BunchClutch:
    """Shared 5-finger bunch hold -> drag -> 2-frame unbunch release state machine."""

    def __init__(self, config: AppConfig, *, allow_thumb_pinch: bool = False) -> None:
        self.config = config
        # ARROWS also accepts a thumb-to-index/middle pinch as the clutch pose.
        self._allow_thumb_pinch = allow_thumb_pinch
        self._state: str = "wait"
        self._hold_start: float | None = None
        self._hold_origin: tuple[float, float] | None = None
        self._anchor: tuple[float, float] | None = None
        self._smoothed_x: float | None = None
        self._smoothed_y: float | None = None
        self._unbunch_frames: int = 0
        self._last_hand_seen_ts: float | None = None

    @property
    def is_busy(self) -> bool:
        return self._state in ("holding", "armed")

    @property
    def is_wait(self) -> bool:
        return self._state == "wait"

    @property
    def anchor(self) -> tuple[float, float] | None:
        return self._anchor

    def reset(self) -> None:
        self._state = "wait"
        self._hold_start = None
        self._hold_origin = None
        self._anchor = None
        self._smoothed_x = None
        self._smoothed_y = None
        self._unbunch_frames = 0
        self._last_hand_seen_ts = None

    def mark_hand_seen(self, timestamp_s: float) -> None:
        self._last_hand_seen_ts = timestamp_s

    def _compute_direction(self) -> tuple[str, float]:
        assert self._anchor is not None
        assert self._smoothed_x is not None
        assert self._smoothed_y is not None
        raw_dx = self._smoothed_x - self._anchor[0]
        dy = self._smoothed_y - self._anchor[1]
        # app.py mirrors the frame when flip_horizontal is True, so raw_dx already
        # matches the user's physical left/right direction in that case.
        dx = raw_dx if self.config.flip_horizontal else -raw_dx
        if abs(dx) >= abs(dy):
            direction = "right" if dx > 0.0 else "left"
            return direction, abs(dx)
        direction = "down" if dy > 0.0 else "up"
        return direction, abs(dy)

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> _ClutchStep:
        if landmarks is None:
            if self._state == "holding":
                self.reset()
            elif self._state == "armed" and self._last_hand_seen_ts is not None:
                absence = max(0.0, timestamp_s - self._last_hand_seen_ts)
                if absence > self.config.lost_hand_grace_s:
                    self.reset()
            return _ClutchStep(event="no_hand")

        self._last_hand_seen_ts = timestamp_s
        bunched = is_bunched_pose(landmarks, self.config.bunch_ratio)
        if not bunched and self._allow_thumb_pinch:
            bunched = is_thumb_pinch_clutch(
                landmarks, self.config, loose=self._state == "armed"
            )

        if self._state == "wait":
            if not bunched:
                return _ClutchStep(event="wait")
            centroid = fingertip_centroid(landmarks)
            self._state = "holding"
            self._hold_start = timestamp_s
            self._hold_origin = centroid
            return _ClutchStep(event="holding", hold_progress=0.0)

        if self._state == "holding":
            if not bunched:
                self.reset()
                self._last_hand_seen_ts = timestamp_s
                return _ClutchStep(event="wait")

            centroid = fingertip_centroid(landmarks)
            assert self._hold_origin is not None and self._hold_start is not None
            ox, oy = self._hold_origin
            if (
                abs(centroid[0] - ox) > self.config.palm_stability_threshold
                or abs(centroid[1] - oy) > self.config.palm_stability_threshold
            ):
                self._hold_start = timestamp_s
                self._hold_origin = centroid

            elapsed = max(0.0, timestamp_s - self._hold_start)
            progress = min(1.0, elapsed / self.config.clutch_hold_s)
            if elapsed + _TIME_EPS < self.config.clutch_hold_s:
                return _ClutchStep(event="holding", hold_progress=progress)

            self._state = "armed"
            self._hold_start = None
            self._hold_origin = None
            self._anchor = centroid
            self._smoothed_x = centroid[0]
            self._smoothed_y = centroid[1]
            self._unbunch_frames = 0
            return _ClutchStep(event="armed")

        # self._state == "armed"
        if bunched:
            self._unbunch_frames = 0
            cx, cy = fingertip_centroid(landmarks)
            self._smoothed_x = apply_ema(
                self._smoothed_x, cx, self.config.smoothing_alpha
            )
            self._smoothed_y = apply_ema(
                self._smoothed_y, cy, self.config.smoothing_alpha
            )
            direction, dom_offset = self._compute_direction()
            return _ClutchStep(
                event="armed", direction=direction, dom_offset=dom_offset
            )

        self._unbunch_frames += 1
        direction, dom_offset = self._compute_direction()
        if self._unbunch_frames < _UNBUNCH_RELEASE_FRAMES:
            return _ClutchStep(
                event="armed", direction=direction, dom_offset=dom_offset
            )

        self.reset()
        self._last_hand_seen_ts = timestamp_s
        return _ClutchStep(
            event="released", direction=direction, dom_offset=dom_offset
        )


class _ArrowsSubEngine:
    """Sub-engine for 5-finger bunch hold-drag-release arrow key emission."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config
        self._clutch = _BunchClutch(config, allow_thumb_pinch=True)
        self._just_released: bool = False

    @property
    def is_busy(self) -> bool:
        return self._clutch.is_busy or self._just_released

    def reset(self) -> None:
        self._clutch.reset()
        self._just_released = False

    def _action(
        self,
        action_type: ActionType = ActionType.NONE,
        *,
        key_name: str | None = None,
        hold_progress: float = 0.0,
        status_text: str = "ARROWS",
    ) -> GestureAction:
        anchor = self._clutch.anchor
        return GestureAction(
            action_type=action_type,
            phase=GesturePhase.ACTIVE,
            mode=AppMode.ENABLED,
            active_mode=LockedMode.ARROWS,
            anchor_x=anchor[0] if anchor is not None else None,
            anchor_y=anchor[1] if anchor is not None else None,
            hold_progress=hold_progress,
            key_name=key_name,
            status_text=status_text,
        )

    def on_fist_hold(self, timestamp_s: float, exit_progress: float) -> GestureAction:
        self._clutch.reset()
        self._clutch.mark_hand_seen(timestamp_s)
        self._just_released = False
        return self._action(
            hold_progress=exit_progress,
            status_text=f"ARROWS | EXIT {int(exit_progress * 100)}%",
        )

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        self._just_released = False
        step = self._clutch.update(landmarks, timestamp_s)
        if step.event == "no_hand":
            return self._action(status_text="ARROWS | NO HAND")
        if step.event == "wait":
            return self._action(status_text="ARROWS | WAIT")
        if step.event == "holding":
            return self._action(
                hold_progress=step.hold_progress,
                status_text=f"ARROWS | HOLD {int(step.hold_progress * 100)}%",
            )
        if step.event == "armed":
            if step.direction is not None and step.dom_offset > self.config.arrow_threshold:
                return self._action(
                    status_text=f"ARROWS | ARMED -> {step.direction.upper()}"
                )
            return self._action(status_text="ARROWS | ARMED -> CANCEL")

        # step.event == "released"
        self._just_released = True
        if step.direction is not None and step.dom_offset > self.config.arrow_threshold:
            return self._action(
                ActionType.KEY_PRESS,
                key_name=step.direction,
                status_text=f"ARROWS | {step.direction.upper()}",
            )
        return self._action(status_text="ARROWS | CANCEL")


class _NavigateSubEngine:
    """Sub-engine for bunch-drag Back/Forward navigation and held thumb-index Esc."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config
        self._clutch = _BunchClutch(config)
        self._esc_latched: bool = False
        self._esc_hold_start: float | None = None
        self._just_released: bool = False

    @property
    def is_busy(self) -> bool:
        return (
            self._clutch.is_busy
            or self._esc_hold_start is not None
            or self._just_released
        )

    def reset(self) -> None:
        self._clutch.reset()
        self._esc_latched = False
        self._esc_hold_start = None
        self._just_released = False

    def _action(
        self,
        action_type: ActionType = ActionType.NONE,
        *,
        key_name: str | None = None,
        hold_progress: float = 0.0,
        status_text: str = "NAVIGATE",
    ) -> GestureAction:
        anchor = self._clutch.anchor
        return GestureAction(
            action_type=action_type,
            phase=GesturePhase.ACTIVE,
            mode=AppMode.ENABLED,
            active_mode=LockedMode.NAVIGATE,
            anchor_x=anchor[0] if anchor is not None else None,
            anchor_y=anchor[1] if anchor is not None else None,
            hold_progress=hold_progress,
            key_name=key_name,
            status_text=status_text,
        )

    def on_fist_hold(self, timestamp_s: float, exit_progress: float) -> GestureAction:
        self._clutch.reset()
        self._clutch.mark_hand_seen(timestamp_s)
        self._esc_hold_start = None
        self._just_released = False
        return self._action(
            hold_progress=exit_progress,
            status_text=f"NAVIGATE | EXIT {int(exit_progress * 100)}%",
        )

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        self._just_released = False
        if landmarks is None:
            self._esc_hold_start = None
            self._clutch.update(None, timestamp_s)
            if self._clutch.is_wait:
                self._esc_latched = False
            return self._action(status_text="NAVIGATE | NO HAND")

        step = self._clutch.update(landmarks, timestamp_s)
        index_ratio = pair_ratio(landmarks, 4, 8)
        middle_ratio = pair_ratio(landmarks, 4, 12)

        if self._esc_latched and index_ratio >= self.config.pinch_open_ratio:
            self._esc_latched = False

        if (
            step.event == "wait"
            and not self._esc_latched
            and not is_bunched_pose(landmarks, self.config.bunch_ratio)
            and detect_pinch_pair(index_ratio, middle_ratio, self.config) == "index"
        ):
            if self._esc_hold_start is None:
                self._esc_hold_start = timestamp_s
            elapsed = max(0.0, timestamp_s - self._esc_hold_start)
            progress = min(1.0, elapsed / self.config.esc_hold_s)
            if elapsed + _TIME_EPS >= self.config.esc_hold_s:
                self._esc_latched = True
                self._esc_hold_start = None
                return self._action(
                    ActionType.KEY_PRESS,
                    key_name="esc",
                    status_text="NAVIGATE | ESC",
                )
            return self._action(
                hold_progress=progress,
                status_text=f"NAVIGATE | ESC {int(progress * 100)}%",
            )

        self._esc_hold_start = None

        if step.event == "wait":
            return self._action(status_text="NAVIGATE | WAIT")
        if step.event == "holding":
            return self._action(
                hold_progress=step.hold_progress,
                status_text=f"NAVIGATE | HOLD {int(step.hold_progress * 100)}%",
            )
        if step.event == "armed":
            if step.dom_offset > self.config.arrow_threshold and step.direction in (
                "left",
                "right",
            ):
                label = "BACK" if step.direction == "left" else "FWD"
                return self._action(status_text=f"NAVIGATE | ARMED -> {label}")
            return self._action(status_text="NAVIGATE | ARMED -> CANCEL")

        # step.event == "released"
        self._just_released = True
        if step.dom_offset > self.config.arrow_threshold:
            if step.direction == "left":
                return self._action(
                    ActionType.SWIPE_BACK, status_text="NAVIGATE | BACK"
                )
            if step.direction == "right":
                return self._action(
                    ActionType.SWIPE_FORWARD, status_text="NAVIGATE | FWD"
                )
        return self._action(status_text="NAVIGATE | CANCEL")


class ModesGestureEngine:
    """Sleep/wake wrapper around finger-count mode selector for SCROLL, ARROWS, and NAVIGATE."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config
        self._awake: bool = False
        self._wake_hold_start: float | None = None
        self._wake_hold_origin: tuple[float, float] | None = None
        self._last_activity_ts: float | None = None
        self._sleep_fist_hold_start: float | None = None
        self._sleep_fist_latched: bool = False
        self._locked_mode: LockedMode | None = None
        self._select_finger_count: int | None = None
        self._select_hold_start: float | None = None
        self._fist_hold_start: float | None = None
        self._last_hand_seen_ts: float | None = None
        self._scroll_engine: PinchGestureEngine | None = None
        self._arrows_engine: _ArrowsSubEngine | None = None
        self._navigate_engine: _NavigateSubEngine | None = None

    def reset(self) -> None:
        """Reset all wake, selection, and sub-mode state back to SLEEP."""
        self._awake = False
        self._clear_wake_hold()
        self._last_activity_ts = None
        self._sleep_fist_hold_start = None
        self._sleep_fist_latched = False
        self._clear_mode_state()

    def _clear_wake_hold(self) -> None:
        self._wake_hold_start = None
        self._wake_hold_origin = None

    def _clear_selection(self) -> None:
        self._select_finger_count = None
        self._select_hold_start = None

    def _clear_mode_state(self) -> None:
        self._locked_mode = None
        self._clear_selection()
        self._fist_hold_start = None
        self._last_hand_seen_ts = None
        self._scroll_engine = None
        self._arrows_engine = None
        self._navigate_engine = None

    def _enter_sleep(
        self, status_text: str = "SLEEP | Thumbs up 1s"
    ) -> GestureAction:
        self.reset()
        return GestureAction(
            action_type=ActionType.NONE,
            phase=GesturePhase.SLEEPING,
            mode=AppMode.DISABLED,
            active_mode=None,
            hold_progress=0.0,
            status_text=status_text,
        )

    def _exit_to_idle(
        self,
        status_text: str = "AWAKE | SELECT",
        *,
        latch_sleep_fist: bool = False,
    ) -> GestureAction:
        self._clear_mode_state()
        self._sleep_fist_hold_start = None
        self._sleep_fist_latched = latch_sleep_fist
        return GestureAction(
            action_type=ActionType.NONE,
            phase=GesturePhase.IDLE,
            mode=AppMode.ENABLED,
            active_mode=None,
            hold_progress=0.0,
            status_text=status_text,
        )

    def _should_auto_sleep(self, timestamp_s: float) -> bool:
        if self.config.sleep_after_idle_s <= 0.0 or self._last_activity_ts is None:
            return False
        idle = max(0.0, timestamp_s - self._last_activity_ts)
        return idle + _TIME_EPS >= self.config.sleep_after_idle_s

    def _is_active_frame(self, action: GestureAction) -> bool:
        if action.action_type in _ACTIVE_ACTION_TYPES:
            return True
        if self._locked_mode == LockedMode.SCROLL:
            return action.phase in (GesturePhase.PINCHED, GesturePhase.SCROLLING)
        if self._locked_mode == LockedMode.ARROWS and self._arrows_engine is not None:
            return self._arrows_engine.is_busy
        if (
            self._locked_mode == LockedMode.NAVIGATE
            and self._navigate_engine is not None
        ):
            return self._navigate_engine.is_busy
        return False

    def _delegate(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        assert self._locked_mode is not None
        if self._locked_mode == LockedMode.SCROLL:
            assert self._scroll_engine is not None
            inner = self._scroll_engine.update(landmarks, timestamp_s)
            return replace(
                inner,
                active_mode=LockedMode.SCROLL,
                hold_progress=0.0,
                status_text=f"SCROLL | {inner.status_text}",
            )
        if self._locked_mode == LockedMode.ARROWS:
            assert self._arrows_engine is not None
            return self._arrows_engine.update(landmarks, timestamp_s)
        assert self._navigate_engine is not None
        return self._navigate_engine.update(landmarks, timestamp_s)

    def _handle_sleep(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        if (
            landmarks is None
            or hand_size(landmarks) < self.config.pinch_min_hand_size
            or not is_thumbs_up(landmarks)
        ):
            self._clear_wake_hold()
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.SLEEPING,
                mode=AppMode.DISABLED,
                active_mode=None,
                hold_progress=0.0,
                status_text="SLEEP | Thumbs up 1s",
            )

        origin = hand_anchor_point(landmarks)
        if self._wake_hold_start is None or self._wake_hold_origin is None:
            self._wake_hold_start = timestamp_s
            self._wake_hold_origin = origin
        else:
            ox, oy = self._wake_hold_origin
            if (
                abs(origin[0] - ox) > self.config.palm_stability_threshold
                or abs(origin[1] - oy) > self.config.palm_stability_threshold
            ):
                self._wake_hold_start = timestamp_s
                self._wake_hold_origin = origin

        elapsed = max(0.0, timestamp_s - self._wake_hold_start)
        progress = min(1.0, elapsed / self.config.wake_hold_s)
        if elapsed + _TIME_EPS < self.config.wake_hold_s:
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.SLEEPING,
                mode=AppMode.DISABLED,
                active_mode=None,
                hold_progress=progress,
                status_text=f"SLEEP | WAKE {int(progress * 100)}%",
            )

        self._awake = True
        self._clear_wake_hold()
        self._last_activity_ts = timestamp_s
        self._sleep_fist_hold_start = None
        self._sleep_fist_latched = False
        return GestureAction(
            action_type=ActionType.NONE,
            phase=GesturePhase.IDLE,
            mode=AppMode.ENABLED,
            active_mode=None,
            hold_progress=0.0,
            status_text="AWAKE | SELECT",
        )

    def _handle_unlocked(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        if landmarks is None or hand_size(landmarks) < self.config.pinch_min_hand_size:
            self._clear_selection()
            self._sleep_fist_hold_start = None
            self._sleep_fist_latched = False
            if self._should_auto_sleep(timestamp_s):
                return self._enter_sleep()
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.IDLE,
                mode=AppMode.ENABLED,
                status_text="AWAKE | NO HAND" if landmarks is None else "AWAKE | SELECT",
            )

        if is_fist_pose(landmarks, self.config.pinch_close_ratio):
            self._clear_selection()
            if self._sleep_fist_latched:
                if self._should_auto_sleep(timestamp_s):
                    return self._enter_sleep()
                return GestureAction(
                    action_type=ActionType.NONE,
                    phase=GesturePhase.IDLE,
                    mode=AppMode.ENABLED,
                    status_text="AWAKE | SELECT",
                )

            if self._sleep_fist_hold_start is None:
                self._sleep_fist_hold_start = timestamp_s
            elapsed = max(0.0, timestamp_s - self._sleep_fist_hold_start)
            progress = min(1.0, elapsed / self.config.sleep_fist_hold_s)
            if elapsed + _TIME_EPS >= self.config.sleep_fist_hold_s:
                return self._enter_sleep()
            if self._should_auto_sleep(timestamp_s):
                return self._enter_sleep()
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.IDLE,
                mode=AppMode.ENABLED,
                hold_progress=progress,
                status_text=f"AWAKE | SLEEP {int(progress * 100)}%",
            )

        self._sleep_fist_hold_start = None
        self._sleep_fist_latched = False

        count = count_extended_fingers(landmarks)
        target_mode = _MODE_BY_FINGER_COUNT.get(count)
        if target_mode is None:
            self._clear_selection()
            if self._should_auto_sleep(timestamp_s):
                return self._enter_sleep()
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.IDLE,
                mode=AppMode.ENABLED,
                status_text="AWAKE | SELECT",
            )

        self._last_activity_ts = timestamp_s
        if self._select_finger_count != count or self._select_hold_start is None:
            self._select_finger_count = count
            self._select_hold_start = timestamp_s

        elapsed = max(0.0, timestamp_s - self._select_hold_start)
        progress = min(1.0, elapsed / self.config.mode_select_hold_s)

        if elapsed + _TIME_EPS < self.config.mode_select_hold_s:
            noun = "finger" if count == 1 else "fingers"
            return GestureAction(
                action_type=ActionType.NONE,
                phase=GesturePhase.SELECTING,
                mode=AppMode.ENABLED,
                hold_progress=progress,
                status_text=f"SELECT: {count} {noun} {int(progress * 100)}%",
            )

        self._locked_mode = target_mode
        self._clear_selection()
        self._fist_hold_start = None
        self._last_hand_seen_ts = timestamp_s

        if target_mode == LockedMode.SCROLL:
            self._scroll_engine = PinchGestureEngine(self.config)
            self._arrows_engine = None
            self._navigate_engine = None
        elif target_mode == LockedMode.ARROWS:
            self._arrows_engine = _ArrowsSubEngine(self.config)
            self._scroll_engine = None
            self._navigate_engine = None
        else:
            self._navigate_engine = _NavigateSubEngine(self.config)
            self._scroll_engine = None
            self._arrows_engine = None

        return GestureAction(
            action_type=ActionType.NONE,
            phase=GesturePhase.ACTIVE,
            mode=AppMode.ENABLED,
            active_mode=target_mode,
            hold_progress=0.0,
            status_text=f"{target_mode.name} | LOCKED",
        )

    def _handle_locked(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        if landmarks is None or hand_size(landmarks) < self.config.pinch_min_hand_size:
            self._fist_hold_start = None
            if self.config.mode_timeout_s > 0.0 and self._last_hand_seen_ts is not None:
                absence = max(0.0, timestamp_s - self._last_hand_seen_ts)
                if absence > self.config.mode_timeout_s:
                    if self._should_auto_sleep(timestamp_s):
                        return self._enter_sleep()
                    return self._exit_to_idle(status_text="AWAKE | NO HAND")
            action = self._delegate(None, timestamp_s)
            if self._is_active_frame(action):
                self._last_activity_ts = timestamp_s
            elif self._should_auto_sleep(timestamp_s):
                return self._enter_sleep()
            return action

        self._last_hand_seen_ts = timestamp_s

        suppress_fist = (
            self._locked_mode in (LockedMode.ARROWS, LockedMode.NAVIGATE)
            and is_bunched_pose(landmarks, self.config.bunch_ratio)
        )
        if not suppress_fist and is_fist_pose(landmarks, self.config.pinch_close_ratio):
            self._last_activity_ts = timestamp_s
            if self._fist_hold_start is None:
                self._fist_hold_start = timestamp_s
            elapsed = max(0.0, timestamp_s - self._fist_hold_start)
            if elapsed + _TIME_EPS >= self.config.mode_exit_hold_s:
                return self._exit_to_idle(
                    status_text="AWAKE | SELECT", latch_sleep_fist=True
                )

            exit_progress = min(1.0, elapsed / self.config.mode_exit_hold_s)
            if self._locked_mode == LockedMode.SCROLL:
                assert self._scroll_engine is not None
                inner = self._scroll_engine.update(landmarks, timestamp_s)
                return replace(
                    inner,
                    active_mode=LockedMode.SCROLL,
                    hold_progress=exit_progress,
                    status_text=f"SCROLL | EXIT {int(exit_progress * 100)}%",
                )
            if self._locked_mode == LockedMode.ARROWS:
                assert self._arrows_engine is not None
                return self._arrows_engine.on_fist_hold(timestamp_s, exit_progress)
            assert self._navigate_engine is not None
            return self._navigate_engine.on_fist_hold(timestamp_s, exit_progress)

        self._fist_hold_start = None
        action = self._delegate(landmarks, timestamp_s)
        if self._is_active_frame(action):
            self._last_activity_ts = timestamp_s
        elif self._should_auto_sleep(timestamp_s):
            return self._enter_sleep()
        return action

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        """Process one frame of landmarks at timestamp_s and return the action."""
        if not self._awake:
            return self._handle_sleep(landmarks, timestamp_s)
        if self._locked_mode is None:
            return self._handle_unlocked(landmarks, timestamp_s)
        return self._handle_locked(landmarks, timestamp_s)
