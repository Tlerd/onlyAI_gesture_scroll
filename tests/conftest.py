from __future__ import annotations

import math

import pytest

from gesture_scroll.config import default_config
from gesture_scroll.gesture import GestureEngine
from gesture_scroll.pinch import PinchGestureEngine
from gesture_scroll.types import Landmark


def _make_hand(
    extended_fingers: tuple[bool, bool, bool, bool],
    cx: float = 0.5,
    cy: float = 0.5,
    scale: float = 1.0,
) -> list[Landmark]:
    """Generate 21 synthetic hand landmarks centered at (cx, cy).

    Args:
        extended_fingers: Extension flags for (index, middle, ring, pinky).
        cx: Normalized anchor X coordinate.
        cy: Normalized anchor Y coordinate.
        scale: Relative hand scale multiplier.
    """
    landmarks: list[Landmark] = [Landmark(0.0, 0.0, 0.0)] * 21

    # Wrist (0) and four finger MCPs (5, 9, 13, 17) chosen so their mean is (cx, cy).
    landmarks[0] = Landmark(cx, cy + 0.12 * scale, 0.0)

    # Thumb (1-4)
    landmarks[1] = Landmark(cx - 0.06 * scale, cy + 0.08 * scale, 0.0)
    landmarks[2] = Landmark(cx - 0.09 * scale, cy + 0.04 * scale, 0.0)
    landmarks[3] = Landmark(cx - 0.11 * scale, cy + 0.01 * scale, 0.0)
    landmarks[4] = Landmark(cx - 0.13 * scale, cy - 0.02 * scale, 0.0)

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
