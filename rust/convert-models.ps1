# Download the MediaPipe hand model and convert it (TFLite) to ONNX for the Rust build.
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File rust\convert-models.ps1
# Output: rust\models\hand_detector.onnx and rust\models\hand_landmarks.onnx (git-ignored).
# Also keeps rust\models\hand_landmarker.task, which rust\compare.py uses.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$modelUrl = 'https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task'
$task = 'rust/models/hand_landmarker.task'
New-Item -ItemType Directory -Force rust/models | Out-Null
if (-not (Test-Path $task)) {
    Invoke-WebRequest -Uri $modelUrl -OutFile $task
}

# The .task file is a zip that holds the two .tflite models.
$work = Join-Path $env:TEMP 'gesture-scroll-onnx'
New-Item -ItemType Directory -Force $work | Out-Null
uv run --no-project python -I -c "import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])" $task $work

$conv = @('run', '--no-project', '--python', '3.12', '--with', 'tf2onnx', '--with', 'tensorflow-cpu', '--with', 'numpy<2', 'python', '-I', '-m', 'tf2onnx.convert', '--opset', '17')
uv @conv --tflite "$work/hand_detector.tflite" --output rust/models/hand_detector.onnx
uv @conv --tflite "$work/hand_landmarks_detector.tflite" --output rust/models/hand_landmarks.onnx
Get-ChildItem rust/models | Select-Object Name, Length
