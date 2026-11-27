from __future__ import annotations

import threading
import time

from gesture_scroll.camera import CameraStream


class FakeCapture:
    """Mimics cv2.VideoCapture: yields numbered frames, then fails."""

    def __init__(self, frames: int, delay_s: float = 0.0) -> None:
        self._left = frames
        self._next = 0
        self._delay = delay_s
        self.released = threading.Event()

    def read(self) -> tuple[bool, int | None]:
        if self._delay:
            time.sleep(self._delay)
        if self._left <= 0:
            return False, None
        self._left -= 1
        self._next += 1
        return True, self._next

    def release(self) -> None:
        self.released.set()


def test_read_returns_frames_in_increasing_order() -> None:
    stream = CameraStream(FakeCapture(frames=50, delay_s=0.002))
    try:
        first = stream.read(timeout_s=1.0)
        second = stream.read(timeout_s=1.0)
        assert first is not None and second is not None
        assert second > first
    finally:
        stream.close()


def test_read_never_returns_same_frame_twice() -> None:
    stream = CameraStream(FakeCapture(frames=3, delay_s=0.01))
    try:
        seen = []
        while (frame := stream.read(timeout_s=0.5)) is not None:
            seen.append(frame)
        assert len(seen) == len(set(seen))
    finally:
        stream.close()


def test_read_skips_stale_frames_when_consumer_is_slow() -> None:
    stream = CameraStream(FakeCapture(frames=1000, delay_s=0.001))
    try:
        stream.read(timeout_s=1.0)
        time.sleep(0.1)
        latest = stream.read(timeout_s=1.0)
        assert latest is not None and latest > 10
    finally:
        stream.close()


def test_read_returns_none_after_camera_ends() -> None:
    stream = CameraStream(FakeCapture(frames=0))
    try:
        assert stream.read(timeout_s=1.0) is None
    finally:
        stream.close()


def test_close_releases_capture() -> None:
    cap = FakeCapture(frames=1000, delay_s=0.001)
    stream = CameraStream(cap)
    stream.close()
    assert cap.released.wait(1.0)
