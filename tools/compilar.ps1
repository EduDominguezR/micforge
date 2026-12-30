$ErrorActionPreference = "Stop"
$src = Split-Path -Parent $PSScriptRoot
$mirror = 'C:\mfbuild\work'
$targetDir = 'C:\mfbuild\target'

robocopy $src $mirror /MIR /XD target .git dist Capturas /XF config.toml 'medicion-*.csv' /NFL /NDL /NJH /NJS | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy fallo con codigo $LASTEXITCODE" }
# La exclusión por nombre también alcanza la configuración versionada de Cargo.
Copy-Item -LiteralPath (Join-Path $src '.cargo\config.toml') -Destination (Join-Path $mirror '.cargo\config.toml') -Force

$env:CARGO_TARGET_DIR = $targetDir
$env:CARGO_INCREMENTAL = '0'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
Push-Location $mirror
try {
    cargo +stable-x86_64-pc-windows-gnu build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release fallo ($LASTEXITCODE)" }
} finally {
    Pop-Location
}
Write-Host "Compilado en $targetDir\release\micforge.exe"
