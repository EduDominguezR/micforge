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
21. **Soak de 15 minutos (decisión del dueño, 29/12/2026).** Ninguna prueba larga —soak, mezcla, reconexión o watchdog— dura más de 900 s; los soak son exactamente 900 s y las ventanas idle de 180 s. Toda mención anterior a «30 minutos» como puerta de prueba queda sustituida por el equivalente de 900 s; los resultados de 15 minutos nunca se presentan como de 30. La regla de *producto* `AdaptiveBuffer` («30 min sin descartes → bajar el buffer») no cambia y se prueba con reloj simulado.
22. **VB-CABLE: instalación automática desactivada en este candidato.** La exención de la VM limpia no exime las puertas offline C1. El auxiliar selecciona el staging por fecha y no vincula la autorización al ZIP ni comprueba todos los archivos extraídos antes de ejecutar. Se ofrece la ruta manual. Instalación, desinstalación, UAC y reinicio reales: **NO VERIFICADOS**.
23. **Defectos de fábrica apagados (F1).** `auto_start_audio = false`, `auto_reconnect = false`, `playback_buffer_ms = 35`. Los archivos existentes conservan sus valores explícitos; los que carezcan de una clave pasan al defecto apagado (migración por ausencia, sin tocar `theme_schema` ni sobrescribir elecciones guardadas). La primera ejecución crea `%APPDATA%\MicForge\config.toml` desde los defectos; los paquetes solo llevan `config.example.toml` y el código ya no copia ningún `config.toml` junto al ejecutable (la copia automática se retiró en esta auditoría: un `config.toml` de desarrollo filtrado en un paquete no puede convertirse en la configuración de un usuario nuevo).
24. **Latencia: estimada frente a medida.** La interfaz muestra «Est. ≈N ms» (estimación: trama RNNoise de 20 ms + gate + lookahead + buffer objetivo + retardos WASAPI de captura y cable). No existe medición real de extremo a extremo en este candidato: queda NO VERIFICADA hasta una prueba con loopback/VB-CABLE o hardware (procedimiento en `docs/manual-windows-checklist.md`). Ninguna cifra hardcodeada («≈38 ms») puede aparecer como si fuera medida.
25. **Equalizer APO: configuración guiada.** La descarga oficial observada carece de firma Authenticode y de una suma oficial independiente. No se verificó una CLI de registro soportada. El asistente consulta el registro de la salida física sin modificarlo. Instalación y procesamiento reales: **NO VERIFICADOS**.
26. **D6, decisión del dueño: modo `--aislado`.** Omite la sincronización del inicio de sesión, protege los archivos de Equalizer APO y bloquea instalación, elevación y reinicio. Un arranque aislado tampoco envía instrucciones a una instancia de MicForge ya abierta. Para las pruebas se usa un TOML temporal mediante `MICFORGE_CONFIG_PATH`; la bandera no cambia esa ruta.
27. **D1–D5, decisiones del dueño reafirmadas en ronda 2.** Un solo asistente de preparación, sin elevación durante las pruebas; habilitación por componente solo con las garantías previas superadas; Equalizer APO sin etiqueta experimental; campaña de Windows con audio inaudible y aislamiento; ante ambigüedad se usa la variante conservadora sin pedir confirmación.
28. **F11, decisión del dueño: no aplica.** Ninguna medición justifica dividir los módulos en esta ronda. F3 conserva la estimación etiquetada; loopback acústico y demora de extremo a extremo requieren la prueba manual con hardware.
29. **Verificación de Equalizer APO, decisión del dueño.** El panel ya no pide pulsar «Comprobar». Comprueba el registro y el perfil al abrirse y tras cambios de salida; no deduce de esos datos si el audio fue procesado. Las comprobaciones guiadas del asistente siguen separadas del panel de música.
