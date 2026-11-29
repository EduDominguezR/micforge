from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
anchor = "    in property <bool> skew;\n    callback clicked();\n"
add = """    in property <bool> skew;
    in property <int> test-state: -1;
    property <bool> t-hover: pointer.has-hover || root.test-state == 0;
    property <bool> t-pressed: pointer.pressed || root.test-state == 1;
    property <bool> t-focus: action.has-focus || root.test-state == 2;
    property <bool> t-disabled: !root.enabled || root.test-state == 3;
    callback clicked();
"""
assert anchor in t
t = t.replace(anchor, add, 1)
t = t.replace("        colorize: root.solid ? root.tint : root.tint.with-alpha(0.18);",
              "        colorize: root.t-disabled ? Theme.line.with-alpha(0.35)\n            : root.solid ? root.tint : root.tint.with-alpha(root.t-hover ? 0.3 : root.t-pressed ? 0.42 : 0.18);", 1)
t = t.replace("        fill: root.solid ? root.tint : root.tint.with-alpha(0.15);\n        stroke: root.tint;",
              "        fill: root.t-disabled ? Theme.panel.with-alpha(0.4)\n            : root.solid ? root.tint : root.tint.with-alpha(root.t-hover ? 0.22 : root.t-pressed ? 0.38 : 0.15);\n        stroke: root.t-disabled ? Theme.line.with-alpha(0.45) : root.tint;", 1)
t = t.replace("        color: root.solid ? (Theme.accent-bright ? #100917 : #ffffff)\n            : (Theme.accent-bright ? root.tint : #ffffff);",
              "        color: root.t-disabled ? Theme.quiet\n            : root.solid ? (Theme.accent-bright ? #100917 : #ffffff)\n            : (Theme.accent-bright ? root.tint : #ffffff);", 1)
t = t.replace("    if action.has-focus: Rectangle { border-width: 2px; border-color: Theme.secondary; }",
              "    if root.t-focus: Rectangle { border-width: 2px; border-color: Theme.secondary; }", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\controls.slint")
t = p.read_text(encoding="utf-8")
anchor = "    in property <bool> compact: false;\n    callback clicked();\n"
add = """    in property <bool> compact: false;
    in property <int> test-state: -1;
    property <bool> t-hover: action.has-hover || root.test-state == 0;
    property <bool> t-pressed: action.pressed || root.test-state == 1;
    property <bool> t-focus: keys.has-focus || root.test-state == 2;
    property <bool> t-disabled: !root.enabled || root.test-state == 3;
    callback clicked();
"""
assert anchor in t
t = t.replace(anchor, add, 1)
t = t.replace("        : Theme.cut ? Theme.accent.with-alpha(0.7)",
              "        : Theme.cut && root.t-disabled ? Theme.line.with-alpha(0.45)\n        : Theme.cut && root.t-focus ? Theme.secondary\n        : Theme.cut ? Theme.accent.with-alpha(0.7)", 1)
t = t.replace("action.pressed ? 0.38 : action.has-hover ? 0.22 : 0.12",
              "root.t-disabled ? 0.02 : root.t-pressed ? 0.38 : root.t-hover ? 0.22 : 0.12", 1)
t = t.replace("    if keys.has-focus: Rectangle {", "    if root.t-focus: Rectangle {", 1)
p.write_text(t, encoding="utf-8")
print("states ok")
