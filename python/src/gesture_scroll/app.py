from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path
from typing import cast

from gesture_scroll.native_logs import silence_native_stderr  # before mediapipe

import cv2

from gesture_scroll.camera import CameraStream
from gesture_scroll.config import AppConfig, load_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.model_loader import ensure_model
from gesture_scroll.modes import ModesGestureEngine
from gesture_scroll.pinch import PinchGestureEngine
from gesture_scroll.preview import PreviewWindow
from gesture_scroll.tracker import HandTracker
from gesture_scroll.types import (
    ActionType,
    GestureAction,
    GestureEngineProtocol,
    GesturePhase,
)
from gesture_scroll.win_input import InputController, KeyName, WindowsSendInputController

def app_base_dir() -> Path:
    """Folder that holds config.json and models/.

    From source this is the working folder. In a PyInstaller exe it is the
    exe's own folder, so a shortcut started elsewhere still finds its files.
    """
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path.cwd()


_DEFAULT_CONFIG_PATH = Path("config.json")
_DEFAULT_MODEL_PATH = Path("models/hand_landmarker.task")
_INFERENCE_MAX_WIDTH = 480


class FrameRateLimiter:
    """Sleep helper to maintain a target frame rate with minimal CPU usage."""

    def __init__(self, target_fps: int) -> None:
        if target_fps <= 0:
            raise ValueError(f"target_fps must be > 0, got {target_fps}")
        self.interval = 1.0 / target_fps
        self._last_tick = time.monotonic()

    def set_fps(self, target_fps: int) -> None:
        """Update the target frame rate interval."""
        if target_fps <= 0:
            raise ValueError(f"target_fps must be > 0, got {target_fps}")
        self.interval = 1.0 / target_fps

    def wait(self) -> float:
        """Sleep for the remaining frame budget and return elapsed seconds."""
        now = time.monotonic()
        elapsed = now - self._last_tick
        remaining = self.interval - elapsed
        if remaining > 0.0:
            time.sleep(remaining)
        new_now = time.monotonic()
        dt = max(1e-6, new_now - self._last_tick)
        self._last_tick = new_now
        return dt


def open_camera(camera_index: int) -> cv2.VideoCapture:
    """Open webcam preferring DirectShow on Windows with default fallback."""
    if sys.platform == "win32":
        cap = cv2.VideoCapture(camera_index, cv2.CAP_DSHOW)
        if cap.isOpened():
            return cap
        cap.release()

    cap = cv2.VideoCapture(camera_index)
    if not cap.isOpened():
        cap.release()
        raise RuntimeError(f"Could not open webcam at camera_index={camera_index}.")
    return cap


def _prepare_rgb_for_inference(frame_bgr: cv2.Mat) -> cv2.Mat:
    h, w = frame_bgr.shape[:2]
    if w > _INFERENCE_MAX_WIDTH:
        scale = _INFERENCE_MAX_WIDTH / float(w)
        resized = cv2.resize(frame_bgr, (_INFERENCE_MAX_WIDTH, int(h * scale)))
    else:
        resized = frame_bgr
    return cv2.cvtColor(resized, cv2.COLOR_BGR2RGB)


def _dispatch_action(
    controller: InputController,
    action: GestureAction,
) -> None:
    if action.action_type == ActionType.SCROLL:
        controller.scroll(action.scroll_delta)
    elif action.action_type == ActionType.SWIPE_BACK:
        controller.navigate("back")
    elif action.action_type == ActionType.SWIPE_FORWARD:
        controller.navigate("forward")
    elif action.action_type == ActionType.KEY_PRESS and action.key_name is not None:
        controller.press_key(cast(KeyName, action.key_name))


def target_fps_for_action(cfg: AppConfig, action: GestureAction) -> int:
    """Return sleep_fps (capped by cfg.fps) when sleeping, else cfg.fps."""
    if action.phase == GesturePhase.SLEEPING:
        return min(cfg.sleep_fps, cfg.fps)
    return cfg.fps


def create_gesture_engine(cfg: AppConfig) -> GestureEngineProtocol:
    """Create the gesture engine configured by cfg.gesture_mode."""
    if cfg.gesture_mode == "modes":
        return ModesGestureEngine(cfg)
    if cfg.gesture_mode == "pinch":
        return PinchGestureEngine(cfg)
    if cfg.gesture_mode == "classic":
        return GestureEngine(cfg)
    raise ValueError(f"Unsupported gesture_mode: {cfg.gesture_mode!r}")


def run_app(
    config_path: Path = _DEFAULT_CONFIG_PATH,
    model_path: Path = _DEFAULT_MODEL_PATH,
) -> int:
    """Run the webcam gesture-scroll main loop until user exit."""
    cfg = load_config(config_path)
    resolved_model = ensure_model(model_path)

    camera = CameraStream(open_camera(cfg.camera_index))
    tracker: HandTracker | None = None
    preview: PreviewWindow | None = None

    try:
        tracker = HandTracker(resolved_model)
        engine = create_gesture_engine(cfg)
        controller: InputController = WindowsSendInputController()
        preview = PreviewWindow(
            width=cfg.preview_width,
            height=cfg.preview_height,
            deadzone=cfg.deadzone,
            arrow_threshold=cfg.arrow_threshold,
        )
        limiter = FrameRateLimiter(cfg.fps)

        fps_actual = float(cfg.fps)
        prev_ts_ms = -1

        while True:
            frame_bgr = camera.read()
            if frame_bgr is None:
                break

            if cfg.flip_horizontal:
                frame_bgr = cv2.flip(frame_bgr, 1)

            frame_rgb = _prepare_rgb_for_inference(frame_bgr)
            now_ms = int(time.monotonic() * 1000)
            timestamp_ms = max(prev_ts_ms + 1, now_ms)
            prev_ts_ms = timestamp_ms

            landmarks = tracker.detect(frame_rgb, timestamp_ms)
            action = engine.update(landmarks, timestamp_ms / 1000.0)
            _dispatch_action(controller, action)

            if not preview.render(frame_bgr, landmarks, action, fps_actual):
                break

            limiter.set_fps(target_fps_for_action(cfg, action))
            dt = limiter.wait()
            fps_actual = 0.9 * fps_actual + 0.1 / dt
    finally:
        if preview is not None:
            preview.close()
        if tracker is not None:
            tracker.close()
        camera.close()

    return 0


def main(argv: list[str] | None = None) -> int:
    """CLI entry point for gesture-scroll."""
    parser = argparse.ArgumentParser(
        prog="gesture-scroll",
        description="Control Windows scrolling and navigation using hand gestures.",
    )
    base = app_base_dir()
    parser.add_argument(
        "--config",
        type=Path,
        default=base / _DEFAULT_CONFIG_PATH,
        help="Path to JSON configuration file (default: config.json).",
    )
    parser.add_argument(
        "--model",
        type=Path,
        default=base / _DEFAULT_MODEL_PATH,
        help="Path to MediaPipe hand_landmarker.task file.",
    )
    parser.add_argument(
        "--verbose",
        action="store_true",
        help="Show MediaPipe's native INFO/WARNING log lines.",
    )
    args = parser.parse_args(argv)
    if not args.verbose:
        silence_native_stderr()
    return run_app(config_path=args.config, model_path=args.model)
