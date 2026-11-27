# gesture-scroll (Rust port)

The gesture-scroll app: thumbs-up wake, sleep, finger-count mode select, SCROLL, ARROWS
and NAVIGATE. It started as a port of a Python app (removed from the repository; the design
notes are in [docs/plans/](../docs/plans/)).

Hand tracking re-implements MediaPipe's pipeline with ONNX Runtime (`ort`, statically
linked): palm detection, rotated ROI, the 21-point landmark model, and ROI tracking
between frames. The design is in [PLAN-port.md](../docs/plans/PLAN-port.md).

## Build

From the project root, convert the MediaPipe models to ONNX once. The result goes to
`rust/models/`, which git ignores:

```powershell
powershell -ExecutionPolicy Bypass -File rust\convert-models.ps1
```

Then, in `rust/`:

```powershell
cargo test --release
```

```powershell
cargo clippy --release -- -D warnings
```

```powershell
cargo build --release
```

## Run

```
gesture-scroll [--config <path>] [--models-dir <path>] [--verbose] [--image <path>]
```

- With no flags, the app reads `config.json` and `models/` next to the exe and opens the webcam.
- `--image <path>` runs tracking on one image and prints the landmarks as JSON.
  A folder path runs every image in name order as one video and prints one JSON line per image.

The gestures and `config.json` keys are described in the main [README](../README.md).

## Behavior notes

- **Landmark smoothing.** A One Euro filter smooths the 21 landmarks before gesture logic
  and drawing. Keys: `landmark_min_cutoff` (default `0.5`, lower is smoother) and
  `landmark_beta` (default `10.0`, higher follows fast moves with less lag).
- **NAVIGATE grip.** NAVIGATE uses the same grip as ARROWS: thumb on the index or middle
  fingertip, or all five fingertips together. Hold, drag, and release. Only the horizontal
  part of the drag counts: left is Back, right is Forward.
- **NAVIGATE Esc.** Hold up index and middle fingers with the tips touching, then spread
  them into a V. Esc is pressed once per touch. Ring and pinky must stay folded.
  Keys: `esc_touch_ratio` (`0.30`), `esc_spread_ratio` (`0.55`), `esc_window_s` (`1.5`).
- **Fist misreads.** In a dark room the model sometimes reads a fist as 1-4 fingers for a
  frame or two. While a fist hold (exit or sleep) is running, a non-fist frame is ignored
  if a fist was seen at most `fist_grace_s` ago (default `0.2`). Only a real fist frame
  completes the hold.

## Package

From the project root:

```powershell
powershell -ExecutionPolicy Bypass -File rust\build-release.ps1
```

The script writes `build\gesture-scroll-rust-windows-x64.zip`. The zip holds the exe,
the two ONNX models, `config.json` and `README.txt`.

## Measured (2026-11-28, same laptop)

| | Old Python build (removed) | Rust build |
|---|---|---|
| Release zip | 139 MB | 15.6 MB |
| Unpacked folder | 345 MB | 38 MB |
| Memory while running | 165 MB | 81 MB |
| Palm detection | n/a | about 7 ms |
| Landmark model | about 9.5 ms (both steps) | about 4.6 ms |
| Tests | 138 (pytest) | 64 (`cargo test`) |

Landmark error against MediaPipe Python on the same image: mean 0.013, max 0.046
(normalized image units). To check, run this from the repository root (it uses `rust/models/hand_landmarker.task` from `convert-models.ps1`):

```powershell
uv run --no-project --python 3.12 --with mediapipe --with opencv-python python rust/compare.py
```
