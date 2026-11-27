from __future__ import annotations

import math

import pytest

from gesture_scroll.config import default_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.modes import ModesGestureEngine
from gesture_scroll.pinch import PinchGestureEngine
from gesture_scroll.types import Landmark


def _make_hand(
    extended_fingers: tuple[bool, bool, bool, bool],
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
    thumb_extended: bool = True,
) -> list[Landmark]:
    """Generate 21 synthetic hand landmarks centered at (cx, cy).

    Args:
        extended_fingers: Extension flags for (index, middle, ring, pinky).
        cx: Normalized anchor X coordinate.
        cy: Normalized anchor Y coordinate.
        scale: Relative hand scale multiplier.
        thumb_extended: Whether thumb (1-4) is extended or folded across palm.
    """
    landmarks: list[Landmark] = [Landmark(0.0, 0.0, 0.0)] * 21

    # Wrist (0) and four finger MCPs (5, 9, 13, 17) chosen so their mean is (cx, cy).
    landmarks[0] = Landmark(cx, cy + 0.12 * scale, 0.0)

    # Thumb (1-4)
    if thumb_extended:
        landmarks[1] = Landmark(cx - 0.06 * scale, cy + 0.08 * scale, 0.0)
        landmarks[2] = Landmark(cx - 0.09 * scale, cy + 0.04 * scale, 0.0)
        landmarks[3] = Landmark(cx - 0.11 * scale, cy + 0.01 * scale, 0.0)
        landmarks[4] = Landmark(cx - 0.13 * scale, cy - 0.02 * scale, 0.0)
    else:
        landmarks[1] = Landmark(cx - 0.04 * scale, cy + 0.08 * scale, 0.0)
        landmarks[2] = Landmark(cx - 0.05 * scale, cy + 0.04 * scale, 0.0)
        landmarks[3] = Landmark(cx - 0.03 * scale, cy + 0.02 * scale, 0.0)
        landmarks[4] = Landmark(cx - 0.01 * scale, cy + 0.04 * scale, 0.0)

    finger_x_offsets = (-0.06, -0.02, 0.02, 0.06)
    finger_bases = (5, 9, 13, 17)

    for base_idx, dx, is_ext in zip(finger_bases, finger_x_offsets, extended_fingers):
        x = cx + dx * scale
        mcp_y = cy - 0.03 * scale
        pip_y = cy - 0.10 * scale
        if is_ext:
            dip_y = cy - 0.16 * scale
            tip_y = cy - 0.22 * scale
        else:
            dip_y = cy - 0.02 * scale
            tip_y = cy + 0.04 * scale

        landmarks[base_idx] = Landmark(x, mcp_y, 0.0)
        landmarks[base_idx + 1] = Landmark(x, pip_y, 0.0)
        landmarks[base_idx + 2] = Landmark(x, dip_y, 0.0)
        landmarks[base_idx + 3] = Landmark(x, tip_y, 0.0)

    return landmarks


def make_v_sign(cx: float = 0.5, cy: float = 0.5, scale: float = 1.0) -> list[Landmark]:
    return _make_hand((True, True, False, False), cx=cx, cy=cy, scale=scale)


def make_fist(cx: float = 0.5, cy: float = 0.5, scale: float = 1.0) -> list[Landmark]:
    return _make_hand((False, False, False, False), cx=cx, cy=cy, scale=scale)


def make_open_palm(cx: float = 0.5, cy: float = 0.5, scale: float = 1.0) -> list[Landmark]:
    return _make_hand((True, True, True, True), cx=cx, cy=cy, scale=scale)


def make_other(cx: float = 0.5, cy: float = 0.5, scale: float = 1.0) -> list[Landmark]:
    return _make_hand((True, False, False, False), cx=cx, cy=cy, scale=scale)


def make_thumbs_up(
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
) -> list[Landmark]:
    """Generate 21 synthetic landmarks for a thumbs-up pose centered at (cx, cy)."""
    landmarks = _make_hand(
        (False, False, False, False),
        cx=cx,
        cy=cy,
        scale=scale,
        thumb_extended=False,
    )
    landmarks[1] = Landmark(cx - 0.05 * scale, cy + 0.05 * scale, 0.0)
    landmarks[2] = Landmark(cx - 0.07 * scale, cy - 0.01 * scale, 0.0)
    landmarks[3] = Landmark(cx - 0.07 * scale, cy - 0.07 * scale, 0.0)
    landmarks[4] = Landmark(cx - 0.07 * scale, cy - 0.13 * scale, 0.0)
    return landmarks


