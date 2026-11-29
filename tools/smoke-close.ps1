param(
    [string]$Exe = ""
)

$ErrorActionPreference = "Stop"

if (-not $Exe) {
    $candidates = @(
        "C:\mfbuild\target\release\micforge.exe",
        "C:\mfbuild\target\debug\micforge.exe",
        "$PSScriptRoot\..\dist\Auditoria-GNU\MicForge.exe"
    )
    $Exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}

if (-not $Exe -or -not (Test-Path $Exe)) {
    Write-Error "No se encontró el ejecutable de MicForge. Pasa -Exe <ruta>."
    exit 1
}

$crashLog = Join-Path $env:APPDATA "MicForge\logs\crash.log"
$micLog = Join-Path $env:APPDATA "MicForge\micforge.log"

function Assert-CleanClose([string]$label, [scriptblock]$closeAction) {
    $start = Get-Date
    $prevCrashTime = if (Test-Path $crashLog) { (Get-Item $crashLog).LastWriteTime } else { [datetime]::MinValue }

    Write-Host "[$label] Iniciando $Exe..."
    $proc = Start-Process -FilePath $Exe -PassThru
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 200
        $proc.Refresh()
        if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
            $ready = $true
            break
        }
        if ($proc.HasExited) {
            throw "[$label] El proceso terminó prematuramente con código $($proc.ExitCode)."
        }
    }
    if (-not $ready) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        throw "[$label] La ventana principal no apareció en 6 s."
    }

    & $closeAction $proc

    $exited = $proc.WaitForExit(3000)
    if (-not $exited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        throw "[$label] FALLO: micforge.exe sigue vivo tras 3 segundos."
    }

    $stillAlive = Get-Process -Name "micforge" -ErrorAction SilentlyContinue | Where-Object { $_.Id -eq $proc.Id }
    if ($stillAlive) {
        throw "[$label] FALLO: proceso $($proc.Id) sigue presente."
    }

    if (Test-Path $crashLog) {
        $newCrashTime = (Get-Item $crashLog).LastWriteTime
        if ($newCrashTime -gt $start -and $newCrashTime -gt $prevCrashTime) {
            throw "[$label] FALLO: se generó o actualizó $crashLog después del inicio."
        }
    }
    Write-Host "[$label] OK: cerró limpio en menos de 3 s sin crash.log."
}

# 1) Cierre por X (CloseMainWindow envía WM_CLOSE equivalente a pulsar X)
Assert-CleanClose "Cierre-X" {
    param($p)
    [void]$p.CloseMainWindow()
}

# 2) Cierre enviando WM_COMMAND / Alt+F4 con foco en ventana
Assert-CleanClose "Cierre-AltF4" {
    param($p)
    Add-Type -AssemblyName System.Windows.Forms
    $wshell = New-Object -ComObject WScript.Shell
    [void]$wshell.AppActivate($p.Id)
    Start-Sleep -Milliseconds 150
    [System.Windows.Forms.SendKeys]::SendWait("%{F4}")
}

Write-Host "Últimas líneas de ${micLog}:"
if (Test-Path $micLog) {
    Get-Content $micLog -Tail 20
}
