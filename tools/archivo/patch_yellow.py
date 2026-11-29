from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
old = """        colorize: root.solid ? root.tint : root.tint.with-alpha(0.25);
        image-fit: fill;
    }
    caption := Text {
"""
new = """        colorize: root.solid ? root.tint : root.tint.with-alpha(0.18);
        image-fit: fill;
    }
    Path {
        width: 100%; height: 100%;
        viewbox-width: 100; viewbox-height: 100;
        fill: root.solid ? root.tint : root.tint.with-alpha(0.15);
        stroke: root.tint;
        stroke-width: 1.25px;
        MoveTo { x: 7; y: 0.6; }
        LineTo { x: 100; y: 0.6; }
        LineTo { x: 100; y: 93; }
        LineTo { x: 93; y: 99.4; }
        LineTo { x: 0.6; y: 99.4; }
        LineTo { x: 0.6; y: 7; }
        Close {}
    }
    caption := Text {
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\controls.slint")
t = p.read_text(encoding="utf-8")
old = """    border-color: !root.enabled ? Theme.line.with-alpha(0.45)
        : keys.has-focus || root.primary ? Theme.accent
        : action.has-hover ? Theme.accent.with-alpha(0.62) : Theme.line;
"""
new = """    border-color: !root.enabled ? Theme.line.with-alpha(0.45)
        : Theme.cut ? Theme.accent.with-alpha(0.7)
        : keys.has-focus || root.primary ? Theme.accent
        : action.has-hover ? Theme.accent.with-alpha(0.62) : Theme.line;
"""
assert old in t
t = t.replace(old, new, 1)
t = t.replace(
    "        : Theme.cut ? Theme.panel.mix(Theme.accent, action.pressed ? 0.34 : action.has-hover ? 0.16 : 0.03)",
    "        : Theme.cut ? Theme.panel.mix(Theme.accent, action.pressed ? 0.38 : action.has-hover ? 0.22 : 0.12)", 1)
t = t.replace("        border-color: Theme.accent;\n        border-radius: root.border-radius;",
              "        border-color: Theme.cut ? Theme.secondary : Theme.accent;\n        border-radius: root.border-radius;", 1)
p.write_text(t, encoding="utf-8")
print("yellow ok")
