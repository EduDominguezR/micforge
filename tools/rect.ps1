param([Parameter(Mandatory=$true)][string]$Exe)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class RR {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
$proc = Start-Process -FilePath $Exe -PassThru
for ($i=0; $i -lt 40; $i++) { $proc.Refresh(); if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep -Seconds 2
$r = New-Object RR+RECT
[void][RR]::GetWindowRect($proc.MainWindowHandle, [ref]$r)
"RECT $($r.Left) $($r.Top) $($r.Right) $($r.Bottom)"
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
