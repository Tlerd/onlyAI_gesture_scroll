# Build a portable Windows folder + zip of the Python gesture-scroll (old build).
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File python\packaging\build.ps1
# Output: build\dist\gesture-scroll\gesture-scroll.exe and build\gesture-scroll-windows-x64.zip
$ErrorActionPreference = 'Stop'
$pythonDir = Split-Path $PSScriptRoot -Parent
$repoRoot = Split-Path $pythonDir -Parent
Set-Location $repoRoot

# The model ships inside the zip, so the exe works offline on first run.
uv run --project python python -c "from pathlib import Path; from gesture_scroll.model_loader import ensure_model; ensure_model(Path('models/hand_landmarker.task'))"

uv run --project python --with pyinstaller pyinstaller --noconfirm --clean `
    --name gesture-scroll `
    --console `
    --collect-all mediapipe `
    --paths python/src `
    --distpath build/dist --workpath build/work --specpath build `
    python/packaging/run_gesture_scroll.py

$out = 'build/dist/gesture-scroll'
New-Item -ItemType Directory -Force "$out/models" | Out-Null
Copy-Item config.json "$out/config.json" -Force
Copy-Item models/hand_landmarker.task "$out/models/hand_landmarker.task" -Force
Copy-Item docs/README-windows.txt "$out/README.txt" -Force

$zip = 'build/gesture-scroll-windows-x64.zip'
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $out -DestinationPath $zip
Get-Item $zip | Select-Object FullName, Length
