param([Parameter(Mandatory=$true)][string]$Exe)
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class K {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetActiveWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static void Force(IntPtr h) {
        uint pid;
        uint fg = GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        uint cur = GetCurrentThreadId();
        AttachThreadInput(cur, fg, true);
        SetForegroundWindow(h); BringWindowToTop(h); SetActiveWindow(h);
        AttachThreadInput(cur, fg, false);
    }
}
"@
$proc = Start-Process -FilePath $Exe -PassThru
for ($i=0; $i -lt 40; $i++) { $proc.Refresh(); if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep -Seconds 2
[K]::Force($proc.MainWindowHandle)
Start-Sleep -Milliseconds 300
$keys = New-Object -ComObject WScript.Shell
for ($i=0; $i -lt 3; $i++) {
  $keys.SendKeys("{TAB}")
  Start-Sleep -Milliseconds 120
  $keys.SendKeys("{ENTER}")
  Start-Sleep -Milliseconds 200
  $keys.SendKeys("{DOWN}{DOWN}{ENTER}")
  Start-Sleep -Milliseconds 300
}
[void][K]::PostMessage($proc.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
Start-Sleep -Seconds 3
$cfg = Join-Path $env:APPDATA "MicForge\config.toml"
$theme = (Select-String -Path $cfg -Pattern '^theme = (\d+)' | Select-Object -First 1).Matches[0].Groups[1].Value
"THEME_AFTER_KEYBOARD=$theme"
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
