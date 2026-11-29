from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """        let mut settings = config::Config::default();
        settings.theme = 1;
        settings.variant = 0;
        settings.accent = 0;
"""
new = """        let settings = config::Config {
            theme: 1,
            variant: 0,
            accent: 0,
            ..Default::default()
        };
"""
assert old in t
p.write_text(t.replace(old, new, 1), encoding="utf-8")
print("ok")
