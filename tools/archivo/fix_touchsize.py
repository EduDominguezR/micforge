from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\select.slint")
t = p.read_text(encoding="utf-8")
old = """    focus := FocusScope {
        enabled: root.enabled;
"""
new = """    focus := FocusScope {
        width: 100%;
        height: 100%;
        enabled: root.enabled;
"""
assert old in t
t = t.replace(old, new, 1)
old2 = """        pointer := TouchArea {
            enabled: root.enabled && root.model.length > 0;
"""
new2 = """        pointer := TouchArea {
            width: 100%;
            height: 100%;
            enabled: root.enabled && root.model.length > 0;
"""
assert old2 in t
t = t.replace(old2, new2, 1)
p.write_text(t, encoding="utf-8")
print("touchsize ok")
