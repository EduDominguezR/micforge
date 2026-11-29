from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")

# imports
t = t.replace(
    'import { StudioSelect } from "select.slint";',
    'import { StudioSelect, CutSelect } from "select.slint";\nimport { Dropdown } from "dropdown.slint";',
    1,
)

# window size
t = t.replace("    preferred-width: 960px;\n    preferred-height: 690px;\n    min-width: 820px;\n    min-height: 480px;",
              "    preferred-width: 960px;\n    preferred-height: 620px;\n    min-width: 820px;\n    min-height: 540px;", 1)

# header: common cyber title + selectors sin if
old_header = """                VerticalLayout {
                    alignment: center;
                    spacing: 0px;
                    Label { text: "MicForge · " + root.theme-name; font-weight: 700; font-size: 17px; }
                }
                Rectangle { horizontal-stretch: 1; }
                StudioSelect {
                    window-height: root.height;
                    width: 118px;
                    model: ["AURA", "Cyberpunk", "GAMER"];
                    current-index: root.theme-index;
                    name: "Tema";
                    selected(index) => { root.theme-changed(index); }
                }
                if root.theme-index == 0: StudioPill {
                    min-width: 138px;
                    model: root.variants;
                    current-index: root.variant-index;
                    selected(index) => { root.variant-changed(index); }
                }
                if root.theme-index != 0: StudioSelect {
                    window-height: root.height;
                    width: 132px;
                    model: root.variants;
                    current-index: root.variant-index;
                    name: "Variante";
                    selected(index) => { root.variant-changed(index); }
                }
                if root.theme-index == 0: StudioSelect {
                    window-height: root.height;
                    width: 106px;
                    model: ["Rosa", "Azul", "Verde"];
                    current-index: root.accent-index;
                    name: "Acento";
                    selected(index) => { root.accent-changed(index); }
                }
"""
new_header = """                VerticalLayout {
                    alignment: center;
                    spacing: 0px;
                    Label {
                        text: root.theme-index == 1 ? "KROSH-9 // AUDIO DECK" : "MicForge · " + root.theme-name;
                        font-family: root.theme-index == 1 ? Theme.display : Theme.family;
                        font-weight: 700;
                        font-size: root.theme-index == 1 ? 18px : 17px;
                        color: root.theme-index == 1 ? Theme.accent : Theme.text;
                        visible: true;
                    }
                    Label {
                        text: root.theme-index == 1 && root.variant-index == 1 ? "ER // 2076" : "MICFORGE / PROCESADOR DE AUDIO";
                        font-family: root.theme-index == 1 ? "MicForge Terminal" : Theme.family;
                        font-size: 11px;
                        color: Theme.quiet;
                    }
                }
                Image {
                    source: Theme.mark;
                    width: 28px; height: 28px;
                    image-fit: contain;
                    visible: root.theme-index == 1 && Theme.has-mark;
                }
                Rectangle { horizontal-stretch: 1; }
                StudioSelect {
                    window-height: root.height;
                    width: 118px;
                    model: ["AURA", "Cyberpunk", "GAMER"];
                    current-index: root.theme-index;
                    name: "Tema";
                    selected(index) => { root.theme-changed(index); }
                }
                StudioSelect {
                    window-height: root.height;
                    width: 132px;
                    model: root.variants;
                    current-index: root.variant-index;
                    name: "Variante";
                    selected(index) => { root.variant-changed(index); }
                }
                StudioSelect {
                    window-height: root.height;
                    width: root.theme-index == 1 ? 116px : 106px;
                    model: root.accent-model;
                    current-index: root.accent-index;
                    name: "Acento";
                    visible: root.theme-index != 2;
                    selected(index) => { root.accent-changed(index); }
                }
"""
assert old_header in t, "header anchor"
t = t.replace(old_header, new_header, 1)

# properties for accent model
anchor = "    out property <string> variant-name: root.variants.length > root.variant-index && root.variant-index >= 0\n        ? root.variants[root.variant-index] : \"\";\n"
addition = anchor + """    property <[string]> accent-model: root.theme-index == 0
        ? ["Rosa", "Azul", "Verde"]
        : root.variant-index == 1
            ? ["Magenta", "Cian", "Violeta"]
            : ["Amarillo", "Arasaka", "Militech"];
"""
assert anchor in t, "props anchor"
t = t.replace(anchor, addition, 1)

# root callback
anchor2 = "    callback theme-changed(int);\n"
t = t.replace(anchor2, "    callback dropdown-picked(int, int);\n" + anchor2, 1)

p.write_text(t, encoding="utf-8")
print("app1 ok")
