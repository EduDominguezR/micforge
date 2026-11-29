from pathlib import Path
p = Path(r"C:\mfbuild\docs\decisiones.md")
t = p.read_text(encoding="utf-8")
extra = """14. P0: un único global Dropdown en la raíz y un overlay persistente (último hijo, solo `visible`) dibuja la lista opaca de hasta 6 filas; los selectores solo escriben el global al abrir. Scrim a pantalla completa, Esc, rueda y flechas cierran/eligen. `dropdown-picked` usa Timer::single_shot(ZERO) en Rust.
15. P0/P1: los tres selectores de cabecera existen siempre (sin `if`); cambian model/visible/ancho. Acento de Cyberpunk por variante (Night City/Amarillo-Arasaka-Militech; Edgerunners/Magenta-Cian-Violeta) y oculto en Gamer. CutSelect con esquinas Path y chip MOD cian.
16. Etiquetas de presets solo de visualización en Cyberpunk (claves guardadas intactas); katakana solo con glifos presentes en el subset. Nuevo preset "Mic bajo (boost)" (+12 dB, HPF 80, ruido 70 %, gate -45/-50, 3:1) como primera opción de fábrica; los defaults de DSP no se tocaron para no romper los tests.
17. P2: ventana inicial = min(960×620×escala, 90 % del área de trabajo), mínimo 820×540; Avanzado es overlay que cubre el HUD sin empujarlo. P3: installer.rs/bundled.rs ya estaban eliminados.
"""
if "14. P0:" not in t:
    t = t.rstrip() + "\n" + extra
p.write_text(t, encoding="utf-8")
print("decisions ok")
