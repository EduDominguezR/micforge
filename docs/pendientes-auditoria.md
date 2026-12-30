# Pendientes de auditoría de MicForge

Rama `fix/mute-close-visual`; inicio de ronda 2: `0112472`. Las pruebas de rondas anteriores se conservan en el historial de Git y no validan este candidato.

## Lista de trabajo

- [x] 0 y D6: conservar el estado anterior, registrar hashes y comprobar el modo aislado.
- [x] C: verificar las descargas y los estados simulados del asistente. Las dos rutas de instalación automática quedan desactivadas; véase F7.
- [ ] R: completar las mediciones de release. Pasaron la revisión FFI, el microbenchmark de Goertzel y las suites GNU y MSVC.
- [ ] G: pasaron cien cierres debug, trescientos cierres release y el rechazo de la segunda instancia propia. Faltan escenarios con audio activo y cambios de escritorio o hardware que no forman parte de la campaña aislada.
- [ ] E: seis ventanas A/B de 180 s y un soak minimizado de 900 s con motor apagado. El candidato supera el techo de RAM. Falta un soak mixto con audio activo.
- [x] F: validar los ZIP, la compilación desde fuentes limpias y el arranque del portable extraído. Se conservó la publicación previa por las compuertas de RAM y audio activo.
- [ ] Limpieza de ronda 2: retirar solo las rutas autorizadas al final de la campaña.

## Hallazgos

