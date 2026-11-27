from __future__ import annotations

from collections import deque
from collections.abc import Sequence

from gesture_scroll.config import AppConfig
from gesture_scroll.types import (
    ActionType,
    AppMode,
    GestureAction,
    GesturePhase,
    HandPose,
    Landmark,
)

EXPECTED_LANDMARK_COUNT = 21
_ANCHOR_INDICES = (0, 5, 9, 13, 17)
_FINGER_INDICES = (
    (8, 6),   # Index
    (12, 10), # Middle
    (16, 14), # Ring
    (20, 18), # Pinky
)


def _validate_landmarks(landmarks: Sequence[Landmark]) -> None:
    if len(landmarks) != EXPECTED_LANDMARK_COUNT:
        raise ValueError(
            f"Expected {EXPECTED_LANDMARK_COUNT} hand landmarks, got {len(landmarks)}"
        )


def is_finger_extended(
    landmarks: Sequence[Landmark],
    tip_idx: int,
    pip_idx: int,
    wrist_idx: int = 0,
) -> bool:
    """Return True when the tip is farther from the wrist than the PIP joint."""
    wrist = landmarks[wrist_idx]
    tip = landmarks[tip_idx]
    pip = landmarks[pip_idx]

    dist_tip_sq = (tip.x - wrist.x) ** 2 + (tip.y - wrist.y) ** 2
    dist_pip_sq = (pip.x - wrist.x) ** 2 + (pip.y - wrist.y) ** 2
    return dist_tip_sq > dist_pip_sq


def classify_pose(landmarks: Sequence[Landmark]) -> HandPose:
    """Classify 21 normalized hand landmarks into a discrete HandPose."""
    _validate_landmarks(landmarks)
    index_ext, middle_ext, ring_ext, pinky_ext = (
        is_finger_extended(landmarks, tip_idx, pip_idx)
        for tip_idx, pip_idx in _FINGER_INDICES
    )

    if index_ext and middle_ext and not ring_ext and not pinky_ext:
        return HandPose.V_SIGN
    if not index_ext and not middle_ext and not ring_ext and not pinky_ext:
        return HandPose.FIST
    if index_ext and middle_ext and ring_ext and pinky_ext:
        return HandPose.OPEN_PALM
    return HandPose.OTHER


def hand_anchor_point(landmarks: Sequence[Landmark]) -> tuple[float, float]:
    """Compute a stable palm center (x, y) from wrist and finger MCP joints."""
    _validate_landmarks(landmarks)
    xs = sum(landmarks[idx].x for idx in _ANCHOR_INDICES) / len(_ANCHOR_INDICES)
    ys = sum(landmarks[idx].y for idx in _ANCHOR_INDICES) / len(_ANCHOR_INDICES)
    return xs, ys


def apply_ema(prev: float | None, raw: float, alpha: float) -> float:
    """Apply exponential moving average smoothing to a scalar signal."""
    if prev is None:
        return raw
    return alpha * raw + (1.0 - alpha) * prev


def compute_scroll_delta(
    current_y: float,
    anchor_y: float,
    deadzone: float,
    sensitivity: float,
    dt: float,
    invert: bool = False,
) -> float:
    """Compute continuous scroll delta outside the vertical deadzone.

    Moving the hand upward (current_y < anchor_y) produces a positive scroll
    delta (scroll up) unless invert is True.
    """
    offset = current_y - anchor_y
    abs_offset = abs(offset)
    if abs_offset <= deadzone or dt <= 0.0:
        return 0.0

    sign = 1.0 if offset > 0.0 else -1.0
    effective = sign * (abs_offset - deadzone)
    delta = -effective * sensitivity * dt
    return -delta if invert else delta


