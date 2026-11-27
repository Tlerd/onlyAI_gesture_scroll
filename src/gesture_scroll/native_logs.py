"""Hide the INFO/WARNING lines that MediaPipe's C++ code prints to stderr.

Import this module before mediapipe so the environment variables take effect.
"""

from __future__ import annotations

import os
import sys

os.environ.setdefault("GLOG_minloglevel", "2")
os.environ.setdefault("TF_CPP_MIN_LOG_LEVEL", "3")
os.environ.setdefault("ABSL_MIN_LOG_LEVEL", "3")


def silence_native_stderr() -> None:
    """Send native (C/C++) stderr output to the null device.

    Python's own sys.stderr keeps writing to the real console, so tracebacks
    and error messages from this app still show.
    """
    sys.stderr.flush()
    saved_fd = os.dup(2)
    null_fd = os.open(os.devnull, os.O_WRONLY)
    os.dup2(null_fd, 2)
    os.close(null_fd)
    sys.stderr = os.fdopen(
        saved_fd, "w", buffering=1, encoding="utf-8", errors="replace"
    )
