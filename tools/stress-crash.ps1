param([Parameter(Mandatory = $true)][string]$Exe)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class StressGui {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

[void][StressGui]::SetProcessDpiAwarenessContext([IntPtr](-4))
$log = Join-Path $env:APPDATA 'MicForge\logs\crash.log'
$started = [DateTime]::UtcNow
$process = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 3
$process.Refresh()
$handle = $process.MainWindowHandle
if ($process.HasExited -or $handle -eq [IntPtr]::Zero) { throw "No se pudo abrir la ventana" }
[void][StressGui]::SetForegroundWindow($handle)
$rect = New-Object StressGui+RECT
[void][StressGui]::GetWindowRect($handle, [ref]$rect)
$keys = New-Object -ComObject WScript.Shell
$left = $rect.Left; $top = $rect.Top

function Click([int]$x, [int]$y) {
    [void][StressGui]::SetCursorPos($x, $y)
    [StressGui]::mouse_event(0x02, 0, 0, 0, [UIntPtr]::Zero)
    [StressGui]::mouse_event(0x04, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 90
}
function Assert-Alive([string]$where) {
    $process.Refresh()
    if ($process.HasExited) { throw "Cierre en $where (código $($process.ExitCode))" }
    $crash = Get-Item -LiteralPath $log -ErrorAction SilentlyContinue
    if ($crash -and $crash.LastWriteTimeUtc -ge $started) {
        $lines = Get-Content $log -TotalCount 2
        throw "CRASH en $where : $($lines[0]) | $($lines[1])"
    }
}

$theme = 0; $variant = 0; $accent = 0
foreach ($method in @("raton", "teclado")) {
    for ($step = 0; $step -lt 30; $step++) {
        $target = $step % 3
        if ($method -eq "raton") {
            Click ($left + 490) ($top + 38)
            Click ($left + 490) ($top + 70 + 30 * $target)
        } else {
            Click ($left + 490) ($top + 38)
            $keys.SendKeys(" ")
            Start-Sleep -Milliseconds 80
            $down = ($target - $theme + 3) % 3
            for ($i = 0; $i -lt $down; $i++) { $keys.SendKeys("{DOWN}"); Start-Sleep -Milliseconds 60 }
            $keys.SendKeys("{ENTER}")
        }
        $theme = $target
        Start-Sleep -Milliseconds 250
        Assert-Alive "$method tema $step"

        if ($theme -eq 0) {
            $vTarget = $step % 2
            if ($method -eq "raton") {
                Click ($left + (625 + 125 * $vTarget)) ($top + 38)
            } else {
                Click ($left + 625) ($top + 38)
                if ($vTarget -ne $variant) { $keys.SendKeys("{RIGHT}") }
            }
            $variant = $vTarget
            Start-Sleep -Milliseconds 200
            Assert-Alive "$method variante $step"

            $aTarget = $step % 3
            if ($method -eq "raton") {
                Click ($left + 890) ($top + 38)
                Click ($left + 890) ($top + 70 + 30 * $aTarget)
            } else {
                Click ($left + 890) ($top + 38)
                $keys.SendKeys(" ")
                Start-Sleep -Milliseconds 80
                $down = ($aTarget - $accent + 3) % 3
                for ($i = 0; $i -lt $down; $i++) { $keys.SendKeys("{DOWN}"); Start-Sleep -Milliseconds 60 }
                $keys.SendKeys("{ENTER}")
            }
            $accent = $aTarget
            Start-Sleep -Milliseconds 200
            Assert-Alive "$method acento $step"
        } else {
            $vTarget = $step % 2
            if ($method -eq "raton") {
                Click ($left + 875) ($top + 38)
                Click ($left + 875) ($top + 70 + 30 * $vTarget)
            } else {
                Click ($left + 875) ($top + 38)
                $keys.SendKeys(" ")
                Start-Sleep -Milliseconds 80
                $down = ($vTarget - $variant + 2) % 2
                for ($i = 0; $i -lt $down; $i++) { $keys.SendKeys("{DOWN}"); Start-Sleep -Milliseconds 60 }
                $keys.SendKeys("{ENTER}")
            }
            $variant = $vTarget
            Start-Sleep -Milliseconds 200
            Assert-Alive "$method variante $step"
        }
    }
    Write-Host "$method : 30变化 completados"
}
Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
Write-Host "CRASH TEMA: sin registros nuevos en $log"

