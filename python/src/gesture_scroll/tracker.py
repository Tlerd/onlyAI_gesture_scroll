from __future__ import annotations

from pathlib import Path
from typing import Self

import mediapipe as mp
import numpy as np
from mediapipe.tasks import python as mp_python
from mediapipe.tasks.python import vision as mp_vision

from gesture_scroll.types import Landmark


class HandTracker:
    """Wrapper around MediaPipe HandLandmarker in VIDEO running mode."""

    def __init__(
        self,
        model_path: Path,
        min_detection_confidence: float = 0.5,
        min_tracking_confidence: float = 0.5,
    ) -> None:
        options = mp_vision.HandLandmarkerOptions(
            base_options=mp_python.BaseOptions(
                model_asset_path=str(Path(model_path))
            ),
            running_mode=mp_vision.RunningMode.VIDEO,
            num_hands=1,
            min_hand_detection_confidence=min_detection_confidence,
            min_hand_presence_confidence=min_detection_confidence,
            min_tracking_confidence=min_tracking_confidence,
        )
        self._landmarker = mp_vision.HandLandmarker.create_from_options(options)

    def detect(
        self, frame_rgb: np.ndarray, timestamp_ms: int
    ) -> list[Landmark] | None:
        """Run hand landmark inference on an RGB frame and return 21 Landmarks."""
        mp_image = mp.Image(image_format=mp.ImageFormat.SRGB, data=frame_rgb)
        result = self._landmarker.detect_for_video(mp_image, timestamp_ms)
        if not result.hand_landmarks:
            return None

        return [
            Landmark(float(lm.x), float(lm.y), float(lm.z))
            for lm in result.hand_landmarks[0]
        ]

    def close(self) -> None:
        """Release MediaPipe HandLandmarker resources."""
        if getattr(self, "_landmarker", None) is not None:
            self._landmarker.close()
            self._landmarker = None

    def __enter__(self) -> Self:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()
