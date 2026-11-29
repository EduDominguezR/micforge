from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\theme.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("const NIGHT: Palette = Palette {\n    bg: 0x0a0a0f,", "const NIGHT: Palette = Palette {\n    bg: 0x07070c,", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
old = """export component CutPanel inherits Rectangle {
    Image {
        width: parent.width; height: parent.height;
        source: Theme.anime ? @image-url("../../assets/cyberpunk/edge-panel.png", nine-slice(15)) :
            @image-url("../../assets/cyberpunk/cut-panel.png", nine-slice(15));
        image-fit: fill;
    }
    @children
}
"""
new = """export component CutPanel inherits Rectangle {
    Image {
        width: parent.width; height: parent.height;
        source: Theme.anime ? @image-url("../../assets/cyberpunk/edge-panel.png", nine-slice(15)) :
            @image-url("../../assets/cyberpunk/cut-panel.png", nine-slice(15));
        image-fit: fill;
    }
    // Marco industrial de 1 px con chaflán solo en Cyberpunk (no Gamer).
    Path {
        visible: Theme.cut && !Theme.gamer;
        width: 100%; height: 100%;
        viewbox-width: 100; viewbox-height: 100;
        fill: transparent;
        stroke: Theme.line;
        stroke-width: 1px;
        MoveTo { x: 6; y: 0.5; }
        LineTo { x: 100; y: 0.5; }
        LineTo { x: 100; y: 94; }
        LineTo { x: 94; y: 99.5; }
        LineTo { x: 0.5; y: 99.5; }
        LineTo { x: 0.5; y: 6; }
        Close {}
    }
    @children
}
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("            opacity: 0.01;", "            opacity: 1.0;", 1)
p.write_text(t, encoding="utf-8")
print("cyber ok")
