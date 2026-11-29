from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
start = t.index("                        if root.config-open: VerticalLayout {\n")
end_marker = '                                StudioButton { compact: true; text: "Medir RAM"; clicked => { root.measure(); } }\n                            }\n                        }\n'
end = t.index(end_marker, start) + len(end_marker)
block = t[start:end]
t = t[:start] + t[end:]

wrap = """    // Avanzado: panel superpuesto, no empuja el HUD.
    Rectangle {
        visible: root.config-open;
        x: 0; y: 0; width: root.width; height: root.height;
        z: 150;
        background: Theme.bg.with-alpha(0.85);
        TouchArea { clicked => { root.change-config-open(false); } }
    }
    Rectangle {
        visible: root.config-open;
        x: 12px; y: 12px;
        width: root.width - 24px; height: root.height - 24px;
        z: 160;
        clip: true;
        background: Theme.menu-bg;
        border-width: 1px;
        border-color: Theme.line;
""" + block.replace("                        if root.config-open: VerticalLayout {", "        VerticalLayout {", 1) + """    }
"""
idx = t.index("    // Overlay persistente en la raíz")
t = t[:idx] + wrap + t[idx:]
p.write_text(t, encoding="utf-8")
print("advanced ok")
