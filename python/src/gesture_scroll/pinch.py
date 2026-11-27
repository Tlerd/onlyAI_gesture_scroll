from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Literal

from gesture_scroll.config import AppConfig
from gesture_scroll.gesture import _validate_landmarks, apply_ema, is_finger_extended
from gesture_scroll.types import (
    ActionType,
    AppMode,
    GestureAction,
    GesturePhase,
    Landmark,
)


def _dist_2d(a: Landmark, b: Landmark) -> float:
    return math.hypot(a.x - b.x, a.y - b.y)


def hand_axis_vector(landmarks: Sequence[Landmark]) -> tuple[float, float]:
    """Return the 2D vector from wrist (0) to middle finger MCP (9)."""
    _validate_landmarks(landmarks)
    wrist = landmarks[0]
    mcp9 = landmarks[9]
    return mcp9.x - wrist.x, mcp9.y - wrist.y


def hand_size(landmarks: Sequence[Landmark]) -> float:
    """Return the 2D Euclidean length of the 0 -> 9 hand axis."""
    dx, dy = hand_axis_vector(landmarks)
    return math.hypot(dx, dy)


def pair_ratio(landmarks: Sequence[Landmark], tip_a: int, tip_b: int) -> float:
    """Return the 2D distance between two landmarks normalized by hand_size."""
    size = hand_size(landmarks)
    if size <= 0.0:
        return 0.0
    return _dist_2d(landmarks[tip_a], landmarks[tip_b]) / size


def detect_pinch_pair(
    index_ratio: float,
    middle_ratio: float,
    cfg: AppConfig,
) -> Literal["index", "middle", "ambiguous"] | None:
    """Classify thumb-index and thumb-middle pinch ratios using ambiguity margin."""
    close_threshold = cfg.pinch_close_ratio
    clear_other = close_threshold + cfg.pinch_ambiguity_margin

    index_closed = index_ratio < close_threshold
    middle_closed = middle_ratio < close_threshold

    if not index_closed and not middle_closed:
        return None
    if index_closed and middle_ratio >= clear_other:
        return "index"
    if middle_closed and index_ratio >= clear_other:
        return "middle"
    return "ambiguous"


def is_thumbs_up(landmarks: Sequence[Landmark]) -> bool:
    """Detect a thumbs-up pose with four folded fingers and thumb extended upward."""
    _validate_landmarks(landmarks)
    size = hand_size(landmarks)
    if size <= 0.0:
        return False

    all_folded = (
        not is_finger_extended(landmarks, 8, 6)
        and not is_finger_extended(landmarks, 12, 10)
        and not is_finger_extended(landmarks, 16, 14)
        and not is_finger_extended(landmarks, 20, 18)
    )
    if not all_folded:
        return False

    wrist = landmarks[0]
    thumb_mcp = landmarks[2]
    thumb_ip = landmarks[3]
    thumb_tip = landmarks[4]
    if _dist_2d(thumb_tip, wrist) <= _dist_2d(thumb_ip, wrist):
        return False
    if _dist_2d(thumb_tip, thumb_mcp) <= _dist_2d(thumb_ip, thumb_mcp):
        return False
    if thumb_tip.y >= thumb_ip.y:
        return False
    if thumb_mcp.y - thumb_tip.y < 0.25 * size:
        return False

    min_knuckle_y = min(landmarks[idx].y for idx in (5, 9, 13, 17))
    if min_knuckle_y - thumb_tip.y < 0.05 * size:
        return False

    return True


def is_fist_pose(landmarks: Sequence[Landmark], pinch_close_ratio: float) -> bool:
    """Detect a true fist without misclassifying an index/middle pinch or thumbs-up."""
    _validate_landmarks(landmarks)
    if is_thumbs_up(landmarks):
        return False
    all_folded = (
        not is_finger_extended(landmarks, 8, 6)
        and not is_finger_extended(landmarks, 12, 10)
        and not is_finger_extended(landmarks, 16, 14)
        and not is_finger_extended(landmarks, 20, 18)
    )
    if not all_folded:
        return False

    wrist = landmarks[0]
    if (
        pair_ratio(landmarks, 4, 8) < pinch_close_ratio
        and _dist_2d(landmarks[8], wrist) > _dist_2d(landmarks[5], wrist)
    ):
        return False

    if (
        pair_ratio(landmarks, 4, 12) < pinch_close_ratio
        and _dist_2d(landmarks[12], wrist) > _dist_2d(landmarks[9], wrist)
    ):
        return False

    return True


def compute_pinch_scroll_speed(spread_ratio: float, cfg: AppConfig) -> float:
    """Map locked pair spread ratio above pinch_close_ratio to scroll speed (notches/s)."""
    raw = max(0.0, spread_ratio - cfg.pinch_close_ratio) * cfg.pinch_sensitivity
    return min(cfg.pinch_max_speed, raw)


