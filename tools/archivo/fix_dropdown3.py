from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('import { Dropdown } from "dropdown.slint";',
              'import { Dropdown, DropdownOwner } from "dropdown.slint";', 1)
# quitar conexiones muertas
for s in [
    "                    selected(index) => { root.theme-changed(index); }\n",
    "                    selected(index) => { root.variant-changed(index); }\n",
    "                    selected(index) => { root.accent-changed(index); }\n",
    "                selected(index) => { root.select-preset(root.manage-kind, index); }\n",
    "                                            selected(index) => { root.device-changed(0, index); }\n",
    "                                            selected(index) => { root.device-changed(1, index); }\n",
    "                                            selected(index) => { root.device-changed(2, index); }\n",
]:
    assert s in t, s
    t = t.replace(s, "", 1)
# owners en cabecera
t = t.replace('                    name: "Tema";\n', '                    name: "Tema";\n                    owner: DropdownOwner.theme;\n', 1)
t = t.replace('                    name: "Variante";\n', '                    name: "Variante";\n                    owner: DropdownOwner.variant;\n', 1)
t = t.replace('                    name: "Acento";\n', '                    name: "Acento";\n                    owner: DropdownOwner.accent;\n', 1)
t = t.replace('                name: "Preset seleccionado";\n', '                name: "Preset seleccionado";\n                owner: DropdownOwner.manage-preset;\n', 1)
t = t.replace('                                            name: "Micrófono";\n', '                                            name: "Micrófono";\n                                            owner: DropdownOwner.mic;\n', 1)
t = t.replace('                                            name: "Cable virtual";\n', '                                            name: "Cable virtual";\n                                            owner: DropdownOwner.cable;\n', 1)
t = t.replace('                                            name: "Audífonos";\n', '                                            name: "Audífonos";\n                                            owner: DropdownOwner.headphones;\n', 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\preset-bar.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('import { Theme } from "theme.slint";',
              'import { Theme } from "theme.slint";\nimport { DropdownOwner } from "dropdown.slint";', 1)
t = t.replace("    in property <string> name;\n", "    in property <string> name;\n    in property <int> owner;\n", 1)
t = t.replace("    callback selected(int);\n", "", 1)
t = t.replace("        selected(index) => { root.selected(index); }\n", "")
t = t.replace("        window-height: root.window-height; min-width: 121px; name: root.name;",
              "        window-height: root.window-height; min-width: 121px; name: root.name; owner: root.owner;")
p.write_text(t, encoding="utf-8")

for f in ["studio-deck.slint", "cyber-deck.slint", "aero-deck.slint"]:
    p = Path(r"C:\mfbuild\src\ui") / f
    t = p.read_text(encoding="utf-8")
    if 'import { PresetBar' in t and 'DropdownOwner' not in t:
        # añadir import junto a PresetBar
        idx = t.index('\n', t.index('import { PresetBar'))
        t = t[:idx+1] + 'import { DropdownOwner } from "dropdown.slint";\n' + t[idx+1:]
    t = t.replace('name: "Preset de ecualizador";', 'name: "Preset de ecualizador"; owner: DropdownOwner.eq-preset;')
    t = t.replace('name: "Preset de micrófono";', 'name: "Preset de micrófono"; owner: DropdownOwner.mic-preset;')
    p.write_text(t, encoding="utf-8")
print("patch3 ok")
