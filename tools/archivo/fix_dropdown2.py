from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\dropdown.slint")
t = p.read_text(encoding="utf-8")
anchor = "    public function choose(index: int) {\n"
close_fn = """    public function close() {
        root.open = false;
        root.focus-request += 1;
    }
"""
assert anchor in t
t = t.replace(anchor, close_fn + anchor, 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\select.slint")
t = p.read_text(encoding="utf-8")
# refocus del selector que abrió la lista, cuando se cierra
anchor2 = "    property <bool> cut: root.cut-style || Theme.cut;\n"
t = t.replace(anchor2, anchor2 + """    property <int> focus-tick: Dropdown.focus-request;
    changed focus-tick => {
        if (!Dropdown.open && Dropdown.return-owner == root.owner) { focus.focus(); }
    }
""", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
# reenvío único del callback global al callback raíz
anchor3 = "    callback dropdown-picked(int, int);\n"
t = t.replace(anchor3, "    callback dropdown-picked(int, int);\n    Dropdown.picked(o, i) => { root.dropdown-picked(o, i); }\n", 1)
# foco del overlay al abrir
anchor4 = "    property <length> dropdown-list-y: Dropdown.anchor-y + Dropdown.anchor-h + 4px + root.dropdown-list-h > root.height\n"
t = t.replace(anchor4, "    property <int> dropdown-focus-tick: Dropdown.focus-request;\n    changed dropdown-focus-tick => { if (Dropdown.open) { keys.focus(); } }\n" + anchor4, 1)
# cierre desde scrim y Escape usa Dropdown.close()
t = t.replace("clicked => { Dropdown.open = false; }", "clicked => { Dropdown.close(); }")
t = t.replace("if event.text == Key.Escape { Dropdown.open = false; return accept; }",
              "if event.text == Key.Escape { Dropdown.close(); return accept; }")
p.write_text(t, encoding="utf-8")
print("patch2 ok")
