from pathlib import Path
p = Path(r"C:\mfbuild\tools\capture-open.ps1")
t = p.read_text(encoding="utf-8")
t = t.replace('    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);',
'''    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetActiveWindow(IntPtr h);
    public static void Force(IntPtr h) {
        uint fg = GetWindowThreadProcessId(GetForegroundWindow(), out uint pid);
        uint cur = GetCurrentThreadId();
        AttachThreadInput(cur, fg, true);
        SetForegroundWindow(h);
        BringWindowToTop(h);
        SetActiveWindow(h);
        AttachThreadInput(cur, fg, false);
    }''')
t = t.replace('[void][C]::SetForegroundWindow($proc.MainWindowHandle)',
              '[C]::Force($proc.MainWindowHandle)')
p.write_text(t, encoding="utf-8")
print("force ok")
