# Línea base de la auditoría

Rama: `correcciones-auditoria`. Estado recibido: `4598b88`. Los números de línea remiten a ese commit; la tabla describe lectura estática salvo cuando se indica otra prueba.

| ID | Estado inicial | Evidencia |
|---|---|---|
| E01 | Confirmado | `src/cable/install.rs:283,327,358`: ejecución de copia persistida y ruta de desinstalación tomada de un archivo. |
| E02 | Confirmado | `src/cable/install.rs:121,323` y `src/cable/download.rs:198`: nombre parcial y hash no obligatorio. |
| E03 | Confirmado | `.github/workflows/ci.yml:33`, `release.yml:19,42`: feature inexistente y dos archivos esperados. |
| E04 | Confirmado parcialmente | `rust-toolchain.toml:2` selecciona GNU, `.cargo/config.toml:1` y `README.md:41` apuntan a MSVC. Rustup de esta máquina sí acepta el archivo recibido. |
| E05 | Confirmado | `build.rs:12` duplica el icono normal. |
| E06 | Confirmado | `tools/smoke-theme.ps1:17` y `tools/stress-crash.ps1:17` no vigilan la ruta que usa `src/main.rs:36`. |
| E07 | Confirmado | `src/presets.rs:308`: escritura directa. |
| E08 | Confirmado | `src/ui/mod.rs:1020,1069`: el indicador de presentación también controla la concurrencia. |
| E09 | Confirmado | `src/cable/download.rs:55`: busca en el directorio actual. |
| E10 | Confirmado por código, no por medición de contraste | `src/ui/controls.slint`: ramas Gamer y Cut preceden a `primary`. |
| E11 | Confirmado | `src/ui/cyber-controls.slint`: el foco y el ratón no consultan `enabled`. |
| E12 | Confirmado | `src/ui/app.slint`: Esc solo cierra el desplegable; `src/ui/mod.rs:766` escucha un callback sin emisor de producción. |
| E13 | Riesgo confirmado; alcance no medido | `src/ui/app.slint`: Avanzado recorta el contenido y no tiene desplazamiento. |
| E14 | Confirmado por estructura | `src/ui/app.slint:579`: el aviso de instalación no captura entrada. |
| E15 | Confirmado | `src/ui/controls.slint:157,169`: el control asigna `checked` por su cuenta. |
| E16 | Confirmado | `src/ui/mod.rs:1177`: la rama de error llega al cierre. |
| E17 | Confirmado | `src/dsp/mod.rs:131–150`: setters sin guardas de rango o índice. |
| E18 | Confirmado | `src/ui/plot.rs:45`: resta dos a la longitud antes de indexar, sin guarda. |
| E19 | Confirmado | `config.toml:14`, archivo local ignorado; comparar los puntos de código con `config.example.toml`. |
| E20 | Confirmado | `src/ui/mod.rs:243–254`: mensaje manual tras programar reintento. |
| E21 | Confirmado | `src/ui/mod.rs:1075–1103` y `src/cable/install.rs:238`: sin confirmación y resolución de `shutdown.exe` por nombre. |
| E22 | Confirmado | `src/cable/download.rs:89–225`: argumentos, selección de enlace y carpetas de descarga. |
| E23 | Confirmado | `src/ui/app.slint:662`: texto negro fijo sobre el acento. |
| E24 | Confirmado en capturas anteriores | `src/ui/select.slint`: fondo Cut dibujado solo con `Path`; `draw_path` del renderer software 1.13.1 no lo pinta. |
| E25 | Causa confirmada por código; no reproducido aquí | `src/cable/install.rs:283–327`: se separa el ejecutable de los archivos del paquete antes de lanzarlo. |

La primera ejecución de línea base pasó `fmt`; Clippy y `test` se detuvieron al cargar `app.slint` en una copia temporal incompleta. Eso no es un fallo confirmado del código recibido. La ronda visual anterior ejecutó los 41 tests con GNU; no equivale a una ejecución MSVC de esta auditoría.

## Avance

- Fase 1 (`b366299`): CI y release seleccionan MSVC x64 y publican un solo ejecutable. `fmt`, Clippy y 41 pruebas (un benchmark ignorado) pasaron con GNU en Windows. Clippy y test con MSVC no llegaron al proyecto: falta `link.exe`. No se ejecutó GitHub Actions ni se retiraron features de Windows sin esta comprobación.
- Fase 2 parcial: hash fijo obligatorio antes de extraer, nombres de firmante exactos en el flujo de instalación, ZIP local solo junto al EXE o en su `vendor/vbcable`, descargas HTTPS acotadas y limpieza de temporales. No se ha probado el firmante del ZIP oficial ni se ha ejecutado UAC.
- Fase 2a (`8bb9ecd`): eliminada la ejecución de copias persistidas y de rutas de desinstalación leídas de `%APPDATA%`. Los botones remiten a VB-Audio. El reinicio pide confirmación y usa `shutdown.exe` desde System32. Pasaron formato, Clippy y 43 pruebas con GNU; no se ejecutó el reinicio.
- Fase 2b (`664f37f`): auxiliar que valida el token, crea staging en ProgramData, verifica y extrae el ZIP completo, y conserva la carpeta hasta que termina el proceso. Pasaron formato, Clippy y 47 pruebas con GNU. `tar.exe` conservó una subcarpeta en una prueba sintética. No se verificaron Authenticode, DACL efectiva ni UAC con el paquete oficial. La integración sigue desactivada; no se ha comprobado E25 con un controlador real.
- Fases 3 y 4 (`355f5da`, `c363780`): cada una pasó formato, Clippy y 50 pruebas con GNU, con el benchmark ignorado. Una primera versión del marco nine-slice de E24 falló en el renderer software; se sustituyó por un rectángulo de borde simple.
- Fase 5 (`d43ad9c`): 69 parches archivados, comprobación de UTF-8 activa y README revisado. Se conservaron los CSV de igual nombre porque sus hashes difieren. Se pospusieron la deduplicación de capturas y el resto de código muerto.

