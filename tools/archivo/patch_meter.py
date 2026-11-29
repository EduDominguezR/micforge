from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\slider.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("        height: Theme.cut ? 9px : 6px;", "        height: Theme.space-1 + 2px;", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
t = t.replace('"−∞ dBFS"', '"— dBFS"')
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
old = """        HorizontalLayout {
            padding: 4px;
            spacing: 3px;
            for index in 24: Rectangle {
                background: root.level * 24 > index
                    ? (index < 15 ? Theme.secondary : (index < 21 ? Theme.accent : #fcee0a))
                    : Theme.panel;
                border-radius: 1px;
            }
        }
"""
new = old + """        HorizontalLayout {
            y: parent.height - 12px;
            padding-left: 4px; padding-right: 4px;
            for caption in ["-60", "-24", "-12", "0"]: Text {
                horizontal-stretch: 1;
                text: caption;
                font-family: "MicForge Terminal";
                font-size: 9px;
                color: Theme.quiet;
                horizontal-alignment: caption == "0" ? right : caption == "-60" ? left : center;
            }
        }
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("meter ok")
