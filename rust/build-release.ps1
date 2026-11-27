# Build a portable Windows folder + zip of the Rust gesture-scroll binary.
# Run from the project root:  powershell -ExecutionPolicy Bypass -File rust\build-release.ps1
# Output: build\rust-dist\gesture-scroll\gesture-scroll.exe and build\gesture-scroll-rust-windows-x64.zip
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path $PSScriptRoot -Parent
Set-Location $PSScriptRoot

cargo test --release
if ($LASTEXITCODE -ne 0) { throw "cargo test --release failed with exit code $LASTEXITCODE" }

cargo clippy --release -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "cargo clippy --release -- -D warnings failed with exit code $LASTEXITCODE" }

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }

Set-Location $repoRoot

$out = Join-Path $repoRoot 'build\rust-dist\gesture-scroll'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $out 'models') | Out-Null

Copy-Item 'rust\target\release\gesture-scroll.exe' (Join-Path $out 'gesture-scroll.exe') -Force
Get-ChildItem 'rust\target\release\onnxruntime*.dll' -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $out $_.Name) -Force
}
Copy-Item 'rust\models\hand_detector.onnx' (Join-Path $out 'models\hand_detector.onnx') -Force
Copy-Item 'rust\models\hand_landmarks.onnx' (Join-Path $out 'models\hand_landmarks.onnx') -Force
Copy-Item 'config.json' (Join-Path $out 'config.json') -Force
Copy-Item 'packaging\README-windows.txt' (Join-Path $out 'README.txt') -Force

# Verify the staged executable runs without DirectML.dll beside it (using --image smoke check).
$stagedExe = Join-Path $out 'gesture-scroll.exe'
$testImg = Join-Path $repoRoot 'rust\testdata\hand_pinch.png'
if (Test-Path $testImg) {
    $null = & $stagedExe --image $testImg
    if ($LASTEXITCODE -ne 0) { throw "Staged executable failed --image verification without DirectML.dll" }
}

$zip = Join-Path $repoRoot 'build\gesture-scroll-rust-windows-x64.zip'
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $out -DestinationPath $zip
Get-Item $zip | Select-Object FullName, Length
