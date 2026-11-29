from pathlib import Path
p = Path(r"C:\mfbuild\docs\manual-windows-checklist.md")
text = p.read_text(encoding="utf-8", errors="replace")
extra = """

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
"""
if "Pruebas manuales del usuario (ronda 2)" not in text:
    p.write_text(text.rstrip() + extra, encoding="utf-8")
print("ok")
