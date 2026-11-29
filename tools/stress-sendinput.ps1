param([Parameter(Mandatory = $true)][string]$Exe, [int]$Vueltas = 30)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Si {
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MOUSEINPUT mi; }
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint n, INPUT[] p, int cb);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    public struct RECT { public int Left, Top, Right, Bottom; }
    public static void Click(int x, int y) {
        SetCursorPos(x, y);
        var p = new INPUT[2];
        p[0].type = 0; p[0].mi.dwFlags = 0x0002;
        p[1].type = 0; p[1].mi.dwFlags = 0x0004;
        SendInput(2, p, Marshal.SizeOf(typeof(INPUT)));
    }
}
"@

$crash = Join-Path $env:APPDATA "MicForge\logs\crash.log"
Remove-Item $crash -ErrorAction SilentlyContinue
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 3
$proc.Refresh()
if ($proc.HasExited -or $proc.MainWindowHandle -eq [IntPtr]::Zero) { throw "No se pudo abrir la ventana" }
[void][Si]::SetForegroundWindow($proc.MainWindowHandle)
$r = New-Object Si+RECT
[void][Si]::GetWindowRect($proc.MainWindowHandle, [ref]$r)

# Selectores de la cabecera: tema, variante, acento (offsets medidos en 960x680).
$points = @(@(455, 38), @(665, 38), @(885, 38))
for ($i = 0; $i -lt $Vueltas; $i++) {
    foreach ($p in $points) {
        [Si]::Click($r.Left + $p[0], $r.Top + $p[1])
        Start-Sleep -Milliseconds 120
    }
    $proc.Refresh()
    if ($proc.HasExited) { throw "Cierre en la vuelta $i" }
    if (Test-Path $crash) { throw "CRASH en la vuelta $i" }
}
Start-Sleep -Seconds 2
$proc.Refresh()
$result = [pscustomobject]@{ Vueltas = $Vueltas; Clics = $Vueltas * 3; Viva = (-not $proc.HasExited); CrashLog = (Test-Path $crash) }
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
$result | Format-List
