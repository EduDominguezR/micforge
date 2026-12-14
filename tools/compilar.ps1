$ErrorActionPreference = "Stop"
$src = (Resolve-Path ".").Path
$mirror = Join-Path $env:TEMP "mfsrc"
$targetDir = Join-Path $env:TEMP "mfbuild\target"

robocopy $src $mirror /MIR /XD target .git dist /NFL /NDL /NJH /NJS | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy fallo con codigo $LASTEXITCODE" }

$env:CARGO_TARGET_DIR = $targetDir
cargo build --release --manifest-path (Join-Path $mirror "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "cargo build --release fallo" }

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
Copy-Item (Join-Path $targetDir "release\micforge.exe") "dist\MicForge.exe" -Force
Write-Host "Compilado en dist\MicForge.exe"
