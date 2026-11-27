# Build a portable Windows folder + zip of gesture-scroll.
# Run from the project root:  powershell -ExecutionPolicy Bypass -File packaging\build.ps1
# Output: build\dist\gesture-scroll\gesture-scroll.exe and build\gesture-scroll-windows-x64.zip
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

# The model ships inside the zip, so the exe works offline on first run.
uv run python -c "from pathlib import Path; from gesture_scroll.model_loader import ensure_model; ensure_model(Path('models/hand_landmarker.task'))"

uv run --with pyinstaller pyinstaller --noconfirm --clean `
    --name gesture-scroll `
    --console `
    --collect-all mediapipe `
    --paths src `
    --distpath build/dist --workpath build/work --specpath build `
    packaging/run_gesture_scroll.py

$out = 'build/dist/gesture-scroll'
New-Item -ItemType Directory -Force "$out/models" | Out-Null
Copy-Item config.json "$out/config.json" -Force
Copy-Item models/hand_landmarker.task "$out/models/hand_landmarker.task" -Force
Copy-Item packaging/README-windows.txt "$out/README.txt" -Force

$zip = 'build/gesture-scroll-windows-x64.zip'
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $out -DestinationPath $zip
Get-Item $zip | Select-Object FullName, Length
