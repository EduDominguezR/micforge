# Checklist manual en Windows

Hasta validar la fase 2b, los botones de VB-CABLE abren la página oficial sin elevar MicForge. Extrae todo el ZIP y ejecuta `VBCABLE_Setup_x64.exe` como administrador desde la carpeta extraída. Prueba **Install Driver** o **Remove Driver**, pulsa **Actualizar** y comprueba ambos extremos WASAPI.

Para validar la fase 2b en una compilación de prueba firmada o instalada en `Program Files`:

- [ ] Windows 10/11 limpio: aceptar UAC y confirmar que aparecen CABLE Input y CABLE Output sin error de INF.
- [ ] Cancelar UAC; no debe arrancar el instalador. Volver a intentarlo con el paquete válido.
- [ ] Probar el ZIP oficial fijado junto al EXE y luego la descarga sin ZIP local. Un ZIP modificado debe rechazarse antes de extraer.
- [ ] Desinstalar y reinstalar; comprobar ambos extremos y los dispositivos predeterminados de Windows.
- [ ] Usar una cuenta estándar y las credenciales de otro administrador. Las rutas de trabajo deben quedar en ProgramData y no en el perfil de ninguna cuenta.
- [ ] Si el instalador solicita reiniciar, cancelar primero la confirmación y luego aceptar. Verificar recuperación y conservación de la configuración.

Verificación manual pendiente de la auditoría:

- [ ] Desconectar y reconectar un micrófono USB con reconexión automática activada y desactivada.
- [ ] Reiniciar Explorer y comprobar iconos normal/silenciado, restauración y cierre a bandeja.
- [ ] A 100, 125, 150 y 200 %, abrir Avanzado a 820×540 y alcanzar el último control con rueda y teclado. Verificar que Esc cierra primero la lista; luego el panel. Probar también Alt+← y el recorrido Tab.
- [ ] Procesar audio durante 30 minutos y registrar CPU, colas y pérdidas.
- [ ] Medir con loopback la latencia extremo a extremo; no confundirla con la estimación interna de la interfaz.

Usar el binario MSVC o, para las pruebas locales, `dist\Auditoria-GNU\MicForge.exe`
(de auditoría, no oficial). Antes de empezar, anotar la fecha de modificación
de `%APPDATA%\MicForge\logs\crash.log` si existe, sin borrar el registro.

## P0 — el proceso no se cierra

- [ ] Abrir la app. En la cabecera, cambiar **Tema** a Cyberpunk, Gamer,
      Minimalist y repetir 10 veces. La ventana sigue abierta.
- [ ] Cambiar **Variante** en los tres temas (Pizarra/Cálido, Night
      City/Edgerunners, Volt/Matrix/Rojo) y los tres acentos de Aura.
- [ ] Abrir un selector de preset y elegir otro; abrir **···** y volver.
- [ ] Mover ganancia, gate, bandas, dinámica y supresión; pulsar Silenciar.
- [ ] Activar/desactivar bandeja, atajo, autostart y cierre a bandeja.
- [ ] Silenciar por botón (**FLATLINE // SILENCIADO**), atajo (Ctrl+Mayús+M) y menú de la bandeja con la UI ocupada (cambiando tema o moviendo controles) y verificar que ningún evento se pierde ni se anula, que el título cambia a MicForge — Silenciado y el icono de la bandeja cambia al icono rojo con tooltip MicForge · silenciado.
- [ ] Silenciar, desconectar y reconectar un micrófono USB (con reconexión automática activa) y confirmar que no hay fuga de audio al reconectar (el silencio se mantiene desde la primera muestra).
- [ ] Reiniciar MicForge y confirmar que el estado de silencio **no** se persiste entre sesiones (arranca sin silenciar por diseño).
- [ ] Cerrar con **X** y con **«Salir»** de la bandeja tanto con close_to_tray = false como con close_to_tray = true (verificando el aviso la primera vez que se oculta en bandeja).
- [ ] Cerrar con un dispositivo USB desconectado y durante una operación/instalación de VB-CABLE: verificar en el Administrador de tareas que micforge.exe termina en ≤ 2 s y sin diálogo modal bloqueante.
- [ ] Ejecutar powershell -ExecutionPolicy Bypass -File tools\smoke-close.ps1 y verificar que pasa sin errores.
- [ ] Al terminar, comprobar que no se creó ni se actualizó `%APPDATA%\MicForge\logs\crash.log`.

## P1 — HUD compacto

- [ ] A 960×620 y 1366×768, en los tres temas, se ven cabecera, deck completo y
      la tarjeta **Configuración** sin scroll vertical.
- [ ] **Configuración** empieza cerrada; al abrirla aparecen dispositivos,
      cable, autostart, bandeja, atajo, escucha, diagnóstico y etapas.
- [ ] Abrir/cerrar la configuración, cerrar la app y volver a abrir: el estado
      se conserva (está en `config.toml` como `config_open`).
- [ ] Sin VB-CABLE, el estado vacío dice
      **«VB-CABLE no instalado · Descargar»**; el botón abre la página oficial.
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

Adjuntar `%APPDATA%\MicForge\logs\crash.log` y `%APPDATA%\MicForge\micforge.log`. El diálogo de error muestra el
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
