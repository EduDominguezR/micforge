from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
start = t.index("    fn navigation_back_and_escape_close_advanced()")
end = t.index("    #[test]", start + 1) if "    #[test]" in t[start+1:] else len(t)
seg = t[start:end].replace("ui.set_config_open(true);", "ui.invoke_change_config_open(true);")
t = t[:start] + seg + t[end:]
p.write_text(t, encoding="utf-8")
print("ok")
