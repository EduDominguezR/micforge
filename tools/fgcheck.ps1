Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FG {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
}
"@
$b = New-Object System.Text.StringBuilder 256
[void][FG]::GetWindowText([FG]::GetForegroundWindow(), $b, 256)
"FOREGROUND=$($b.ToString())"