def make_bunch(
    cx: float = 0.5,
    cy: float = 0.5,
    spread_ratio: float = 0.12,
    scale: float = 1.0,
) -> list[Landmark]:
    """Generate 21 synthetic landmarks with all 5 fingertips centered around (cx, cy)."""
    landmarks: list[Landmark] = [Landmark(0.0, 0.0, 0.0)] * 21

    size = 0.15 * scale
    landmarks[0] = Landmark(cx, cy + 0.18 * scale, 0.0)

    finger_x_offsets = (-0.06, -0.02, 0.02, 0.06)
    finger_bases = (5, 9, 13, 17)
    for base_idx, dx in zip(finger_bases, finger_x_offsets):
        landmarks[base_idx] = Landmark(cx + dx * scale, cy + 0.03 * scale, 0.0)

    radius = spread_ratio * size
    tip_indices = (4, 8, 12, 16, 20)
    tips: list[Landmark] = []
    for k in range(5):
        angle = 2.0 * math.pi * k / 5.0 - math.pi / 2.0
        tips.append(
            Landmark(
                cx + radius * math.cos(angle),
                cy + radius * math.sin(angle),
                0.0,
            )
        )
    for idx, tip in zip(tip_indices, tips):
        landmarks[idx] = tip

    # Thumb joints (1, 2, 3) from CMC toward tip 4
    cmc = Landmark(cx - 0.05 * scale, cy + 0.10 * scale, 0.0)
    landmarks[1] = cmc
    landmarks[2] = Landmark(
        cmc.x + 0.35 * (tips[0].x - cmc.x),
        cmc.y + 0.35 * (tips[0].y - cmc.y),
        0.0,
    )
    landmarks[3] = Landmark(
        cmc.x + 0.70 * (tips[0].x - cmc.x),
        cmc.y + 0.70 * (tips[0].y - cmc.y),
        0.0,
    )

    # Finger intermediate joints (PIP, DIP) between each MCP and its tip
    for base_idx, tip in zip(finger_bases, tips[1:]):
        mcp = landmarks[base_idx]
        landmarks[base_idx + 1] = Landmark(
            mcp.x + 0.40 * (tip.x - mcp.x),
            mcp.y + 0.40 * (tip.y - mcp.y),
            0.0,
        )
        landmarks[base_idx + 2] = Landmark(
            mcp.x + 0.75 * (tip.x - mcp.x),
            mcp.y + 0.75 * (tip.y - mcp.y),
            0.0,
        )

    return landmarks


def make_fingers(
    count: int,
    thumb_extended: bool = True,
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
) -> list[Landmark]:
    if count < 0 or count > 4:
        raise ValueError(f"count must be in 0..4, got {count}")
    flags = (count >= 1, count >= 2, count >= 3, count >= 4)
    return _make_hand(flags, cx=cx, cy=cy, scale=scale, thumb_extended=thumb_extended)


def make_one_finger_middle_on_thumb(
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
) -> list[Landmark]:
    """Generate 21 landmarks with index extended and middle bent onto thumb tip."""
    landmarks: list[Landmark] = [Landmark(0.0, 0.0, 0.0)] * 21

    axis_len = 0.16 * scale
    wrist = Landmark(cx, cy + 0.5 * axis_len, 0.0)
    mcp5 = Landmark(cx - 0.25 * axis_len, cy - 0.5 * axis_len, 0.0)
    mcp9 = Landmark(cx, cy - 0.5 * axis_len, 0.0)
    mcp13 = Landmark(cx + 0.20 * axis_len, cy - 0.5 * axis_len, 0.0)
    mcp17 = Landmark(cx + 0.40 * axis_len, cy - 0.5 * axis_len, 0.0)

    landmarks[0] = wrist
    landmarks[5] = mcp5
    landmarks[9] = mcp9
    landmarks[13] = mcp13
    landmarks[17] = mcp17

    # Thumb bent across palm so tip (4) is near middle tip (12)
    landmarks[1] = Landmark(cx - 0.20 * axis_len, cy + 0.30 * axis_len, 0.0)
    landmarks[2] = Landmark(cx - 0.15 * axis_len, cy, 0.0)
    landmarks[3] = Landmark(cx - 0.08 * axis_len, cy - 0.25 * axis_len, 0.0)
    landmarks[4] = Landmark(cx - 0.10 * axis_len, cy - 0.45 * axis_len, 0.0)

    # Index extended upward: dist(tip 8, wrist) > dist(pip 6, wrist) and far from thumb
    landmarks[6] = Landmark(cx - 0.25 * axis_len, cy - 0.90 * axis_len, 0.0)
    landmarks[7] = Landmark(cx - 0.25 * axis_len, cy - 1.20 * axis_len, 0.0)
    landmarks[8] = Landmark(cx - 0.25 * axis_len, cy - 1.50 * axis_len, 0.0)

    # Middle curled forward onto thumb tip: dist(tip 12, wrist) < dist(pip 10, wrist)
    landmarks[10] = Landmark(cx, cy - 1.00 * axis_len, 0.0)
    landmarks[11] = Landmark(cx, cy - 0.70 * axis_len, 0.0)
    landmarks[12] = Landmark(cx, cy - 0.45 * axis_len, 0.0)

    # Ring and pinky folded
    for base_idx, mcp in ((13, mcp13), (17, mcp17)):
        landmarks[base_idx + 1] = Landmark(mcp.x, mcp.y - 0.45 * axis_len, 0.0)
        landmarks[base_idx + 2] = Landmark(mcp.x, mcp.y - 0.10 * axis_len, 0.0)
        landmarks[base_idx + 3] = Landmark(mcp.x, mcp.y + 0.15 * axis_len, 0.0)

    return landmarks


