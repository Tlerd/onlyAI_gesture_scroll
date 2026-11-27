# Convert the MediaPipe hand models (TFLite) to ONNX for the Rust build.
# Run from the project root:  powershell -ExecutionPolicy Bypass -File rust\convert-models.ps1
# Output: rust\models\hand_detector.onnx and rust\models\hand_landmarks.onnx (git-ignored).
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

# Download models/hand_landmarker.task if it is missing, then unpack its two .tflite files.
uv run --project python python -c "from pathlib import Path; from gesture_scroll.model_loader import ensure_model; ensure_model(Path('models/hand_landmarker.task'))"
$work = Join-Path $env:TEMP 'gesture-scroll-onnx'
New-Item -ItemType Directory -Force $work | Out-Null
uv run --project python python -c "import sys, zipfile; zipfile.ZipFile('models/hand_landmarker.task').extractall(sys.argv[1])" $work

New-Item -ItemType Directory -Force rust/models | Out-Null
$conv = @('run', '--no-project', '--python', '3.12', '--with', 'tf2onnx', '--with', 'tensorflow-cpu', '--with', 'numpy<2', 'python', '-I', '-m', 'tf2onnx.convert', '--opset', '17')
uv @conv --tflite "$work/hand_detector.tflite" --output rust/models/hand_detector.onnx
uv @conv --tflite "$work/hand_landmarks_detector.tflite" --output rust/models/hand_landmarks.onnx
Get-ChildItem rust/models | Select-Object Name, Length
