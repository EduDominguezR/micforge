from pathlib import Path
p = Path(r"C:\mfbuild\docs\decisiones.md")
t = p.read_text(encoding="utf-8")
extra = """18. Arreglo P0 de selección: `Dropdown.picked` no estaba conectado; se engancha una sola vía `ui.global::<Dropdown>().on_picked` -> `invoke_dropdown_picked` -> `Timer::single_shot(ZERO)` -> `queue_theme`/device/preset. Eliminado el fallback por texto: `DropdownOwner` da constantes y `owner` es obligatorio en cada selector. Sin callbacks `selected` muertos. El FocusScope/TouchArea del selector necesitaba width/height 100 % (era 0×0) y el scrim se arma un frame después para no cerrar el clic que abre.
19. Tests nuevos que habrían detectado el fallo: 9 owners -> cambio de estado, Esc/↓↓+Enter y scroll >6 filas, y 7 estados de tema alcanzables solo desde el desplegable.
"""
if "18. Arreglo P0" not in t:
    t = t.rstrip() + "\n" + extra
p.write_text(t, encoding="utf-8")
print("decisions3 ok")
