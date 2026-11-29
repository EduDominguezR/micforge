from pathlib import Path
p = Path(r"C:\mfbuild\tools\verify-pick.ps1")
t = p.read_text(encoding="utf-8")
t = t.replace("[V]::Click($r.Left + 655, $r.Top + 38)", "[V]::Click($r.Left + 780, $r.Top + 85)")
t = t.replace("[V]::Click($r.Left + 685, $r.Top + 152)", "[V]::Click($r.Left + 810, $r.Top + 182)")
p.write_text(t, encoding="utf-8")
print("coords ok")
