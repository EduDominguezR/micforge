from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\theme.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    in property <color> bg: #141519;", "    in property <color> bg: #141519;\n    in property <color> menu-bg: #202127;", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\theme.rs")
t = p.read_text(encoding="utf-8")
old = """        (1, 1) => ANIME,
        (1, _) => NIGHT,
"""
new = """        (1, 1) => Palette {
            accent: [0xff2e88, 0x00e5ff, 0x7b2ff7][config.accent],
            ..ANIME
        },
        (1, _) => Palette {
            accent: [0xfcee0a, 0xe60012, 0x1e6bff][config.accent],
            secondary: if config.accent == 2 { 0x4b5a2a } else { 0x00f0ff },
            bg: if config.accent == 1 { 0x050505 } else { 0x0a0a0f },
            ..NIGHT
        },
"""
assert old in t
t = t.replace(old, new, 1)
t = t.replace("    theme.set_bg(color(palette.bg));",
              "    theme.set_bg(color(palette.bg));\n    theme.set_menu_bg(color(if config.theme == 0 && config.variant == 1 { 0xfdfcf9 } else if config.theme == 0 { 0x202127 } else if config.theme == 1 && config.variant == 1 { 0x1a0b2e } else if config.theme == 1 { 0x0f1016 } else { 0x0d0f14 }));", 1)
p.write_text(t, encoding="utf-8")
print("theme ok")
