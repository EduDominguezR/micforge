param([Parameter(Mandatory = $true)][string]$Exe)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class V {
    [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MI mi; }
    [DllImport("user32.dll")] public static extern uint SendInput(uint n, INPUT[] p, int cb);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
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
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 3
for ($wait = 0; $wait -lt 40; $wait++) {
    $proc.Refresh()
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 250
}
if ($proc.HasExited) { throw "App exited" }
[void][V]::ShowWindow($proc.MainWindowHandle, 9)
[void][V]::SetWindowPos($proc.MainWindowHandle, [IntPtr](-1), 0, 0, 0, 0, 0x0001 -bor 0x0002)
[void][V]::SetForegroundWindow($proc.MainWindowHandle)
Start-Sleep -Milliseconds 400
$r = New-Object V+RECT
[void][V]::GetWindowRect($proc.MainWindowHandle, [ref]$r)
# Tema -> tercera fila (GAMER)
[V]::Click($r.Left + 780, $r.Top + 85)
Start-Sleep -Milliseconds 200
[V]::Click($r.Left + 810, $r.Top + 182)
Start-Sleep -Seconds 2
[void][V]::PostMessage($proc.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
Start-Sleep -Seconds 3
$cfg = Join-Path $env:APPDATA "MicForge\config.toml"
$theme = (Select-String -Path $cfg -Pattern '^theme = (\d+)' | Select-Object -First 1).Matches[0].Groups[1].Value
$alive = -not $proc.HasExited
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
[pscustomobject]@{ ThemeGuardado = $theme; VivaAntesDeCerrar = $alive; CrashLog = (Test-Path (Join-Path $env:APPDATA "MicForge\logs\crash.log")) } | Format-List
