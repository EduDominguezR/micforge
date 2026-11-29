from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
old = '                        text: root.theme-index == 1 ? "KROSH-9 // AUDIO DECK" : "MicForge · " + root.theme-name;'
new = '                        text: Navigation.view == 1 ? (root.theme-index == 1 ? "MICFORGE › CONFIGURACIÓN" : "MicForge › Configuración")\n                            : Navigation.view == 2 ? "MicForge › Presets"\n                            : (root.theme-index == 1 ? "KROSH-9 // AUDIO DECK" : "MicForge · " + root.theme-name);'
assert old in t
t = t.replace(old, new, 1)
anchor = "        if root.config-open: VerticalLayout {\n                             spacing: 10px;\n"
assert anchor in t
t = t.replace(anchor, anchor + """                             HorizontalLayout {
                                 spacing: Theme.space-2;
                                 StudioButton {
                                     compact: true;
                                     text: "← Volver";
                                     name: "Volver a la vista principal";
                                     clicked => { root.nav-back(); }
                                 }
                                 Rectangle { horizontal-stretch: 1; }
                             }
""", 1)
old3 = '                StudioButton { text: "Volver"; clicked => { root.manage-pending = 0; root.show-presets = false; } }'
assert old3 in t
t = t.replace(old3, '                StudioButton { text: "← Volver"; name: "Volver a la vista principal"; clicked => { root.nav-back(); } }', 1)
p.write_text(t, encoding="utf-8")
print("nav2 ok")
