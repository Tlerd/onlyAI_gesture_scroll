from __future__ import annotations

import shutil
import urllib.error
import urllib.request
from pathlib import Path

MODEL_URL = (
    "https://storage.googleapis.com/mediapipe-models/"
    "hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task"
)
_MIN_MODEL_BYTES = 100_000


def ensure_model(model_path: Path, url: str = MODEL_URL) -> Path:
    """Ensure the MediaPipe hand landmarker task file exists and is non-empty.

    Downloads to a temporary ``.tmp`` file first and atomically renames it on
    completion so interrupted downloads never leave a corrupted model file.
    """
    model_path = Path(model_path)
    if model_path.exists() and model_path.stat().st_size >= _MIN_MODEL_BYTES:
        return model_path

    model_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = model_path.with_suffix(f"{model_path.suffix}.tmp")

    try:
        with urllib.request.urlopen(url, timeout=60) as response, tmp_path.open(
            "wb"
        ) as dst:
            shutil.copyfileobj(response, dst)

        size = tmp_path.stat().st_size
        if size < _MIN_MODEL_BYTES:
            raise RuntimeError(
                f"Downloaded model at '{tmp_path}' is unexpectedly small ({size} bytes)."
            )

        tmp_path.replace(model_path)
        return model_path
    except (urllib.error.URLError, OSError, RuntimeError) as exc:
        if tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
        raise RuntimeError(
            f"Failed to download MediaPipe hand landmarker model to '{model_path}'. "
            f"Check your internet connection or download it manually from:\n  {url}\n"
            f"and save it to:\n  {model_path}\n"
            f"Underlying error: {exc}"
        ) from exc
