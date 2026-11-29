from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
old = """        Rectangle {
            visible: !Theme.cut;
            width: 100%; height: 100%;
            background: Theme.menu-bg;
            border-width: 1px;
            border-color: Theme.line;
        }
        Path {
            visible: Theme.cut;
"""
new = """        background: Theme.menu-bg;
        border-width: 1px;
        border-color: Theme.cut ? Theme.accent : Theme.line;
        Path {
            visible: Theme.cut;
            opacity: 0.01;
"""
assert old in t
p.write_text(t.replace(old, new, 1), encoding="utf-8")
print("overlay3 ok")
