from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\cyber-deck.slint")
t = p.read_text(encoding="utf-8")
start = t.index("        CutPanel {\n            min-height: 88px;")
end = t.index("        Rectangle {\n            height: 33px;", start)
t = t[:start] + t[end:]
t = t.replace("    callback switch-style();\n", "").replace("    callback test-warning();\n", "")
t = t.replace("    min-height: root.width >= 900px ? 520px : 470px;", "    min-height: root.width >= 900px ? 470px : 430px;", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("                    switch-style => { root.variant-changed(1 - root.variant-index); }\n", "")
t = t.replace("                    test-warning => { root.test-cyber(); }\n", "")
anchor = """                                StudioButton { compact: true; text: "Medir RAM"; clicked => { root.measure(); } }
"""
addition = """                                if root.theme-index == 1: StudioButton {
                                    compact: true; text: "TEST CYBER";
                                    clicked => { root.test-cyber(); }
                                }
""" + anchor
assert anchor in t
t = t.replace(anchor, addition, 1)
p.write_text(t, encoding="utf-8")
print("cyberheader ok")
