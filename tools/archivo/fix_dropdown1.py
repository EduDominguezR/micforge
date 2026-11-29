from pathlib import Path

# 1) dropdown.slint: constantes con nombre + petición de foco
p = Path(r"C:\mfbuild\src\ui\dropdown.slint")
t = p.read_text(encoding="utf-8")
t = t.replace(
    "// Estado único de todos los desplegables. La lista vive en la raíz de app.slint.\n",
    """// Dueños de los desplegables: una constante por selector, sin deducir por texto.
export global DropdownOwner {
    out property <int> theme: 0;
    out property <int> variant: 1;
    out property <int> accent: 2;
    out property <int> mic: 3;
    out property <int> cable: 4;
    out property <int> headphones: 5;
    out property <int> eq-preset: 6;
    out property <int> mic-preset: 7;
    out property <int> manage-preset: 8;
}

// Estado único de todos los desplegables. La lista vive en la raíz de app.slint.
""", 1)
t = t.replace("    in-out property <length> offset;\n",
              "    in-out property <length> offset;\n    in-out property <int> focus-request: 0;\n    in-out property <int> return-owner: -1;\n", 1)
t = t.replace("        root.open = true;\n",
              "        root.open = true;\n        root.return-owner = owner;\n        root.focus-request += 1;\n", 1)
t = t.replace("        root.open = false;\n        root.picked(root.owner, index);\n",
              "        root.open = false;\n        root.focus-request += 1;\n        root.picked(root.owner, index);\n", 1)
p.write_text(t, encoding="utf-8")

# 2) select.slint: owner obligatorio, sin fallback ni callback muerto
p = Path(r"C:\mfbuild\src\ui\select.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("import { Dropdown } from \"dropdown.slint\";",
              "import { Dropdown } from \"dropdown.slint\";", 1)
start = t.index("    property <int> owner-id:")
end = t.index("    property <string> choice:", start)
t = t[:start] + t[end:]
t = t.replace("    in property <int> owner: -1;", "    in property <int> owner;", 1)
t = t.replace("    callback selected(int);\n", "", 1)
t = t.replace("Dropdown.show(root.owner-id,", "Dropdown.show(root.owner,", 1)
t = t.replace("            if event.text == Key.Escape { Dropdown.open = false; return accept; }",
              "            if event.text == Key.Escape { Dropdown.close(); return accept; }", 1)
p.write_text(t, encoding="utf-8")
print("patch1 ok")
