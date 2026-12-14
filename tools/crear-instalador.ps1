param(
    [string]$Version = "0.1.0",
    [switch]$ForceBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$exe = Join-Path $root 'dist\MicForge.exe'
if ($ForceBuild -or -not (Test-Path $exe)) {
    Write-Host 'Compilando dist\MicForge.exe…'
    & (Join-Path $PSScriptRoot 'compilar.ps1')
    if ($LASTEXITCODE -ne 0) { throw "compilar.ps1 falló ($LASTEXITCODE)" }
}

function Find-Iscc {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}

$iscc = Find-Iscc
if ($iscc) {
    Write-Host "Inno Setup: $iscc"
    & $iscc "/DAppVersion=$Version" (Join-Path $root 'installer\MicForge.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC falló ($LASTEXITCODE)" }
    Get-ChildItem (Join-Path $root 'dist') -Filter 'MicForge-Setup-*.exe' |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1 |
        ForEach-Object { Write-Host "Instalador: $($_.FullName) ($($_.Length) B)" }
    return
}

$zip = Join-Path $root 'dist\MicForge-portable.zip'
if (Test-Path $zip) { Remove-Item $zip }
$stage = Join-Path $env:TEMP "micforge-portable-$PID"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item $exe $stage
Copy-Item (Join-Path $root 'assets') $stage -Recurse
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal
Remove-Item $stage -Recurse -Force
Write-Host "Inno Setup 6 no está instalado; se generó el ZIP portable: $zip"
Write-Host 'Para crear el instalador: descarga Inno Setup 6 desde https://jrsoftware.org/isdl.php'
Write-Host 'e instálalo; luego repite tools\crear-instalador.ps1.'