class GestureEngine:
    """Stateful gesture recognition and navigation/scroll state machine."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config
        self._mode = AppMode.ENABLED
        self._phase = GesturePhase.IDLE
        self._anchor_y: float | None = None
        self._smoothed_y: float | None = None
        self._prev_timestamp: float | None = None
        self._v_sign_miss_count = 0
        self._palm_hold_start: float | None = None
        self._palm_hold_origin: tuple[float, float] | None = None
        self._palm_latched = False
        self._swipe_cooldown_until = float("-inf")
        self._motion_history: deque[tuple[float, float, float]] = deque()

    def reset(self) -> None:
        """Reset transient tracking state while keeping the current AppMode."""
        self._anchor_y = None
        self._smoothed_y = None
        self._v_sign_miss_count = 0
        self._palm_hold_start = None
        self._palm_hold_origin = None
        self._palm_latched = False
        self._motion_history.clear()
        self._phase = (
            GesturePhase.DISABLED
            if self._mode == AppMode.DISABLED
            else GesturePhase.IDLE
        )

    def _clear_scroll_state(self) -> None:
        self._anchor_y = None
        self._smoothed_y = None
        self._v_sign_miss_count = 0

    def _clear_palm_hold(self) -> None:
        self._palm_hold_start = None
        self._palm_hold_origin = None

    def _default_phase(self) -> GesturePhase:
        return (
            GesturePhase.DISABLED
            if self._mode == AppMode.DISABLED
            else GesturePhase.IDLE
        )

    def _record_and_detect_swipe(
        self, timestamp_s: float, raw_x: float, raw_y: float
    ) -> ActionType | None:
        self._motion_history.append((timestamp_s, raw_x, raw_y))
        cutoff = timestamp_s - self.config.swipe_window_seconds
        while self._motion_history and self._motion_history[0][0] < cutoff:
            self._motion_history.popleft()

        if self._mode != AppMode.ENABLED or timestamp_s < self._swipe_cooldown_until:
            return None
        if len(self._motion_history) < 2:
            return None

        best_dx = 0.0
        for _, old_x, old_y in list(self._motion_history)[:-1]:
            dx = raw_x - old_x
            dy = raw_y - old_y
            if abs(dx) >= self.config.swipe_threshold and abs(dx) > 2.0 * abs(dy):
                if abs(dx) > abs(best_dx):
                    best_dx = dx

        if best_dx == 0.0:
            return None

        self._swipe_cooldown_until = timestamp_s + self.config.swipe_cooldown_seconds
        self._motion_history.clear()
        self._clear_palm_hold()
        return ActionType.SWIPE_BACK if best_dx < 0.0 else ActionType.SWIPE_FORWARD

    def _handle_open_palm(
        self, timestamp_s: float, raw_x: float, raw_y: float
    ) -> GestureAction:
        self._clear_scroll_state()

        swipe_action = self._record_and_detect_swipe(timestamp_s, raw_x, raw_y)
        if swipe_action is not None:
            self._phase = GesturePhase.IDLE
            label = "SWIPE BACK" if swipe_action == ActionType.SWIPE_BACK else "SWIPE FWD"
            return GestureAction(
                action_type=swipe_action,
                phase=self._phase,
                mode=self._mode,
                status_text=label,
            )

        if self._palm_latched:
            self._phase = self._default_phase()
            return GestureAction(
                action_type=ActionType.NONE,
                phase=self._phase,
                mode=self._mode,
                status_text="DISABLED (release palm)"
                if self._mode == AppMode.DISABLED
                else "ENABLED (release palm)",
            )

        if self._palm_hold_start is None or self._palm_hold_origin is None:
            self._palm_hold_start = timestamp_s
            self._palm_hold_origin = (raw_x, raw_y)
        else:
            ox, oy = self._palm_hold_origin
            if (
                abs(raw_x - ox) > self.config.palm_stability_threshold
                or abs(raw_y - oy) > self.config.palm_stability_threshold
            ):
                self._palm_hold_start = timestamp_s
                self._palm_hold_origin = (raw_x, raw_y)

        elapsed = max(0.0, timestamp_s - self._palm_hold_start)
        progress = min(1.0, elapsed / self.config.palm_hold_seconds)

        if elapsed >= self.config.palm_hold_seconds:
            self._mode = (
                AppMode.DISABLED
                if self._mode == AppMode.ENABLED
                else AppMode.ENABLED
            )
            self._palm_latched = True
            self._clear_palm_hold()
            self._motion_history.clear()
            self._phase = self._default_phase()
            status = (
                "TOGGLED OFF" if self._mode == AppMode.DISABLED else "TOGGLED ON"
            )
            return GestureAction(
                action_type=ActionType.TOGGLE_ENABLED,
                phase=self._phase,
                mode=self._mode,
                hold_progress=1.0,
                status_text=status,
            )

        self._phase = GesturePhase.HOLDING_PALM
        return GestureAction(
            action_type=ActionType.NONE,
            phase=self._phase,
            mode=self._mode,
            hold_progress=progress,
            status_text=f"HOLD PALM {int(progress * 100)}%",
        )

    def _handle_v_sign(
        self, timestamp_s: float, raw_y: float
    ) -> GestureAction:
        self._clear_palm_hold()
        self._palm_latched = False
        self._motion_history.clear()
        self._v_sign_miss_count = 0

        self._smoothed_y = apply_ema(
            self._smoothed_y, raw_y, self.config.smoothing_alpha
        )
        self._phase = GesturePhase.SCROLLING

        if self._anchor_y is None:
            self._anchor_y = self._smoothed_y
            return GestureAction(
                action_type=ActionType.NONE,
                scroll_delta=0.0,
                phase=self._phase,
                mode=self._mode,
                anchor_y=self._anchor_y,
                status_text="SCROLL ANCHOR SET",
            )

        dt = (
            max(0.0, timestamp_s - self._prev_timestamp)
            if self._prev_timestamp is not None
            else 0.0
        )
        delta = compute_scroll_delta(
            current_y=self._smoothed_y,
            anchor_y=self._anchor_y,
            deadzone=self.config.deadzone,
            sensitivity=self.config.sensitivity,
            dt=dt,
            invert=self.config.invert_scroll,
        )
        action_type = ActionType.SCROLL if delta != 0.0 else ActionType.NONE
        return GestureAction(
            action_type=action_type,
            scroll_delta=delta,
            phase=self._phase,
            mode=self._mode,
            anchor_y=self._anchor_y,
            status_text="SCROLLING" if delta != 0.0 else "SCROLL DEADZONE",
        )

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        """Process one frame of landmarks at timestamp_s and return the action."""
        try:
            if landmarks is None:
                self.reset()
                return GestureAction(
                    action_type=ActionType.NONE,
                    phase=self._phase,
                    mode=self._mode,
                    status_text="DISABLED"
                    if self._mode == AppMode.DISABLED
                    else "NO HAND",
                )

            pose = classify_pose(landmarks)
            raw_x, raw_y = hand_anchor_point(landmarks)

            if pose == HandPose.OPEN_PALM:
                return self._handle_open_palm(timestamp_s, raw_x, raw_y)

            self._palm_latched = False
            self._clear_palm_hold()

            if self._mode == AppMode.DISABLED:
                self._clear_scroll_state()
                self._motion_history.clear()
                self._phase = GesturePhase.DISABLED
                return GestureAction(
                    action_type=ActionType.NONE,
                    phase=self._phase,
                    mode=self._mode,
                    status_text="DISABLED",
                )

            if pose == HandPose.FIST:
                self._clear_scroll_state()
                self._motion_history.clear()
                self._phase = GesturePhase.PAUSED
                return GestureAction(
                    action_type=ActionType.NONE,
                    phase=self._phase,
                    mode=self._mode,
                    status_text="PAUSED (FIST)",
                )

            if pose == HandPose.V_SIGN:
                return self._handle_v_sign(timestamp_s, raw_y)

            # HandPose.OTHER
            if (
                self._phase == GesturePhase.SCROLLING
                and self._v_sign_miss_count < self.config.pose_debounce_frames
            ):
                self._v_sign_miss_count += 1
                self._motion_history.clear()
                return GestureAction(
                    action_type=ActionType.NONE,
                    scroll_delta=0.0,
                    phase=GesturePhase.SCROLLING,
                    mode=self._mode,
                    anchor_y=self._anchor_y,
                    status_text="SCROLLING (DEBOUNCE)",
                )

            self._clear_scroll_state()
            self._phase = GesturePhase.IDLE

            swipe_action = self._record_and_detect_swipe(timestamp_s, raw_x, raw_y)
            if swipe_action is not None:
                label = (
                    "SWIPE BACK"
                    if swipe_action == ActionType.SWIPE_BACK
                    else "SWIPE FWD"
                )
                return GestureAction(
                    action_type=swipe_action,
                    phase=self._phase,
                    mode=self._mode,
                    status_text=label,
                )

            return GestureAction(
                action_type=ActionType.NONE,
                phase=self._phase,
                mode=self._mode,
                status_text="IDLE",
            )
        finally:
            self._prev_timestamp = timestamp_s
