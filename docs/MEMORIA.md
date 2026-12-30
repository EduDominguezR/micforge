# MEMORIA — MicForge (mediciones reales, Windows x64 GNU)

> **HISTÓRICO (línea base anterior).** Este documento conserva las mediciones de la línea base previa a la auditoría v3. Las cifras de abajo corresponden a ese binario y a ese protocolo (60 s); no describen el candidato actual. El estado vigente se resume en `docs/pendientes-auditoria.md` e `INFORME_TECNICO.md`. Meta vigente: RAM ≈25 MB con techo duro 25,67 MB en condiciones equivalentes; protocolo de medición *quiet*: ventanas idle de 180 s, exes intercalados (3 ventanas por exe), misma configuración/tema/estado del motor, sin audio audible (volumen de sesión propio en 0 o silencio) y sin guardar el micrófono (solo niveles/contadores, descartados). La puerta de soak vigente es de **15 minutos (900 s)** por decisión del dueño (ver `docs/decisiones.md` §21); las ventanas de 60 s de esta línea base no la sustituyen.

La [ronda 2](mediciones/2026-12-29-ronda-2.md) registra cierres aislados debug y un microbenchmark del espectro. Esos ensayos no establecen el cumplimiento del presupuesto de RAM o CPU en release.

Toolchain: stable-x86_64-pc-windows-gnu 1.100.0 + WinLibs gcc/windres. Perfil release: opt-level 3, lto fat, codegen-units 1, panic abort, strip. Medido con `tools/medir.ps1` (GetProcessMemoryInfo de psapi.dll), 60 muestras a 1 s, mismo toolchain que el exe entregado.

## Presupuesto y medición

| Componente | Cuota MB | Observación |
|---|---:|---|
| Runtime Rust, sistema y pilas | 3 | Incluido en el contador agregado |
| Slint + software renderer | 5 | Sin std-widgets; selectores inline |
| Winit / backend de ventana | 4 | Una sola ventana 960×680 |
| RNNoise, pesos y FFT | 3 | nnnoiseless, default-features=false |
| CPAL, buffers y colas | 2 | WASAPI compartido, anillo 200 ms |
| Fuentes y glifos | 2 | Subconjuntos OFL embebidos |
| Assets y superficies | 2 | PNG ≤64×64 teselados, Path |
| Framebuffer y margen DPI | 4 | Doble buffer 960×680 RGB8 |
| **Total planeado** | **25** | **Meta: WS ≤ 25 000 000 bytes** |

## Mediciones (release, antes de la escalera)

| Estado | WS min | WS max | WS medio | PB min | PB max | PB medio |
|---|---:|---:|---:|---:|---:|---:|
| normal | 25 100 288 | 25 153 536 | 25 143 433 | 9 089 024 | 9 224 192 | 9 209 993 |
| minimizada | 25 096 192 | 25 104 384 | 25 102 882 | 9 056 256 | 9 089 024 | 9 083 017 |

La media normal supera la meta en ~143 KB (0,6 %); antes de este cambio era ~369 KB. Private Bytes es ~9,6 MB; el resto del working set son páginas compartidas de DLL del stack gráfico. No se afirma atribución por componente sin trazas adicionales.

## Escalera aplicada (punto 8)

- Antes de los cambios de UI (PopupWindow + ScrollView de std-widgets) el WS normal era 32 699 187 bytes y el minimizado 32 674 953. Sustituir el selector popup por una lista inline persistente y quitar los ScrollView redujo el WS ~7,3 MB sin perder funcionalidad.
- Peldaño 1 (perfiles s/z): `tiny` medido 60 s en normal = 29 856 017 B de WS medio (PB 13 937 254 B; pico 37 920 768 B), PEOR que release. No se conserva: dist\MicForge.exe sigue siendo release. `small` medido 60 s en normal = 31 777 451 B de WS medio (PB 9 937 579 B), también peor. El perfil release es el ganador y se conserva.
- Peldaño 2 (capas/puntos de curva): pendiente de evaluar si el peldaño 1 no basta.
- Peldaño 3 (FPS 30→20): pendiente.
- Peldaños 4-9: solo si persiste el exceso; registrar antes/después y conservar lo que ayude.

## Notas

- `K32EmptyWorkingSet` no se usa en estado normal: recortaría el contador sin reducir la memoria real. Minimizar mantiene el working set (no se observa liberación automática).
- La app permanece viva >3 min con el selector inline; el crash P0 del popup (Option::unwrap en el código de foco generado por Slint) desapareció.
- Latencia objetivo ≤40 ms: el HUD informa ≈38 ms; no se ha medido por loopback de audio.
