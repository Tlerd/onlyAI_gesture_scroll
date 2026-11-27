"""Webcam hand-gesture scrolling and browser navigation for Windows."""

from gesture_scroll.config import AppConfig, default_config, load_config, validate_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.pinch import PinchGestureEngine
from gesture_scroll.types import (
    ActionType,
    AppMode,
    GestureAction,
    GestureEngineProtocol,
    GesturePhase,
    HandPose,
    Landmark,
)

__all__ = [
    "ActionType",
    "AppConfig",
    "AppMode",
    "GestureAction",
    "GestureEngine",
    "GestureEngineProtocol",
    "GesturePhase",
    "HandPose",
    "Landmark",
    "PinchGestureEngine",
    "default_config",
    "load_config",
    "validate_config",
]
