from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\dropdown.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    function ", "    public function ")
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\select.slint")
t = p.read_text(encoding="utf-8")
# re-add helper
anchor = "    property <bool> cut: root.cut-style || Theme.cut;\n"
helper = anchor + """
    function open-options() {
        if root.model.length == 0 || !root.enabled { return; }
        Dropdown.show(root.owner-id, root.absolute-position.x, root.absolute-position.y,
            root.width, root.height, root.current-index, root.model);
    }
"""
assert anchor in t
t = t.replace(anchor, helper, 1)
# path coordinates are plain numbers
t = t.replace("viewbox-width: 100px; viewbox-height: 33px;", "viewbox-width: 100; viewbox-height: 33;")
for a, b in [("x: 7px;", "x: 7;"), ("y: 0.5px;", "y: 0.5;"), ("x: 100px;", "x: 100;"),
             ("y: 25px;", "y: 25;"), ("x: 93px;", "x: 93;"), ("y: 32.5px;", "y: 32.5;"),
             ("x: 0.5px;", "x: 0.5;"), ("y: 7px;", "y: 7;")]:
    t = t.replace(a, b)
p.write_text(t, encoding="utf-8")
print("select ok")
