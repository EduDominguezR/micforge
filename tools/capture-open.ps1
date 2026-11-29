param([Parameter(Mandatory = $true)][string]$Exe, [string]$Out = "C:\mfbuild\Capturas\open-debug.png", [int]$ClickX = 803, [int]$ClickY = 97, [int]$Click2X = -1, [int]$Click2Y = -1)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class C {
    [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MI mi; }
    [DllImport("user32.dll")] public static extern uint SendInput(uint n, INPUT[] p, int cb);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetActiveWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    public struct RECT { public int Left, Top, Right, Bottom; }
    public static void Force(IntPtr h) {
        uint pid;
        uint fg = GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        uint cur = GetCurrentThreadId();
        AttachThreadInput(cur, fg, true);
        SetForegroundWindow(h);
        BringWindowToTop(h);
        SetActiveWindow(h);
        AttachThreadInput(cur, fg, false);
    }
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
for ($i = 0; $i -lt 40; $i++) {
    $proc.Refresh()
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 250
}
Start-Sleep -Seconds 2
[C]::Force($proc.MainWindowHandle)
Start-Sleep -Milliseconds 400
$sb1 = New-Object System.Text.StringBuilder 256
[void][C]::GetWindowText([C]::GetForegroundWindow(), $sb1, 256)
$r = New-Object C+RECT
[void][C]::GetWindowRect($proc.MainWindowHandle, [ref]$r)
[C]::Click($r.Left + $ClickX, $r.Top + $ClickY)
Start-Sleep -Milliseconds 400
if ($Click2X -ge 0) {
    [C]::Click($r.Left + $Click2X, $r.Top + $Click2Y)
    Start-Sleep -Milliseconds 400
}
$sb2 = New-Object System.Text.StringBuilder 256
[void][C]::GetWindowText([C]::GetForegroundWindow(), $sb2, 256)
$bmp = New-Object System.Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Left, $r.Top, 0, 0, $bmp.Size)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
[void][C]::PostMessage($proc.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
Start-Sleep -Seconds 2
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
"FG_BEFORE=$($sb1.ToString()) FG_AFTER=$($sb2.ToString()) RECT=$($r.Left),$($r.Top) CAPTURED=$Out"
