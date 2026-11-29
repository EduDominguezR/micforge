from pathlib import Path
p = Path(r"C:\mfbuild\config.toml")
lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
lines[1] = "# variant: Minimalist (Pizarra/Cálido), Cyberpunk (Night City/Edgerunners),"
p.write_text("\n".join(lines) + "\n", encoding="utf-8")
print("ok")
