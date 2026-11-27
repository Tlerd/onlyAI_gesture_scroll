from __future__ import annotations

import argparse
import json
import math
import subprocess
import tempfile
from pathlib import Path

import cv2
import mediapipe as mp
import numpy as np
from mediapipe.tasks import python as mp_python
from mediapipe.tasks.python import vision as mp_vision


def run_mediapipe(img_bgr: np.ndarray, model_path: Path, min_conf: float = 0.5):
    options = mp_vision.HandLandmarkerOptions(
        base_options=mp_python.BaseOptions(model_asset_path=str(model_path)),
        running_mode=mp_vision.RunningMode.IMAGE,
        num_hands=1,
        min_hand_detection_confidence=min_conf,
        min_hand_presence_confidence=min_conf,
    )
    with mp_vision.HandLandmarker.create_from_options(options) as landmarker:
        rgb = cv2.cvtColor(img_bgr, cv2.COLOR_BGR2RGB)
        res = landmarker.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb))
        if not res.hand_landmarks:
            return None
        return [[float(p.x), float(p.y), float(p.z)] for p in res.hand_landmarks[0]]


def run_rust_on_array(exe_path: Path, img_bgr: np.ndarray) -> dict:
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tmp:
        tmp_path = Path(tmp.name)
    try:
        cv2.imwrite(str(tmp_path), img_bgr)
        proc = subprocess.run(
            [str(exe_path), "--image", str(tmp_path)],
            capture_output=True,
            text=True,
            check=True,
        )
        return json.loads(proc.stdout.strip())
    finally:
        if tmp_path.exists():
            tmp_path.unlink()


def compare_landmarks(mp_lms: list[list[float]], rs_lms: list[list[float]]) -> None:
    d2 = [math.hypot(a[0] - b[0], a[1] - b[1]) for a, b in zip(mp_lms, rs_lms)]
    d3 = [
        math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2)
        for a, b in zip(mp_lms, rs_lms)
    ]
    print(f"  2D distance (normalized): mean={sum(d2)/len(d2):.6f}, max={max(d2):.6f}")
    print(f"  3D distance (normalized): mean={sum(d3)/len(d3):.6f}, max={max(d3):.6f}")


def strip_yellow_overlay_crop(img_bgr: np.ndarray) -> np.ndarray:
    crop = img_bgr[175:700, 80:880]
    hsv = cv2.cvtColor(crop, cv2.COLOR_BGR2HSV)
    mask = cv2.inRange(hsv, np.array([20, 120, 150]), np.array([40, 255, 255]))
    mask = cv2.dilate(mask, np.ones((5, 5), np.uint8))
    return cv2.inpaint(crop, mask, 5, cv2.INPAINT_TELEA)


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Compare Python MediaPipe vs Rust gesture-scroll.")
    parser.add_argument(
        "--image",
        type=Path,
        default=repo_root / "rust/testdata/hand_pinch.png",
    )
    parser.add_argument(
        "--exe",
        type=Path,
        default=repo_root / "rust/target/release/gesture-scroll.exe",
    )
    args = parser.parse_args()

    model_path = repo_root / "rust/models/hand_landmarker.task"
    img = cv2.imread(str(args.image))
    if img is None:
        raise FileNotFoundError(f"Could not read image: {args.image}")

    mp_lms = run_mediapipe(img, model_path)
    used_img = img

    if mp_lms is None:
        print("MediaPipe found no hand on raw image; brightening x2.2 and upscaling x2...")
        bright = cv2.convertScaleAbs(img, alpha=2.2, beta=0)
        used_img = cv2.resize(bright, (0, 0), fx=2.0, fy=2.0, interpolation=cv2.INTER_LINEAR)
        mp_lms = run_mediapipe(used_img, model_path)

    rust_out = run_rust_on_array(args.exe, used_img)
    print(f"MediaPipe landmarks: {'21 points' if mp_lms is not None else 'none'}")
    print(
        f"Rust output: presence={rust_out['presence']:.4f}, "
        f"ms_detect={rust_out['ms_detect']:.2f}, ms_landmark={rust_out['ms_landmark']:.2f}, "
        f"landmarks={'21 points' if rust_out['landmarks'] else 'none'}"
    )

    if mp_lms is not None and rust_out["landmarks"] is not None:
        compare_landmarks(mp_lms, rust_out["landmarks"])
        return 0

    print(
        "Note: hand_pinch.png is a UI screenshot with yellow landmarks drawn over the hand. "
        "Running diagnostic check on cropped webcam region with yellow overlay inpainted..."
    )
    clean_crop = strip_yellow_overlay_crop(img)
    mp_clean = run_mediapipe(clean_crop, model_path)
    rs_clean = run_rust_on_array(args.exe, clean_crop)
    print(f"Diagnostic MediaPipe landmarks: {'21 points' if mp_clean is not None else 'none'}")
    print(
        f"Diagnostic Rust output: presence={rs_clean['presence']:.4f}, "
        f"ms_detect={rs_clean['ms_detect']:.2f}, ms_landmark={rs_clean['ms_landmark']:.2f}, "
        f"landmarks={'21 points' if rs_clean['landmarks'] else 'none'}"
    )
    if mp_clean is not None and rs_clean["landmarks"] is not None:
        compare_landmarks(mp_clean, rs_clean["landmarks"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
