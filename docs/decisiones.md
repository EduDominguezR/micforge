# Decisiones MicForge

## Auditoría

- D1: MSVC x64 con CRT estático es el toolchain oficial. CI y release seleccionan MSVC explícitamente; `rust-toolchain.toml` usa el canal `stable` sin triple. Los binarios GNU medidos en rondas anteriores siguen siendo evidencia histórica.
- D2: VB-CABLE no se empaqueta. El release publica un ejecutable y su archivo de sumas. `cargo audit` se mantiene en CI sin elevar avisos a errores hasta verificar el árbol con la base de avisos actual.
- Fase 2b: el staging elevado se crea con dueño Administradores y DACL protegida para SYSTEM y Administradores. No se reutiliza un `%ProgramData%\MicForge` existente; si una interrupción deja esa carpeta, un administrador debe revisarla antes de retirarla. Riesgo residual: un `MicForge.exe` sin firmar en una carpeta escribible puede sustituirse antes del UAC. Mitigación de distribución: firmar el EXE o instalarlo en `Program Files` con ACL protegida. Las pruebas unitarias no validan ese traspaso de confianza.

1. Toolchain GNU 1.100 + WinLibs; sin +crt-static; exe autocontenido.
2. Se repara la implementación previa en vez de reescribir 3 temas.
3. Slint 1.13.1 "=", software renderer, sin std-widgets; compat-1-2 exigido por el crate.
4. VB-CABLE se descarga en tiempo de ejecución; nada se empaqueta.
5. Config y logs en %APPDATA%\MicForge\; instancia única por mutex.
6. Dropdown global único con 9 owners explícitos; selección por on_picked -> queue_theme -> Timer único.
7. Cabecera sin `if`; acento por variante; CutSelect con Path.
8. Etiquetas de presets solo visuales; DSP intacto.
9. Ventana 960x620 limitada al 90 % del área de trabajo; Avanzado como overlay.
10. Icono SVG->ICO; tokens radius/spacing; botón 36/30; pista 6 px; escala dBFS.
11. Se siguen Private Bytes y WS medio; sin EmptyWorkingSet.
12. release=s (p99 257 us, 2,6 %); tiny=z; small=2 sin LTO (propósito distinto); 3 no medible por OOM de LLVM.
13. DejaVuSans, installer.rs y los ZIP eliminados; verificado con grep.
14. Cyberpunk con amarillo #fcee0a; Path de chaflán y estados forzados por TestState para capturas.
15. Cola de tema con reintento; al agotarla la UI no muestra un tema no aplicado; el log en ese caso queda sin verificar.
16. Latencia no instrumentada: sin CABLE ni mic; el procedimiento para el usuario está en manual-windows-checklist.md.
17. Clic real en 5/9 owners; los 4 de dispositivos siguen con invoke_choose.
18. Foco al volver y capturas reales de Avanzado no verificados.
19. Higiene: config.toml UTF-8, CSV en docs/mediciones, .gitignore/.gitattributes, target/debug y PDB borrados.
20. Las cifras solo se publican medidas; cada afirmación del informe se comprueba con grep o captura.
