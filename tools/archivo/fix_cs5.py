from pathlib import Path
p = Path(r"C:\mfbuild\tools\capture-open.ps1")
t = p.read_text(encoding="utf-8")
t = t.replace("        uint fg = GetWindowThreadProcessId(GetForegroundWindow(), out uint pid);",
              "        uint pid;\n        uint fg = GetWindowThreadProcessId(GetForegroundWindow(), out pid);")
p.write_text(t, encoding="utf-8")
print("ok")
