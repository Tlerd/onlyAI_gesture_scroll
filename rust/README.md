# gesture-scroll (Rust port)

A Rust port of the Python app's default `"modes"` gesture set: thumbs-up wake, sleep,
finger-count mode select, SCROLL, ARROWS and NAVIGATE. The `"pinch"` and `"classic"`
gesture modes are not ported.

Hand tracking re-implements MediaPipe's pipeline with ONNX Runtime (`ort`, statically
linked): palm detection, rotated ROI, the 21-point landmark model, and ROI tracking
between frames. The design is in [PLAN-port.md](PLAN-port.md).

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

The gestures and `config.json` keys are the same as in the main [README](../README.md).

## Package

From the project root:

```powershell
powershell -ExecutionPolicy Bypass -File rust\build-release.ps1
```

The script writes `build\gesture-scroll-rust-windows-x64.zip`. The zip holds the exe,
the two ONNX models, `config.json` and `README.txt`.

## Measured (2026-11-28, same laptop)

| | Python build | Rust build |
|---|---|---|
| Release zip | 139 MB | 15.6 MB |
| Unpacked folder | 345 MB | 38 MB |
| Memory while running | 165 MB | 81 MB |
| Palm detection | n/a | about 7 ms |
| Landmark model | about 9.5 ms (both steps) | about 4.6 ms |
| Tests | 138 (pytest) | 64 (`cargo test`) |

Landmark error against MediaPipe Python on the same image: mean 0.013, max 0.046
(normalized image units). Run `uv run python rust/compare.py` from the project root to check.
