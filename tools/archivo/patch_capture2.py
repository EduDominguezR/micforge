from pathlib import Path
p = Path(r"C:\mfbuild\tools\capture-open.ps1")
t = p.read_text(encoding="utf-8")
t = t.replace("[int]$ClickY = 97)", "[int]$ClickY = 97, [int]$Click2X = -1, [int]$Click2Y = -1)")
t = t.replace("[C]::Click($r.Left + $ClickX, $r.Top + $ClickY)\nStart-Sleep -Milliseconds 400",
              "[C]::Click($r.Left + $ClickX, $r.Top + $ClickY)\nStart-Sleep -Milliseconds 400\nif ($Click2X -ge 0) {\n    [C]::Click($r.Left + $Click2X, $r.Top + $Click2Y)\n    Start-Sleep -Milliseconds 400\n}")
p.write_text(t, encoding="utf-8")
print("ok")
