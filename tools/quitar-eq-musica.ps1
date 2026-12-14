<#
.SYNOPSIS
  Quita la integración del EQ de música de MicForge con Equalizer APO:
  guarda una copia de config.txt, retira la línea Include de MicForge y
  borra micforge_music.txt (solo si es nuestro).
.PARAMETER ConfigDir
  Carpeta de Equalizer APO. Si se omite, se descubre desde el registro
  (SOFTWARE\EqualizerAPO\ConfigPath) o %ProgramFiles%\EqualizerAPO\config.
.PARAMETER Yes
  No preguntar (lo usa el desinstalador).
#>
param(
    [string]$ConfigDir = "",
    [switch]$Yes
)
$ErrorActionPreference = "Stop"

if (-not $ConfigDir) {
    $reg = Get-ItemProperty -Path "HKLM:\SOFTWARE\EqualizerAPO" -Name ConfigPath -ErrorAction SilentlyContinue
    if ($reg -and $reg.ConfigPath -and (Test-Path (Join-Path $reg.ConfigPath "config.txt"))) {
        $ConfigDir = $reg.ConfigPath
    } elseif (Test-Path "$env:ProgramFiles\EqualizerAPO\config\config.txt") {
        $ConfigDir = "$env:ProgramFiles\EqualizerAPO\config"
    } else {
        throw "No se encontró la carpeta de Equalizer APO."
    }
}

$configPath = Join-Path $ConfigDir "config.txt"
$managed = Join-Path $ConfigDir "micforge_music.txt"
if (-not (Test-Path $configPath)) { throw "No existe $configPath" }

if (Test-Path $managed) {
    $head = Get-Content $managed -TotalCount 1
    if ($head -notlike "# MicForge Music EQ (gestionado por MicForge*") {
        throw "micforge_music.txt no pertenece a MicForge; no se toca."
    }
}

if (-not $Yes) {
    $answer = Read-Host "Se quitará la línea Include de MicForge de $configPath y se borrará micforge_music.txt (se guarda una copia). ¿Continuar? [S/N]"
    if ($answer -notmatch '^[Ss]') { Write-Host "Cancelado."; exit 1 }
}

$bytes = [System.IO.File]::ReadAllBytes($configPath)
$bom = $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
$text = [System.IO.File]::ReadAllText($configPath)
$clean = $text.TrimStart([char]0xFEFF)
$newline = if ($clean.Contains("`r`n")) { "`r`n" } else { "`n" }
$split = @($clean -split "\r\n|\n")
if ($split.Count -gt 1 -and $split[$split.Count - 1] -eq "") {
    $split = $split[0..($split.Count - 2)]
}
$kept = @($split | Where-Object {
    $_ -notmatch '^\s*Include\s*:\s*"?(\.\\)?micforge_music\.txt"?\s*$'
})
$out = ($kept -join $newline) + $newline
if ($clean -notmatch 'micforge_music\.txt' -and -not (Test-Path $managed)) {
    Write-Host "Nada que quitar en $ConfigDir."
    exit 0
}

$backup = Join-Path $ConfigDir "config.txt.micforge.bak"
if (Test-Path $backup) { $backup = Join-Path $ConfigDir "config.txt.micforge-restaurar.bak" }
[System.IO.File]::WriteAllBytes($backup, $bytes)

$encoding = New-Object System.Text.UTF8Encoding($bom)
[System.IO.File]::WriteAllText($configPath, $out, $encoding)
if (Test-Path $managed) { Remove-Item $managed -Force }
Write-Host "Include retirado. Copia previa: $backup"
