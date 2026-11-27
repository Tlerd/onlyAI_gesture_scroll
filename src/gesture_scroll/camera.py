from __future__ import annotations

import threading
from typing import Any, Protocol


class _Capture(Protocol):
    def read(self) -> tuple[bool, Any]: ...

    def release(self) -> None: ...


class CameraStream:
    """Read webcam frames on a background thread and keep only the latest one.

    The main loop then never waits for the camera while MediaPipe runs, and it
    always processes the newest frame instead of a queued, stale one.
    """

    def __init__(self, capture: _Capture) -> None:
        self._capture = capture
        self._cond = threading.Condition()
        self._frame: Any = None
        self._seq = 0
        self._read_seq = 0
        self._ended = False
        self._stop = threading.Event()
        self._thread = threading.Thread(
            target=self._run, name="camera-reader", daemon=True
        )
        self._thread.start()

    def _run(self) -> None:
        try:
            while not self._stop.is_set():
                ok, frame = self._capture.read()
                with self._cond:
                    if not ok:
                        break
                    self._frame = frame
                    self._seq += 1
                    self._cond.notify_all()
        finally:
            with self._cond:
                self._ended = True
                self._cond.notify_all()
            self._capture.release()

    def read(self, timeout_s: float = 2.0) -> Any | None:
        """Wait for a frame newer than the last one returned.

        Return None when the camera stops or no frame arrives in time.
        """
        with self._cond:
            self._cond.wait_for(
                lambda: self._seq > self._read_seq or self._ended,
                timeout=timeout_s,
            )
            if self._seq <= self._read_seq:
                return None
            self._read_seq = self._seq
            return self._frame

    def close(self) -> None:
        """Stop the reader thread and release the camera."""
        self._stop.set()
        self._thread.join(timeout=2.0)
