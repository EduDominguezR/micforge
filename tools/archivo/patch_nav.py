from pathlib import Path

# controls.slint: Escape / Alt+Left en cualquier botón vuelve
p = Path(r"C:\mfbuild\src\ui\controls.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('import { Theme } from "theme.slint";',
              'import { Theme } from "theme.slint";\nimport { Navigation } from "nav.slint";', 1)
old = """            if event.text == " " || event.text == Key.Return { root.clicked(); return accept; }
            return reject;
"""
new = """            if event.text == " " || event.text == Key.Return { root.clicked(); return accept; }
            if Navigation.view != 0 && (event.text == Key.Escape
                || (event.text == Key.LeftArrow && event.modifiers.alt)) {
                Navigation.back();
                return accept;
            }
            return reject;
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")

# app.slint: import, callback, migas, botón Volver
p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('import { Dropdown, DropdownOwner } from "dropdown.slint";',
              'import { Dropdown, DropdownOwner } from "dropdown.slint";\nimport { Navigation } from "nav.slint";', 1)
t = t.replace("    callback dropdown-picked(int, int);\n",
              "    callback dropdown-picked(int, int);\n    callback nav-back();\n", 1)
old_label = '                    Label { text: "MicForge · " + root.theme-name; font-weight: 700; font-size: 17px; }'
new_label = '                    Label {\n                        text: "MicForge " + (Navigation.view == 1 ? "› Configuración" : Navigation.view == 2 ? "› Presets" : "· " + root.theme-name);\n                        font-weight: 700; font-size: 17px;\n                    }'
assert old_label in t
t = t.replace(old_label, new_label, 1)

old_cyber = '                        text: root.theme-index == 1 ? "KROSH-9 // AUDIO DECK" : "MicForge · " + root.theme-name;'
new_cyber = '                        text: root.theme-index == 1 && Navigation.view == 0 ? "KROSH-9 // AUDIO DECK" : (Navigation.view == 1 ? "MicForge › CONFIGURACIÓN" : "MicForge › " + root.theme-name);'
assert old_cyber in t
t = t.replace(old_cyber, new_cyber, 1)

# botón Volver en Avanzado (antes del primer HorizontalLayout del overlay)
anchor = "        if root.config-open: VerticalLayout {\n                             spacing: 10px;\n"
back = """        if root.config-open: VerticalLayout {
                             spacing: 10px;
                             HorizontalLayout {
                                 spacing: Theme.space-2;
                                 StudioButton {
                                     compact: true;
                                     text: "← Volver";
                                     name: "Volver a la vista principal";
                                     clicked => { root.nav-back(); }
                                 }
                                 Rectangle { horizontal-stretch: 1; }
                             }
"""
assert anchor in t
t = t.replace(anchor, back, 1)
# botón Volver en gestionar presets
anchor2 = '                StudioButton { text: "Volver"; clicked => { root.manage-pending = 0; root.show-presets = false; } }'
t = t.replace(anchor2, '                StudioButton { text: "← Volver"; name: "Volver a la vista principal"; clicked => { root.nav-back(); } }', 1)
p.write_text(t, encoding="utf-8")
print("nav patch ok")
