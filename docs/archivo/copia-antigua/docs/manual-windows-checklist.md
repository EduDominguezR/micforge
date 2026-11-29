# Checklist manual en Windows

Usar `target\x86_64-pc-windows-gnu\release\micforge.exe` (o el binario MSVC si
se compila en otra máquina). Antes de empezar, borrar
`micforge-crash.log` si existe.

## P0 — el proceso no se cierra

- [ ] Abrir la app. En la cabecera, cambiar **Tema** a Cyberpunk, Gamer,
      Minimalist y repetir 10 veces. La ventana sigue abierta.
- [ ] Cambiar **Variante** en los tres temas (Pizarra/Cálido, Night
      City/Edgerunners, Volt/Matrix/Rojo) y los tres acentos de Aura.
- [ ] Abrir un selector de preset y elegir otro; abrir **···** y volver.
- [ ] Mover ganancia, gate, bandas, dinámica y supresión; pulsar Silenciar.
- [ ] Activar/desactivar bandeja, atajo, autostart y cierre a bandeja.
- [ ] Al terminar, comprobar que **no** existe `micforge-crash.log`.

## P1 — HUD compacto

- [ ] A 960×690 y 1366×768, en los tres temas, se ven cabecera, deck completo y
      la tarjeta **Configuración** sin scroll vertical.
- [ ] **Configuración** empieza cerrada; al abrirla aparecen dispositivos,
      cable, autostart, bandeja, atajo, escucha, diagnóstico y etapas.
- [ ] Abrir/cerrar la configuración, cerrar la app y volver a abrir: el estado
      se conserva (está en `config.toml` como `config_open`).
- [ ] Sin VB-CABLE, el estado vacío dice
      **«VB-CABLE no instalado · Instalar»** (o `· Descargar` si el build no
      incluye el instalador).
- [ ] Las etiquetas de frecuencia dicen **100 Hz**, **330 Hz**, **1 kHz**,
      **3,3 kHz** y **8,5 kHz** en Aura, Cyberpunk y Gamer.
- [ ] No queda la fila de metadatos duplicada bajo el título ni un hueco bajo
      **Micrófono físico**.

## P2 — tipografía y controles

- [ ] «Ganancia ambiental», «Contorno armónico», «Cápsula de voz» y el resto de
      textos de Aura tienen espacios visibles (no pegados).
- [ ] Los botones, checks y campos de texto cambian de forma con el tema
      (píldora en Aura, bisel/corte en Aero y Cyberpunk) y muestran hover,
      pulsado y foco de teclado.
- [ ] No aparece ningún control gris de `std-widgets` en la gestión de presets
      ni en la configuración.

## Si algo falla

Adjuntar `micforge-crash.log` y `micforge.log`. El diálogo de error muestra el
mensaje del panic, archivo:línea:columna y la ruta del registro; el hook se
instala antes de crear la ventana, por lo que también cubre fallos de arranque.

## Pruebas manuales del usuario (ronda 2)

1. VB-CABLE: UAC aceptado; UAC cancelado (mensaje claro y Reintentar); sin internet; reinicio requerido (RunOnce relanza y conserva config); cable ya instalado (no reinstala); desinstalar y reinstalar. Tras instalar, comprobar que "CABLE Input" queda seleccionado como salida de la app y que los dispositivos predeterminados de Windows no cambian.
2. Latencia: ejecutar `MicForge.exe --selftest-latency` con y sin supresión de ruido, anotar el desglose por etapa; validar con clic por altavoz hacia el micrófono o dos canales del mismo dispositivo.
3. Estabilidad: 10 minutos con audio activo; anotar capture_empty, cable_over, monitor_over, underruns y CPU con audio.
4. DPI 125 % y 150 %: comprobar que la ventana 960x620 no recorta controles.

Plantilla de latencia antes/después (rellenar en el PC del usuario):

| Etapa | Antes media/p50/p99 (ms) | Después media/p50/p99 (ms) |
|---|---|---|
| Periodo de captura |  |  |
| Tiempo en ring |  |  |
| DSP por trama |  |  |
| Cola del cable |  |  |
| Buffer de reproducción |  |  |
| Periodo de salida |  |  |
| Total |  |  |
