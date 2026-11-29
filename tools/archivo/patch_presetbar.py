from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\preset-bar.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('import { StudioSelect } from "select.slint";',
              'import { StudioSelect, CutSelect } from "select.slint";', 1)
old = """    StudioSelect {
        window-height: root.window-height; min-width: 121px; name: root.name;
        preset-style: true; model: root.preset.names; current-index: root.preset.selected;
        selected(index) => { root.selected(index); }
    }
    if root.modified: Text {
        vertical-alignment: center;
        color: Theme.gamer || Theme.cut ? Theme.accent : Theme.text;
        font-family: Theme.family; font-size: 12px;
        text: Theme.gamer ? "MOD" : "● Modificado";
        accessible-role: text; accessible-label: "Modificado";
    }
    if Theme.cut: CutButton {
        width: 42px; min-height: 30px; text: "..."; name: "Gestionar " + root.name;
        clicked => { root.manage(); }
    }
"""
new = """    if Theme.cut: CutSelect {
        window-height: root.window-height; min-width: 121px; name: root.name;
        preset-style: true; model: root.preset.names; current-index: root.preset.selected;
        selected(index) => { root.selected(index); }
    }
    if !Theme.cut: StudioSelect {
        window-height: root.window-height; min-width: 121px; name: root.name;
        preset-style: true; model: root.preset.names; current-index: root.preset.selected;
        selected(index) => { root.selected(index); }
    }
    if root.modified: Rectangle {
        border-radius: Theme.cut ? 0px : 8px;
        border-width: 1px;
        border-color: Theme.cut ? #00f0ff : transparent;
        background: Theme.cut ? #001a20 : transparent;
        Text {
            vertical-alignment: center; horizontal-alignment: center;
            padding-left: 5px; padding-right: 5px;
            color: Theme.cut ? #00f0ff : (Theme.gamer ? Theme.accent : Theme.text);
            font-family: Theme.cut ? Theme.display : Theme.family;
            font-size: 12px; font-weight: 600;
            text: Theme.cut || Theme.gamer ? "MOD" : "● Modificado";
            accessible-role: text; accessible-label: "Modificado";
        }
    }
    if Theme.cut: CutButton {
        width: 42px; min-height: 30px; skew: true; text: "···"; name: "Gestionar " + root.name;
        clicked => { root.manage(); }
    }
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("presetbar ok")
