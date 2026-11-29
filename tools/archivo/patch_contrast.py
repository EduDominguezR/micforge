from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\theme.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    in property <color> accent: #ffa9cb;\n",
              "    in property <color> accent: #ffa9cb;\n    in property <bool> accent-bright: true;\n", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\theme.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("    theme.set_accent(color(palette.accent));\n",
              "    theme.set_accent(color(palette.accent));\n"
              "    let r = ((palette.accent >> 16) & 0xff) as f32 / 255.0;\n"
              "    let g = ((palette.accent >> 8) & 0xff) as f32 / 255.0;\n"
              "    let b = (palette.accent & 0xff) as f32 / 255.0;\n"
              "    let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };\n"
              "    theme.set_accent_bright(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) > 0.18);\n", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("        color: root.solid ? #100917 : root.tint;",
              "        color: root.solid ? (Theme.accent-bright ? #100917 : #ffffff)\n            : (Theme.accent-bright ? root.tint : #ffffff);", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\controls.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("            : root.primary ? #14211d : Theme.text;",
              "            : root.primary ? (Theme.cut && !Theme.accent-bright ? #ffffff : #14211d) : Theme.text;", 1)
p.write_text(t, encoding="utf-8")
print("contrast ok")