## Estado por hallazgo

| ID | Estado de entrega |
|---|---|
| E01 | Mitigado: sin elevación integrada en la distribución actual. Auxiliar protegido implementado, sin validación manual. |
| E02 | Endurecido: hash obligatorio y nombre exacto. Falta comprobar el certificado del paquete oficial en Windows. |
| E03 | Corregido en el workflow; no se ejecutó CI remoto. |
| E04 | Configuración alineada a MSVC; compilación nativa MSVC bloqueada por falta de `link.exe`. |
| E05 | Corregido en recursos; icono de bandeja pendiente de prueba visual nativa. |
| E06 | Corregida la ruta y el filtro temporal de los dos scripts; falta ejecutar humo nativo. |
| E07 | Guardado y recuperación corregidos; prueba con biblioteca dañada y temporal huérfano. |
| E08 | Exclusión independiente del overlay; prueba de adquisición de la exclusión, no UAC simultáneo. |
| E09 | Búsqueda limitada a rutas junto al EXE. No se ejecutó descarga oficial en esta ronda. |
| E10 | Primario Cut/Gamer usa acento con texto adaptado; falta medir todas las combinaciones de color. |
| E11 | `enabled` aplicado a teclado, ratón y acción accesible; no probado con lector de pantalla. |
| E12 | Esc comprobado por evento Slint en Avanzado. Presets, Alt+← y retorno de foco nativo pendientes. |
| E13 | Avanzado desplazable por Flickable y teclas de página; accesibilidad completa a 820×540 pendiente de Windows real. |
| E14 | Scrim y aislamiento de vistas implementados. Falta comprobar el ciclo de Tab en los tres overlays. |
| E15 | Los toggles ya no rompen su binding; rechazo de hotkey y autoinicio pendiente de prueba nativa. |
| E16 | El cierre conserva la ventana si falla la bandeja; no se inyectó un fallo de Explorer. |
| E17 | Setters acotados, con prueba de valores no finitos e índices inválidos. No cambió `Processor::push`. |
| E18 | Guarda para respuesta de EQ con menos de dos valores. |
| E19 | Configuración local corregida, excluida de Git y prueba de codificación de fuentes activas. El redondeo TOML se pospuso. |
| E20 | Se muestra el próximo intento; desconexión de USB no probada. |
| E21 | Confirmaciones y ruta de sistema implementadas; no ejecutadas. Los botones de VB-CABLE siguen sin elevar. |
| E22 | Descargas HTTPS con límites, validación de argumentos y limpieza; prueba unitaria del selector de nombres. |
| E23 | Texto resaltado usa luminancia del acento; contraste de todas las variantes no medido en esta ronda. |
| E24 | Fondo y borde dibujados sin `Path`; pasan las pruebas del renderer software. |
| E25 | Mitigado mediante guía manual; el auxiliar preserva el árbol y exige INF/CAT/SYS. Falta instalación real. |

En una terminal de desarrollador de Visual Studio con la carga de trabajo C++ y Windows SDK, ejecutar:

```powershell
rustup override set stable-x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Las pruebas nativas pendientes están en [manual-windows-checklist.md](manual-windows-checklist.md). La cadena de validación no se sustituye por una prueba sintética de ZIP ni por un build GNU.

Verificación final del código `1913311` en Windows con GNU: formato, Clippy con `-D warnings`, 51 pruebas aprobadas (un benchmark ignorado) y build release pasaron. Copia local: `dist/Auditoria-GNU/MicForge.exe`, 8.016.384 bytes, SHA-256 `8EE62E4E5D4907C6027471005E53A0ACB9257C3510AEB6105B9D8C4B968A6101`. No se reemplazó el binario histórico ni se publicó un release oficial MSVC.

## Contraste de la ronda de cierre (E10 y E23)

Peor resultado por variante entre sus acentos disponibles, calculado sobre los colores opacos que consumen los controles. La prueba `wcag_primary_and_highlight_contrast_in_every_variant` falla si una combinación da menos de 4,5:1.

| Variante | Primario | Ítem resaltado |
|---|---:|---:|
| Pizarra | 7,258:1 | 5,021:1 |
| Cálido | 6,891:1 | 8,167:1 |
| Night City | 4,602:1 | 4,602:1 |
| Edgerunners | 5,847:1 | 5,847:1 |
| RGB | 18,636:1 | 18,636:1 |
| Matrix | 16,268:1 | 16,268:1 |
| Sangre | 5,941:1 | 5,941:1 |
