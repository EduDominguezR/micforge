from pathlib import Path
for f in [r"C:\mfbuild\tools\verify-pick.ps1", r"C:\mfbuild\tools\capture-open.ps1", r"C:\mfbuild\tools\stress-dropdown.ps1"]:
    p = Path(f)
    t = p.read_text(encoding="utf-8")
    old = "$proc.Refresh()\n"
    new = """for ($wait = 0; $wait -lt 40; $wait++) {
    $proc.Refresh()
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 250
}
"""
    assert old in t, f
    t = t.replace(old, new, 1)
    p.write_text(t, encoding="utf-8")
    print("fixed", f)
