from __future__ import annotations

from collections.abc import Sequence

import cv2
import numpy as np

from gesture_scroll.types import (
    AppMode,
    GestureAction,
    GesturePhase,
    Landmark,
    LockedMode,
)

_HAND_CONNECTIONS: tuple[tuple[int, int], ...] = (
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (0, 5),
    (5, 6),
    (6, 7),
    (7, 8),
    (5, 9),
    (9, 10),
    (10, 11),
    (11, 12),
    (9, 13),
    (13, 14),
    (14, 15),
    (15, 16),
    (13, 17),
    (17, 18),
    (18, 19),
    (19, 20),
    (0, 17),
)


class PreviewWindow:
    """Compact always-on-top OpenCV preview window with gesture overlays."""

    def __init__(
        self,
        width: int = 320,
        height: int = 240,
        window_name: str = "Gesture Scroll",
        deadzone: float = 0.04,
        arrow_threshold: float = 0.08,
    ) -> None:
        self.width = width
        self.height = height
        self.window_name = window_name
        self.deadzone = deadzone
        self.arrow_threshold = arrow_threshold
        self._window_created = False

    def _ensure_window(self) -> None:
        if self._window_created:
            return
        cv2.namedWindow(self.window_name, cv2.WINDOW_NORMAL)
        cv2.resizeWindow(self.window_name, self.width, self.height)
        cv2.setWindowProperty(self.window_name, cv2.WND_PROP_TOPMOST, 1)
        self._window_created = True

    def _draw_landmarks(
        self, canvas: np.ndarray, landmarks: Sequence[Landmark]
    ) -> None:
        h, w = canvas.shape[:2]
        points = [
            (int(lm.x * w), int(lm.y * h))
            for lm in landmarks
        ]
        for start_idx, end_idx in _HAND_CONNECTIONS:
            cv2.line(canvas, points[start_idx], points[end_idx], (0, 220, 180), 1)
        for px, py in points:
            cv2.circle(canvas, (px, py), 3, (0, 165, 255), -1)

    def _draw_scroll_guides(
        self, canvas: np.ndarray, anchor_y: float
    ) -> None:
        h, w = canvas.shape[:2]
        ay = int(anchor_y * h)
        dz_px = int(self.deadzone * h)
        top_y = max(0, ay - dz_px)
        bot_y = min(h - 1, ay + dz_px)
        cv2.line(canvas, (0, top_y), (w, top_y), (120, 120, 255), 1)
        cv2.line(canvas, (0, bot_y), (w, bot_y), (120, 120, 255), 1)
        cv2.line(canvas, (0, ay), (w, ay), (0, 255, 0), 2)

    def _draw_arrow_guides(
        self, canvas: np.ndarray, anchor_x: float, anchor_y: float
    ) -> None:
        h, w = canvas.shape[:2]
        ax = int(anchor_x * w)
        ay = int(anchor_y * h)
        tx = int(self.arrow_threshold * w)
        ty = int(self.arrow_threshold * h)
        cv2.rectangle(
            canvas,
            (max(0, ax - tx), max(0, ay - ty)),
            (min(w - 1, ax + tx), min(h - 1, ay + ty)),
            (120, 180, 255),
            1,
        )
        cv2.line(canvas, (max(0, ax - 8), ay), (min(w - 1, ax + 8), ay), (0, 255, 0), 2)
        cv2.line(canvas, (ax, max(0, ay - 8)), (ax, min(h - 1, ay + 8)), (0, 255, 0), 2)

    def _draw_hold_bar(self, canvas: np.ndarray, progress: float) -> None:
        h, w = canvas.shape[:2]
        bar_w = int(w * 0.6)
        bar_h = 10
        x0 = (w - bar_w) // 2
        y0 = h - 22
        cv2.rectangle(canvas, (x0, y0), (x0 + bar_w, y0 + bar_h), (200, 200, 200), 1)
        fill_w = max(0, min(bar_w, int(bar_w * progress)))
        cv2.rectangle(canvas, (x0, y0), (x0 + fill_w, y0 + bar_h), (0, 220, 100), -1)

    def _draw_pinch_guides(
        self,
        canvas: np.ndarray,
        landmarks: Sequence[Landmark],
        action: GestureAction,
    ) -> None:
        if action.phase not in (GesturePhase.PINCHED, GesturePhase.SCROLLING):
            return
        if action.locked_direction is None:
            return
        h, w = canvas.shape[:2]
        thumb_pt = (int(landmarks[4].x * w), int(landmarks[4].y * h))
        target_idx = 8 if action.locked_direction < 0 else 12
        target_pt = (int(landmarks[target_idx].x * w), int(landmarks[target_idx].y * h))
        line_color = (
            (0, 255, 120) if action.phase == GesturePhase.SCROLLING else (255, 200, 0)
        )
        cv2.line(canvas, thumb_pt, target_pt, line_color, 2)

    def _draw_pinch_info_bar(
        self,
        canvas: np.ndarray,
        action: GestureAction,
    ) -> None:
        if action.locked_direction is None:
            return
        h, w = canvas.shape[:2]
        dir_label = "UP" if action.locked_direction > 0 else "DOWN"
        pair_label = "MID" if action.locked_direction > 0 else "IDX"
        if action.phase == GesturePhase.SCROLLING and action.scroll_speed == 0.0:
            info = f"DIR: {dir_label} ({pair_label}) | SPD: 0.0 (LOCKED)"
        else:
            info = f"DIR: {dir_label} ({pair_label}) | SPD: {action.scroll_speed:.1f}"
        cv2.rectangle(canvas, (0, h - 22), (w, h), (20, 20, 20), -1)
        cv2.putText(
            canvas,
            info,
            (6, h - 7),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.42,
            (0, 255, 255),
            1,
            cv2.LINE_AA,
        )

    def render(
        self,
        frame_bgr: np.ndarray,
        landmarks: Sequence[Landmark] | None,
        action: GestureAction,
        fps_actual: float,
    ) -> bool:
        """Render overlay onto the frame and return False if user closed/quit."""
        self._ensure_window()
        canvas = cv2.resize(frame_bgr, (self.width, self.height))

        if action.phase == GesturePhase.SCROLLING and action.anchor_y is not None:
            self._draw_scroll_guides(canvas, action.anchor_y)
        elif (
            action.active_mode in (LockedMode.ARROWS, LockedMode.NAVIGATE)
            and action.anchor_x is not None
            and action.anchor_y is not None
        ):
            self._draw_arrow_guides(canvas, action.anchor_x, action.anchor_y)

        if landmarks is not None and len(landmarks) == 21:
            self._draw_landmarks(canvas, landmarks)
            if action.anchor_y is None and action.phase in (
                GesturePhase.PINCHED,
                GesturePhase.SCROLLING,
            ):
                self._draw_pinch_guides(canvas, landmarks, action)

        if (
            action.phase in (GesturePhase.HOLDING_PALM, GesturePhase.SELECTING)
            or action.hold_progress > 0.0
        ):
            self._draw_hold_bar(canvas, action.hold_progress)
        elif action.anchor_y is None:
            self._draw_pinch_info_bar(canvas, action)

        if action.phase == GesturePhase.SLEEPING:
            badge_color = (255, 180, 60)
        elif action.mode == AppMode.ENABLED:
            badge_color = (0, 220, 0)
        else:
            badge_color = (0, 80, 255)
        status = action.status_text or action.phase.name
        is_modes_status = (
            action.active_mode is not None
            or action.phase in (GesturePhase.SELECTING, GesturePhase.SLEEPING)
            or status.startswith("AWAKE")
        )
        if is_modes_status:
            title_text = status
        else:
            title_text = f"{action.mode.name} | {status}"
        title_scale = 0.38 if len(title_text) > 22 else 0.45
        cv2.rectangle(canvas, (0, 0), (self.width, 26), (20, 20, 20), -1)
        cv2.putText(
            canvas,
            title_text,
            (6, 17),
            cv2.FONT_HERSHEY_SIMPLEX,
            title_scale,
            badge_color,
            1,
            cv2.LINE_AA,
        )
        cv2.putText(
            canvas,
            f"{fps_actual:4.1f}fps",
            (self.width - 58, 17),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.4,
            (220, 220, 220),
            1,
            cv2.LINE_AA,
        )

        cv2.imshow(self.window_name, canvas)
        key = cv2.waitKey(1) & 0xFF
        if key in (ord("q"), ord("Q"), 27):
            return False

        try:
            visible = cv2.getWindowProperty(self.window_name, cv2.WND_PROP_VISIBLE)
            if visible < 1:
                return False
        except cv2.error:
            return False

        return True

    def close(self) -> None:
        """Safely destroy the preview window if it was created."""
        if not self._window_created:
            return
        try:
            cv2.destroyWindow(self.window_name)
        except cv2.error:
            pass
        self._window_created = False
