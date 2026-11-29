from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")

# global window bindings right after background
t = t.replace("    background: Theme.bg;\n",
              "    background: Theme.bg;\n    Dropdown.window-w: root.width;\n    Dropdown.window-h: root.height;\n", 1)

overlay = r'''
    // Único overlay de desplegables: último hijo de la ventana, siempre existe.
    property <int> dropdown-rows: min(Dropdown.model.length, 6);
    property <length> dropdown-list-h: root.dropdown-rows * 30px + 8px;
    property <length> dropdown-list-w: max(Dropdown.anchor-w, 140px);
    property <length> dropdown-list-x: clamp(Dropdown.anchor-x, 0px, max(0px, Dropdown.window-w - root.dropdown-list-w));
    property <length> dropdown-list-y: Dropdown.anchor-y + Dropdown.anchor-h + 4px + root.dropdown-list-h > Dropdown.window-h
        ? max(0px, Dropdown.anchor-y - root.dropdown-list-h - 4px)
        : Dropdown.anchor-y + Dropdown.anchor-h + 4px;
    Rectangle {
        visible: Dropdown.open;
        x: 0; y: 0; width: root.width; height: root.height;
        z: 200;
        TouchArea {
            clicked => { Dropdown.open = false; }
            scroll-event(event) => { return accept; }
        }
    }
    Rectangle {
        visible: Dropdown.open;
        x: root.dropdown-list-x; y: root.dropdown-list-y;
        width: root.dropdown-list-w; height: root.dropdown-list-h;
        z: 210;
        background: Theme.menu-bg;
        border-width: 1px;
        border-color: Theme.cut ? Theme.accent : Theme.line;
        Path {
            visible: Theme.cut;
            width: 100%; height: 100%;
            viewbox-width: 100; viewbox-height: 100;
            fill: Theme.menu-bg;
            stroke: Theme.accent;
            stroke-width: 1px;
            MoveTo { x: 6; y: 0.5; }
            LineTo { x: 100; y: 0.5; }
            LineTo { x: 100; y: 94; }
            LineTo { x: 94; y: 99.5; }
            LineTo { x: 0.5; y: 99.5; }
            LineTo { x: 0.5; y: 6; }
            Close {}
        }
        Rectangle {
            clip: true;
            x: 4px; y: 4px;
            width: parent.width - 8px; height: parent.height - 8px;
            Rectangle {
                y: -Dropdown.offset;
                width: 100%;
                VerticalLayout {
                    spacing: 0;
                    for caption[index] in Dropdown.model: Rectangle {
                        height: 30px;
                        background: index == Dropdown.highlighted
                            ? (Theme.cut ? Theme.accent : Theme.accent.mix(Theme.menu-bg, 0.82))
                            : transparent;
                        Text {
                            x: 6px; width: parent.width - 12px; height: parent.height;
                            text: caption;
                            font-family: Theme.cut ? Theme.display : Theme.family;
                            font-size: 13px;
                            font-weight: Theme.cut ? 600 : 400;
                            color: Theme.cut && index == Dropdown.highlighted ? #000000 : Theme.text;
                            vertical-alignment: center;
                            overflow: elide;
                        }
                        choice-action := TouchArea {
                            clicked => { Dropdown.choose(index); }
                            scroll-event(event) => { Dropdown.move-by(event.delta-y > 0 ? 1 : -1); return accept; }
                        }
                    }
                }
            }
        }
        keys := FocusScope {
            enabled: Dropdown.open;
            key-pressed(event) => {
                if event.text == Key.UpArrow || event.text == Key.DownArrow {
                    Dropdown.move-by(event.text == Key.UpArrow ? -1 : 1);
                    return accept;
                }
                if event.text == Key.Escape { Dropdown.open = false; return accept; }
                if event.text == Key.Return || event.text == " " {
                    Dropdown.choose(Dropdown.highlighted);
                    return accept;
                }
                return reject;
            }
        }
    }
    Dropdown.grab-focus => { keys.focus(); }
'''
idx = t.rfind("}")
assert idx > 0
t = t[:idx] + overlay + t[idx:]
p.write_text(t, encoding="utf-8")
print("overlay ok")
