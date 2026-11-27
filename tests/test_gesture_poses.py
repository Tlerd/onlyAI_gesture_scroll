from __future__ import annotations

import pytest

from gesture_scroll.gesture import classify_pose
from gesture_scroll.types import HandPose, Landmark
from tests.conftest import make_fist, make_open_palm, make_other, make_v_sign


def test_classify_v_sign() -> None:
    assert classify_pose(make_v_sign()) == HandPose.V_SIGN


def test_classify_fist() -> None:
    assert classify_pose(make_fist()) == HandPose.FIST


def test_classify_open_palm() -> None:
    assert classify_pose(make_open_palm()) == HandPose.OPEN_PALM


def test_classify_other_single_finger() -> None:
    assert classify_pose(make_other()) == HandPose.OTHER


@pytest.mark.parametrize("scale", [0.4, 1.0, 2.0])
def test_classify_scale_invariant(scale: float) -> None:
    assert classify_pose(make_v_sign(cx=0.3, cy=0.7, scale=scale)) == HandPose.V_SIGN
    assert classify_pose(make_fist(cx=0.7, cy=0.3, scale=scale)) == HandPose.FIST
    assert classify_pose(make_open_palm(cx=0.5, cy=0.5, scale=scale)) == HandPose.OPEN_PALM
    assert classify_pose(make_other(cx=0.4, cy=0.6, scale=scale)) == HandPose.OTHER


@pytest.mark.parametrize("count", [0, 10, 20, 22])
def test_invalid_landmark_count_raises(count: int) -> None:
    bad_landmarks = [Landmark(0.5, 0.5, 0.0)] * count
    with pytest.raises(ValueError):
        classify_pose(bad_landmarks)
