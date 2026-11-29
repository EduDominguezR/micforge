from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\theme.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    in property <length> radius: 18px;\n", """    in property <length> radius: 18px;
    in property <length> radius-s: 8px;
    in property <length> radius-m: 14px;
    in property <length> radius-l: 22px;
    in property <length> space-1: 4px;
    in property <length> space-2: 8px;
    in property <length> space-3: 12px;
    in property <length> space-4: 16px;
    in property <length> space-6: 24px;
""", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\controls.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    min-height: root.compact ? 26px : 32px;", "    min-height: root.compact ? 30px : 36px;", 1)
t = t.replace("    border-radius: Theme.cut ? (Theme.gamer ? 3px : 0px) : 17px;",
              "    border-radius: Theme.cut ? (Theme.gamer ? Theme.radius-s : 0px) : Theme.radius-m;", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("        padding: 10px;\n        spacing: 8px;\n", "        padding: 14px;\n        spacing: Theme.space-2;\n", 1)
t = t.replace("            border-radius: Theme.cut ? (Theme.gamer ? 4px : 0px) : 26px;",
              "            border-radius: Theme.cut ? (Theme.gamer ? Theme.radius-s : 0px) : Theme.radius-m;", 1)
t = t.replace('        border-radius: Theme.radius;\n', '        border-radius: Theme.radius-l;\n', 1)
p.write_text(t, encoding="utf-8")
print("tokens ok")
