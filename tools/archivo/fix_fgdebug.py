from pathlib import Path
p = Path(r"C:\mfbuild\tools\capture-open.ps1")
t = p.read_text(encoding="utf-8")
t = t.replace('"CAPTURED=$Out"', '''$sb = New-Object System.Text.StringBuilder 256
[void][C]::GetWindowText([C]::GetForegroundWindow(), $sb, 256)
"FOREGROUND=$($sb.ToString()) CAPTURED=$Out"''')
p.write_text(t, encoding="utf-8")
print("ok")