| ID | Evidencia y límite | Estado |
|---|---|---|
| F1: valores de fábrica | Base GNU: pruebas de configuración con archivo ausente, valores explícitos y ejemplo. Valores `false`, `false`, `35`; el ejemplo coincide. | **CERRADO** |
| F2: configuración personal | La ruta normal se resuelve a `%APPDATA%`. La prueba del empaquetado nuevo verificó los ZIP sin configuración personal; la única ruta `config.toml` en fuentes es `.cargo/config.toml` versionada. El espejo excluye el archivo personal y conserva esa ruta de Cargo byte a byte. | **CERRADO** |
| F3: latencia | Estimación etiquetada y demora DSP sintética de 624 y 1.632 muestras a 48 kHz (13 y 34 ms). El recorrido acústico exige hardware de referencia y una ejecución manual con señal audible. | **NO VERIFICADA POR DISEÑO** |
| F4: Goertzel | Igualdad con la fórmula original para silencio, impulso y dos tonos. Microbenchmark GNU con `opt-level=s`, LTO y tres tandas de 10.000 tramas por ruta: mediana 2.077.819 µs antes y 1.461.903 µs precalculado. Solo mide las funciones del espectro. | **CERRADO** |
| F5: worker DSP | En Windows, las pruebas cubren salida normal, timeout y ciclos rápidos con la espera sobre el handle del hilo, sin hilo auxiliar. Falta la pendiente de recursos durante carga de 900 s. | **BLOQUEADO** |
| F6: arranque | La prueba headless conserva la salida elegida durante el escaneo. Mediana release con ventana minimizada y motor apagado: 244,78 ms en A y 247,32 ms en B. Falta comprobar la ruta nativa con señal y motor activo. | **BLOQUEADO** |
| F7: VB-CABLE | Preparación por GUID, copia protegida, comprobación del ZIP con pin y cotejo de todo el inventario. Falta demostrar identidad confiable del ejecutable que se eleva desde una distribución portable y la DACL efectiva del auxiliar. El instalador queda apagado. Instalación, desinstalación, UAC y reinicio reales requieren la prueba manual. | **BLOQUEADO** |
| F8: errores y FFI | Revisión por bloque en `docs/auditoria.md`. El decodificador rechaza tramas incompletas sin `unwrap` y el guard libera el formato WASAPI aunque falle una llamada intermedia. | **CERRADO** |
| F9: paquetes | El release MSVC compiló desde el ZIP de fuentes, con `.cargo/config.toml` idéntico al original, y contiene manifiesto `asInvoker` y `VERSIONINFO`. Los ZIP se cotejaron byte a byte, pasaron el escaneo y el portable extraído arrancó y cerró en aislado con los valores por defecto. | **CERRADO** |
| F10: toolchain | GNU y MSVC x64: 133 pruebas por toolchain, 3 ignoradas. La CPU mediana en reposo MSVC fue 0,01845 % para la base y 0,01844 % para el candidato. El pico de RAM de trabajo del candidato (33.484.800 B) supera el techo de 25,67 MB. | **BLOQUEADO** |
| F11: mantenibilidad | No aplica por decisión del dueño: ninguna medición justifica dividir los módulos. | **CERRADO** |
| F12: etiqueta de Equalizer APO | Búsqueda en UI, README, LEEME y documentación vigente sin la etiqueta. Registro guiado y reintento probados con doble; archivos APO probados con fixtures. Instalación y procesamiento reales **NO VERIFICADOS**. | **CERRADO** |
| F13: preferencias en el asistente | Pruebas de valores ausentes/por defecto y de `true` explícitos. El ensayo headless guarda y recarga el TOML al omitir, reabrir y completar; conserva inicio apagado y reconexión explícita activada. | **CERRADO** |
| F14: validación en Windows | Pasaron 300 ciclos de arranque y cierre release, seis ventanas A/B de 180 s y un soak minimizado de 900 s con motor apagado. El soak con motor requiere una fuente sintética silenciosa y un destino de prueba que no use endpoints ajenos. | **BLOQUEADO** |
| F15: scripts de candidato | `compilar.ps1` usa el espejo y conserva `.cargo/config.toml`; `crear-instalador.ps1` prepara el candidato fuera de `dist`. Release GNU compilado, ZIP comprobados, EXE y portable escaneados y artefactos publicados intactos. El arranque y la puerta de publicación quedan en F9/F14. | **CERRADO** |
| X1: `Default` manual | La línea base compila con `#[derive(Default)]` y conserva los valores comprobados en F1. | **CERRADO** |
| X2: escritura sin sincronizar | La base pasa `persists_theme_and_replaces_previous_settings`; el guardado sincroniza el temporal antes de reemplazar. | **CERRADO** |
| X3: enumeración síncrona | La enumeración se ejecuta fuera del hilo de interfaz; el caso headless integra el resultado asíncrono y protege la selección. El tiempo de arranque está en F6. | **CERRADO** |
| X4: cifra fija de latencia | «≈38 ms» aparece en pruebas como texto etiquetado; la interfaz usa la estimación del motor. | **CERRADO** |
| X5: efectos externos en la prueba headless | El antiguo ensayo restauraba un archivo de la instalación APO real e invocaba callbacks de audio y portapapeles. La suite aísla la configuración, desactiva el descubrimiento de APO real en tests y excluye esos callbacks. | **CERRADO** |
| X6: reintento con reconexión desactivada | Si fallaba el inicio de audio automático, se programaba algún reintento aunque la reconexión estuviera apagada. La prueba con reloj simulado cubre tanto esa preferencia como los plazos y su cancelación. | **CERRADO** |
| X7: exclusión de Cargo durante el espejo | El patrón `/XF config.toml` excluía también `.cargo/config.toml`. Copia explícita del archivo versionado y comparación SHA-256 con el origen y con las fuentes extraídas. | **CERRADO** |
| X8: falso diagnóstico del cable | Se usaba el nivel del micrófono antes de la ventana de prueba y se confundía el silencio del DSP con un fallo. La prueba compara picos de esa ventana y descarta el resultado al cambiar la ruta. El audio real del equipo queda pendiente de verificación. | **CERRADO** |
| X9: botón y tono de Equalizer APO | El panel comprueba registro y archivo al abrirse y tras cambios. Se quitó «Comprobar» y la configuración no lanza tonos. El procesamiento real requiere la prueba manual. | **CERRADO** |

Fuera de la evidencia actual de Windows: Windows 10, monitor secundario, DPI físico, desconexiones de hardware, suspensión, reinicios e instalación de componentes. Los ensayos unitarios, simulados y de interfaz sin ventana no sustituyen las comprobaciones manuales.

Registros de pruebas, hashes y escaneos en `dist/evidencias/`.
