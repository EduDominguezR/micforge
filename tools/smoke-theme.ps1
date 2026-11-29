param([Parameter(Mandatory = $true)][string]$Exe)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinSmoke {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

[void][WinSmoke]::SetProcessDpiAwarenessContext([IntPtr](-4))
$log = Join-Path $env:APPDATA 'MicForge\logs\crash.log'
$started = [DateTime]::UtcNow
$process = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 5
if ($process.HasExited) { throw "La aplicación se cerró al abrir (código $($process.ExitCode))" }

$process.Refresh()
$handle = $process.MainWindowHandle
if ($handle -eq [IntPtr]::Zero) { throw "La aplicación no mostró ninguna ventana" }
[void][WinSmoke]::SetForegroundWindow($handle)
Start-Sleep -Milliseconds 500

$rect = New-Object WinSmoke+RECT
[void][WinSmoke]::GetWindowRect($handle, [ref]$rect)
$keys = New-Object -ComObject WScript.Shell
$x = $rect.Left + 490
$y = $rect.Top + 38

foreach ($move in @("DOWN", "DOWN", "UP")) {
    [void][WinSmoke]::SetCursorPos($x, $y)
    [WinSmoke]::mouse_event(0x02, 0, 0, 0, [UIntPtr]::Zero)
    [WinSmoke]::mouse_event(0x04, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    $keys.SendKeys(" ")
    Start-Sleep -Milliseconds 250
    $keys.SendKeys("{$move}")
    Start-Sleep -Milliseconds 250
    $keys.SendKeys("{ENTER}")
    Start-Sleep -Milliseconds 700
    $process.Refresh()
    if ($process.HasExited) { throw "La aplicación se cerró al elegir tema (código $($process.ExitCode))" }
    $crash = Get-Item -LiteralPath $log -ErrorAction SilentlyContinue
    if ($crash -and $crash.LastWriteTimeUtc -ge $started) { throw "MicForge generó $log al elegir tema" }
    Write-Host "Tema $move aplicado; el proceso sigue activo"
}

Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
Write-Host "P0 OK: ningún cierre ni registro de panic"