def make_pinch_hand(
    index_ratio: float = 0.8,
    middle_ratio: float = 0.8,
    other_fingers_extended: bool = False,
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
) -> list[Landmark]:
    """Generate 21 synthetic hand landmarks with independent thumb-index and thumb-middle ratios."""
    landmarks: list[Landmark] = [Landmark(0.0, 0.0, 0.0)] * 21

    axis_len = 0.16 * scale
    wrist = Landmark(cx, cy + 0.5 * axis_len, 0.0)
    mcp9 = Landmark(cx, cy - 0.5 * axis_len, 0.0)
    mcp5 = Landmark(cx - 0.25 * axis_len, cy - 0.5 * axis_len, 0.0)
    mcp13 = Landmark(cx + 0.20 * axis_len, cy - 0.5 * axis_len, 0.0)
    mcp17 = Landmark(cx + 0.40 * axis_len, cy - 0.5 * axis_len, 0.0)

    landmarks[0] = wrist
    landmarks[5] = mcp5
    landmarks[9] = mcp9
    landmarks[13] = mcp13
    landmarks[17] = mcp17

    tip4 = Landmark(cx, cy - 1.2 * axis_len, 0.0)
    thumb_cmc = Landmark(cx - 0.20 * axis_len, cy + 0.30 * axis_len, 0.0)
    landmarks[1] = thumb_cmc
    landmarks[2] = Landmark(
        thumb_cmc.x + 0.35 * (tip4.x - thumb_cmc.x),
        thumb_cmc.y + 0.35 * (tip4.y - thumb_cmc.y),
        0.0,
    )
    landmarks[3] = Landmark(
        thumb_cmc.x + 0.70 * (tip4.x - thumb_cmc.x),
        thumb_cmc.y + 0.70 * (tip4.y - thumb_cmc.y),
        0.0,
    )
    landmarks[4] = tip4

    tip8 = Landmark(tip4.x - index_ratio * axis_len, tip4.y, 0.0)
    landmarks[6] = Landmark(
        mcp5.x + 0.35 * (tip8.x - mcp5.x),
        mcp5.y + 0.35 * (tip8.y - mcp5.y),
        0.0,
    )
    landmarks[7] = Landmark(
        mcp5.x + 0.70 * (tip8.x - mcp5.x),
        mcp5.y + 0.70 * (tip8.y - mcp5.y),
        0.0,
    )
    landmarks[8] = tip8

    tip12 = Landmark(tip4.x + middle_ratio * axis_len, tip4.y, 0.0)
    landmarks[10] = Landmark(
        mcp9.x + 0.35 * (tip12.x - mcp9.x),
        mcp9.y + 0.35 * (tip12.y - mcp9.y),
        0.0,
    )
    landmarks[11] = Landmark(
        mcp9.x + 0.70 * (tip12.x - mcp9.x),
        mcp9.y + 0.70 * (tip12.y - mcp9.y),
        0.0,
    )
    landmarks[12] = tip12

    for base_idx, mcp in ((13, mcp13), (17, mcp17)):
        if other_fingers_extended:
            landmarks[base_idx + 1] = Landmark(mcp.x, mcp.y - 0.45 * axis_len, 0.0)
            landmarks[base_idx + 2] = Landmark(mcp.x, mcp.y - 0.70 * axis_len, 0.0)
            landmarks[base_idx + 3] = Landmark(mcp.x, mcp.y - 0.95 * axis_len, 0.0)
        else:
            landmarks[base_idx + 1] = Landmark(mcp.x, mcp.y - 0.25 * axis_len, 0.0)
            landmarks[base_idx + 2] = Landmark(mcp.x, mcp.y - 0.10 * axis_len, 0.0)
            landmarks[base_idx + 3] = Landmark(mcp.x, mcp.y + 0.15 * axis_len, 0.0)

    return landmarks


@pytest.fixture
def default_engine() -> GestureEngine:
    return GestureEngine(default_config())


@pytest.fixture
def pinch_engine() -> PinchGestureEngine:
    return PinchGestureEngine(default_config())


@pytest.fixture
def modes_engine() -> ModesGestureEngine:
    return ModesGestureEngine(default_config())
