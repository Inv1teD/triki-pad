$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Set-Location $root
cargo build --release --target x86_64-pc-windows-msvc -p triki-pad
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$out = Join-Path $root "dist\Triki Pad"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $target "x86_64-pc-windows-msvc\release\triki-pad.exe") (Join-Path $out "Triki Pad.exe") -Force
Write-Host "Done: $out\Triki Pad.exe"
