from pathlib import Path
p = Path(r"C:\mfbuild\build.rs")
t = p.read_text(encoding="utf-8")
t = t.replace('    println!("cargo:rerun-if-changed=assets/micforge.ico");\n',
              '    println!("cargo:rerun-if-changed=assets/icon.ico");\n'
              '    println!("cargo:rerun-if-changed=assets/icon.png");\n', 1)
t = t.replace('            .set_icon("assets/micforge.ico")\n'
              '            .set_icon_with_id("assets/micforge-muted.ico", "2")\n',
              '            .set_icon("assets/icon.ico")\n'
              '            .set_icon_with_id("assets/icon.ico", "2")\n', 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace('    title: "MicForge";\n',
              '    title: "MicForge";\n    icon: @image-url("../../assets/icon.png");\n', 1)
p.write_text(t, encoding="utf-8")
print("icon patch ok")
