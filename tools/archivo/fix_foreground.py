from pathlib import Path
for f in [r"C:\mfbuild\tools\verify-pick.ps1", r"C:\mfbuild\tools\capture-open.ps1", r"C:\mfbuild\tools\stress-dropdown.ps1"]:
    p = Path(f)
    t = p.read_text(encoding="utf-8")
    t = t.replace('    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);',
                  '    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);\n'
                  '    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);\n'
                  '    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);')
    cls = "V" if "verify-pick" in f else ("C" if "capture-open" in f else "Si2")
    old = f"[void][{cls}]::SetForegroundWindow($proc.MainWindowHandle)"
    new = (f"[void][{cls}]::ShowWindow($proc.MainWindowHandle, 9)\n"
           f"[void][{cls}]::SetWindowPos($proc.MainWindowHandle, [IntPtr](-1), 0, 0, 0, 0, 0x0001 -bor 0x0002)\n"
           f"[void][{cls}]::SetForegroundWindow($proc.MainWindowHandle)\n"
           "Start-Sleep -Milliseconds 400")
    assert old in t, f
    t = t.replace(old, new, 1)
    p.write_text(t, encoding="utf-8")
    print("fixed", f)
