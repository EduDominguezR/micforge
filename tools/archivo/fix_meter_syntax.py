from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\cyber-controls.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("}    HorizontalLayout {", "    HorizontalLayout {", 1)
old = """            horizontal-alignment: caption == "0" ? right : caption == "-60" ? left : center;
        }
    }

"""
new = """            horizontal-alignment: caption == "0" ? right : caption == "-60" ? left : center;
        }
    }
}

"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("ok")