class PinchGestureEngine:
    """Stateful dual-pair pinch gesture state machine for continuous scrolling."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config
        self._mode = AppMode.ENABLED
        self._phase = GesturePhase.IDLE
        self._locked_direction: int | None = None
        self._smoothed_speed: float = 0.0
        self._step_entered_at: float | None = None
        self._last_hand_seen_ts: float | None = None
        self._prev_timestamp: float | None = None

    def reset(self) -> None:
        """Reset transient pinch state back to IDLE."""
        self._phase = GesturePhase.IDLE
        self._locked_direction = None
        self._smoothed_speed = 0.0
        self._step_entered_at = None
        self._last_hand_seen_ts = None

    def _idle_action(self, status_text: str = "IDLE") -> GestureAction:
        return GestureAction(
            action_type=ActionType.NONE,
            scroll_delta=0.0,
            phase=GesturePhase.IDLE,
            mode=self._mode,
            locked_direction=None,
            scroll_speed=0.0,
            status_text=status_text,
        )

    def _direction_label(self, direction: int | None) -> str:
        return "UP" if direction is None or direction > 0 else "DOWN"

    def _pinched_action(self) -> GestureAction:
        dir_label = self._direction_label(self._locked_direction)
        return GestureAction(
            action_type=ActionType.NONE,
            scroll_delta=0.0,
            phase=GesturePhase.PINCHED,
            mode=self._mode,
            locked_direction=self._locked_direction,
            scroll_speed=0.0,
            status_text=f"PINCHED ({dir_label})",
        )

    def _emit_scrolling(self, locked_ratio: float, dt: float) -> GestureAction:
        assert self._locked_direction is not None
        dir_label = self._direction_label(self._locked_direction)

        if locked_ratio <= self.config.pinch_close_ratio:
            self._smoothed_speed = 0.0
            return GestureAction(
                action_type=ActionType.NONE,
                scroll_delta=0.0,
                phase=GesturePhase.SCROLLING,
                mode=self._mode,
                locked_direction=self._locked_direction,
                scroll_speed=0.0,
                status_text=f"SCROLLING ({dir_label}) 0.0",
            )

        raw_speed = compute_pinch_scroll_speed(locked_ratio, self.config)
        self._smoothed_speed = apply_ema(
            self._smoothed_speed, raw_speed, self.config.smoothing_alpha
        )
        effective_direction = (
            -self._locked_direction
            if self.config.invert_scroll
            else self._locked_direction
        )
        delta = effective_direction * self._smoothed_speed * dt
        action_type = ActionType.SCROLL if delta != 0.0 else ActionType.NONE
        return GestureAction(
            action_type=action_type,
            scroll_delta=delta,
            phase=GesturePhase.SCROLLING,
            mode=self._mode,
            locked_direction=self._locked_direction,
            scroll_speed=self._smoothed_speed,
            status_text=f"SCROLLING ({dir_label}) {self._smoothed_speed:.1f}",
        )

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        """Process one frame of landmarks at timestamp_s and return the action."""
        try:
            dt = (
                max(0.0, timestamp_s - self._prev_timestamp)
                if self._prev_timestamp is not None
                else 0.0
            )

            if landmarks is None:
                if (
                    self._phase in (GesturePhase.PINCHED, GesturePhase.SCROLLING)
                    and self._last_hand_seen_ts is not None
                ):
                    absence = max(0.0, timestamp_s - self._last_hand_seen_ts)
                    if absence <= self.config.lost_hand_grace_s:
                        return GestureAction(
                            action_type=ActionType.NONE,
                            scroll_delta=0.0,
                            phase=self._phase,
                            mode=self._mode,
                            locked_direction=self._locked_direction,
                            scroll_speed=0.0,
                            status_text=f"{self._phase.name} (NO HAND)",
                        )
                self.reset()
                return self._idle_action()

            _validate_landmarks(landmarks)
            self._last_hand_seen_ts = timestamp_s

            size = hand_size(landmarks)
            if size < self.config.pinch_min_hand_size or is_fist_pose(
                landmarks, self.config.pinch_close_ratio
            ):
                self.reset()
                return self._idle_action()

            index_ratio = pair_ratio(landmarks, 4, 8)
            middle_ratio = pair_ratio(landmarks, 4, 12)

            if (
                self._phase == GesturePhase.PINCHED
                and self._step_entered_at is not None
                and timestamp_s - self._step_entered_at >= self.config.step_timeout_s
            ):
                self.reset()
                return self._idle_action()

            if self._phase == GesturePhase.IDLE:
                pair = detect_pinch_pair(index_ratio, middle_ratio, self.config)
                if pair == "index":
                    self._phase = GesturePhase.PINCHED
                    self._locked_direction = -1
                    self._step_entered_at = timestamp_s
                    self._smoothed_speed = 0.0
                    return self._pinched_action()
                if pair == "middle":
                    self._phase = GesturePhase.PINCHED
                    self._locked_direction = 1
                    self._step_entered_at = timestamp_s
                    self._smoothed_speed = 0.0
                    return self._pinched_action()
                if pair == "ambiguous":
                    return self._idle_action(status_text="AMBIGUOUS")
                return self._idle_action()

            assert self._locked_direction is not None
            if self._locked_direction == -1:
                locked_ratio = index_ratio
                other_ratio = middle_ratio
                switch_direction = 1
            else:
                locked_ratio = middle_ratio
                other_ratio = index_ratio
                switch_direction = -1

            clear_locked = (
                self.config.pinch_close_ratio + self.config.pinch_ambiguity_margin
            )
            if (
                other_ratio < self.config.pinch_close_ratio
                and locked_ratio >= clear_locked
            ):
                self._locked_direction = switch_direction
                self._phase = GesturePhase.PINCHED
                self._smoothed_speed = 0.0
                self._step_entered_at = timestamp_s
                return self._pinched_action()

            if self._phase == GesturePhase.PINCHED:
                if locked_ratio >= self.config.pinch_open_ratio:
                    self._phase = GesturePhase.SCROLLING
                    self._smoothed_speed = 0.0
                    return self._emit_scrolling(locked_ratio, dt)
                return self._pinched_action()

            return self._emit_scrolling(locked_ratio, dt)
        finally:
            self._prev_timestamp = timestamp_s
