from pathlib import Path
for f in [r"C:\mfbuild\src\ui\controls.slint", r"C:\mfbuild\src\ui\cyber-controls.slint"]:
    p = Path(f)
    t = p.read_text(encoding="utf-8")
    t = t.replace('import { Theme } from "theme.slint";',
                  'import { Theme } from "theme.slint";\nimport { TestState } from "teststate.slint";', 1)
    t = t.replace("    in property <int> test-state: -1;", "    in property <int> test-state: TestState.button-state;", 1)
    p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('export { Theme, Dropdown }', 'export { Theme, Dropdown }\nexport { TestState } from "teststate.slint";', 1)
p.write_text(t, encoding="utf-8")
print("teststate ok")
