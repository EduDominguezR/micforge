from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("                let _ = ui.invoke_change_config_open(false);", "                ui.invoke_change_config_open(false);", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
start = t.index("export component SegMeter inherits Rectangle {")
end = t.index("\n}\n", start) + 2
seg = t[start:end]
labels = """    HorizontalLayout {
        y: parent.height - 12px;
        padding-left: 4px; padding-right: 4px;
        for caption in ["-60", "-24", "-12", "0"]: Text {
            horizontal-stretch: 1;
            text: caption;
            font-family: "MicForge Terminal";
            font-size: 9px;
            color: Theme.quiet;
            horizontal-alignment: caption == "0" ? right : caption == "-60" ? left : center;
        }
    }
"""
t = t[:end] + labels + t[end:]
p.write_text(t, encoding="utf-8")
print("ok")
