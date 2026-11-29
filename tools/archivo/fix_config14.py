from pathlib import Path
p = Path(r"C:\mfbuild\config.toml")
lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
for i, line in enumerate(lines):
    if "Los nombres seleccionados" in line and "Autom" in line:
        lines[i] = "# Los nombres seleccionados se escriben automáticamente. Ausente = Personalizado."
p.write_text("\n".join(lines) + "\n", encoding="utf-8")
print("ok")
