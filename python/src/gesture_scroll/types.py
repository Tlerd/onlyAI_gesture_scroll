from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from enum import Enum
from typing import Protocol


@dataclass(frozen=True, slots=True)
class Landmark:
    """Normalized 3D hand landmark in [0.0, 1.0] image coordinates."""

    x: float
    y: float
    z: float = 0.0


class HandPose(Enum):
    """Classified static hand poses."""

    NONE = "none"
    V_SIGN = "v_sign"
    FIST = "fist"
    OPEN_PALM = "open_palm"
    OTHER = "other"


class AppMode(Enum):
    """Global application active mode."""

    ENABLED = "enabled"
    DISABLED = "disabled"


class GesturePhase(Enum):
    """Detailed gesture state machine phase."""

    IDLE = "idle"
    PINCHED = "pinched"
    SCROLLING = "scrolling"
    PAUSED = "paused"
    HOLDING_PALM = "holding_palm"
    DISABLED = "disabled"
    SELECTING = "selecting"
    ACTIVE = "active"
    SLEEPING = "sleeping"


class LockedMode(Enum):
    """Locked sub-mode within the modes gesture engine."""

    SCROLL = "scroll"
    ARROWS = "arrows"
    NAVIGATE = "navigate"


class ActionType(Enum):
    """Output action emitted by the gesture state machine."""

    NONE = "none"
    SCROLL = "scroll"
    SWIPE_BACK = "swipe_back"
    SWIPE_FORWARD = "swipe_forward"
    TOGGLE_ENABLED = "toggle_enabled"
    KEY_PRESS = "key_press"


@dataclass(frozen=True, slots=True)
class GestureAction:
    """Result of processing a single frame through a gesture engine."""

    action_type: ActionType
    scroll_delta: float = 0.0
    phase: GesturePhase = GesturePhase.IDLE
    mode: AppMode = AppMode.ENABLED
    anchor_y: float | None = None
    hold_progress: float = 0.0
    status_text: str = ""
    locked_direction: int | None = None
    scroll_speed: float = 0.0
    key_name: str | None = None
    active_mode: LockedMode | None = None
    anchor_x: float | None = None


class GestureEngineProtocol(Protocol):
    """Common interface for gesture state machine engines."""

    def update(
        self, landmarks: Sequence[Landmark] | None, timestamp_s: float
    ) -> GestureAction:
        """Process one frame of landmarks at timestamp_s and return the action."""

    def reset(self) -> None:
        """Reset transient tracking state."""
