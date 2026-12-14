# Línea base de rendimiento de la interfaz

Windows, debug GNU en modo ligero, Slint 1.13.1 con renderer software. Código base: `37046cf`. Las sondas viven fuera del repositorio en `C:\mfbuild\medicion-ui`; no forman parte de MicForge.

## Proceso completo

`Get-Process` tomó 60 muestras, una por segundo y después de cuatro segundos de estabilización, por cada par de tema y estado del motor. CPU es el porcentaje de un núcleo. Working Set y Private Bytes se indican en MiB; los valores son promedios. Se usó un `APPDATA` aislado, razer → CABLE Input, sin monitor ni captura de CABLE Output.

| Tema | Motor | CPU | Working Set | Private Bytes |
| --- | --- | ---: | ---: | ---: |
| Aura | Detenido | 0,235 % | 40,602 | 10,632 |
| Cyberpunk | Detenido | 0,394 % | 41,340 | 10,785 |
| Gamer | Detenido | 0,339 % | 42,245 | 12,312 |
| Aura | Activo | 126,105 % | 42,233 | 11,162 |
| Cyberpunk | Activo | 121,505 % | 43,935 | 11,333 |
| Gamer | Activo | 121,955 % | 44,531 | 12,550 |

La CPU del motor activo incluye todos los hilos, no permite atribuir el consumo a la interfaz y no se extrapola a release.

## Cadencia y redibujos

Ventana separada de aproximadamente 10 s, con el binario instrumentado. `frame` incluye los medidores, estado y actualización visual. `health` es la revisión de motor de Windows; no hay un temporizador periódico de bandeja aparte. `RedrawRequested` cuenta solicitudes recibidas por Winit, no superficies presentadas ni píxeles que hayan cambiado.

| Tema | Motor | `frame`/s | `health`/s | Redibujos solicitados/s |
| --- | --- | ---: | ---: | ---: |
| Aura | Detenido | 9,70 | 2,00 | 1,20 |
| Cyberpunk | Detenido | 14,80 | 2,00 | 0 |
| Gamer | Detenido | 9,90 | 2,00 | 0 |
| Aura | Activo | 6,35 | 1,59 | 6,35 |
| Cyberpunk | Activo | 4,29 | 1,50 | 4,19 |
| Gamer | Activo | 3,83 | 1,57 | 3,83 |

Intervalos nominales: `frame` 33 ms con audio o efectos activos, 67 ms en Cyberpunk detenido y 100 ms en otros temas detenidos. `health`: 500 ms. La cadencia real con audio quedó por debajo de la nominal en debug.

## Animaciones declaradas

| Archivo y línea | Propiedad | Duración | Disparador |
| --- | --- | ---: | --- |
| `aero-deck.slint:176` | Fondo reactivo | 300 ms | Escalón de energía y color secundario |
| `aero-deck.slint:252` | Posición y fondo de MIC KILL | 100 ms | Pulsación, mute o tema |
| `controls.slint:56` | Fondo del botón | 130 ms | Pulsación, hover, habilitación o tema |
| `controls.slint:171` | Fondo de interruptor | 120 ms | Estado del interruptor y tema, si cambia el fondo ligado |
| `controls.slint:189` | Posición del tirador | 150 ms | Estado del interruptor |
| `slider.slint:92` | Ancho del tirador vertical | 160 ms | Interacción |
| `studio-deck.slint:16` | Fondo de panel | 380 ms | Cambio de paleta |
| `studio-deck.slint:121` | Fondo de segmentos del medidor | 115 ms | Nivel, mute o tema |
| `studio-deck.slint:162` | Fondo del control de mute | 150 ms | Pulsación o tema |

Ninguna es un bucle autónomo. Las del medidor Aura y fondo Gamer pueden reiniciarse con señal cambiante. Los redibujos observados en Aura en reposo no se atribuyen a una animación concreta con estos contadores.

## Cambio de tema, variante y acento

Diez repeticiones de cada transición con el motor detenido, en una ventana de 960×620 lógicos (1200×775 físicos con DPI al 125 %), renderer software y debug GNU. Todos los tiempos están en milisegundos y son medianas. «Clic→fotograma» va desde la pulsación hasta el callback posterior al primer `RedrawRequested`; su máximo aparece en la última columna. «Resto a fotograma» es el tramo desde el final de `apply_pending` hasta ese callback.

| Cambio | Paleta y setters | Arte | `theme::apply` | `eq_curve` | `baseline` | Presets | Total UI | Resto a fotograma | Clic→fotograma | Máximo |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aura V0→V1 | 0,33 | 0,99 | 1,43 | 9,43 | 4,66 | 0,14 | 15,65 | 193,0 | 195,7 | 214,9 |
| Aura V1→V0 | 0,32 | 1,00 | 1,42 | 9,63 | 4,68 | 0,14 | 15,87 | 195,3 | 198,1 | 220,1 |
| Aura acento 0→1 | 0,23 | 0,00 | 0,33 | 9,44 | 4,71 | 0,13 | 14,66 | 194,4 | 197,1 | 206,1 |
| Aura acento 1→0 | 0,24 | 0,00 | 0,34 | 9,50 | 4,68 | 0,15 | 14,83 | 193,0 | 195,8 | 219,5 |
| Aura→Cyberpunk | 0,58 | 0,97 | 1,64 | 4,83 | 4,68 | 0,12 | 11,32 | 309,5 | 312,2 | 380,1 |
| Cyberpunk→Edgerunners | 0,53 | 0,93 | 1,56 | 4,83 | 4,79 | 0,13 | 11,45 | 363,8 | 367,0 | 389,1 |
| Edgerunners→Night City | 0,56 | 1,02 | 1,68 | 4,90 | 4,81 | 0,14 | 11,53 | 292,5 | 295,9 | 357,0 |
| Cyberpunk→Gamer | 0,58 | 0,83 | 1,52 | 9,61 | 4,66 | 0,13 | 15,92 | 363,2 | 366,6 | 420,3 |
| Gamer V0→V1 | 0,31 | 0,81 | 1,20 | 9,62 | 4,65 | 0,14 | 15,70 | 281,9 | 285,2 | 303,8 |
| Gamer V1→V0 | 0,31 | 0,79 | 1,18 | 9,79 | 4,65 | 0,14 | 15,91 | 280,3 | 283,8 | 318,6 |
| Gamer→Aura | 0,65 | 0,98 | 1,72 | 9,21 | 4,61 | 0,13 | 15,60 | 279,2 | 282,4 | 285,9 |

«Paleta y setters» incluye crear o destruir el deck al cambiar `theme-index`. La primera fila tuvo un máximo atípico de 10,57 ms en ese tramo; la mediana no se movió. Ningún caso baja de 150 ms en debug: las medianas quedan entre 195,7 y 367,0 ms, y el 92–96 % del tiempo está después de `apply_pending`, en la preparación del fotograma.

## Qué se recrea y qué se carga

`app.slint` selecciona el deck mediante tres ramas `if theme-index == N`. Cambiar de tema sustituye el deck; cambiar solo la variante o el acento conserva su rama, aunque puede cambiar subárboles internos. El Rust generado por Slint declara 43 nodos `Item` y 33 entradas `DynamicTree` para Aura; 57 y 46 para Cyberpunk; 68 y 33 para Gamer. Los bucles visibles añaden al menos 36 instancias en Aura, 31 en Cyberpunk y 65 en Gamer. No se instrumentó el contador interno de instancias de Slint, así que estos números describen la estructura generada, no garantizan el total materializado: cada entrada dinámica puede crear cero, uno o varios elementos. El coste medido de crear el deck está dentro de «Paleta y setters»: 0,23–0,65 ms.

En la distribución medida no hay arte externo junto al EXE. `refresh_art` alimenta el analizador SVG con los recursos embebidos: 249 B para Aura, 315 B para Night City, 299 B para Edgerunners y 238 B para Gamer. Se vuelve a analizar el SVG en cada cambio de tema o variante, sin leer archivos de imagen del disco; sí se comprueba la existencia de candidatos externos. Un cambio exclusivo de acento analiza 0 B. En una instalación con arte externo, `load_from_path` pasa por la caché de Slint, por lo que solicitarlo no implica necesariamente volver a leer y decodificar el fichero. Los bytes citados son de entrada SVG, no memoria de rasterización.

## Cómo se mide el cambio

La sonda usa `Instant` en el evento de entrada de Winit y en `apply_pending`. El intervalo de interfaz acaba al ejecutar un callback diferido tras el primer `RedrawRequested` posterior al cambio. El backend software procesa `draw()` en ese evento antes del callback: el valor incluye cola de eventos y dibujo, pero no certifica cuándo el compositor mostró los píxeles. Tampoco mide el final de una animación. Por separado se cronometran paleta y setters, arte, `eq_curve`, `baseline` y `refresh_presets`.

La matriz distingue siete casos: tres cambios entre temas, una variante por tema y un acento en Aura. Las selecciones inversas dentro de cada tema devuelven la matriz a un estado conocido. La sonda verifica los índices persistidos después de cada clic; una pasada interrumpida no se mezcla con la serie completa.

Los datos brutos, los binarios de comparación, los scripts y el parche reaplicable de instrumentación (`sondas-rendimiento.patch`) están en `C:\mfbuild\medicion-ui`. El repositorio solo conserva este informe. El `micforge.exe` de `C:\mfbuild\target\debug` volvió a ser el binario sin instrumentar y coincide en SHA-256 con la copia de referencia.

## Lectura

- El cambio de tema no pierde el tiempo en la lógica de Rust: `theme::apply` tarda 0,3–1,7 ms y el conjunto de `apply_pending` 11,3–15,9 ms.
- `eq_curve` es el mayor coste interno (4,8–9,8 ms) y se recalcula también cuando solo cambia el acento. `baseline` añade otros 4,6–5,5 ms con el motor detenido. Juntos explican casi todo el trabajo previo al fotograma.
- `refresh_presets` no llega a 0,3 ms; no justifica una optimización por sí solo.
- El arte se vuelve a analizar en cada cambio de tema o variante, pero son 238–315 B de SVG embebido y 0,8–1,0 ms. No hay lectura de imágenes desde disco en esta distribución.
- El coste dominante es el primer fotograma: 193–364 ms. Optimizar solo la lógica de `apply_pending` ahorraría como mucho 11–16 ms y no alcanzaría el objetivo de 150 ms en debug.
- Con el motor activo, la interfaz completó 3,8–6,3 ciclos por segundo frente a los 30 nominales, y el proceso consumió 1,22–1,26 núcleos. La medición no separa hilo de audio e interfaz; el tamaño del fotograma es coherente con ese límite.
- En reposo no hay animación continua declarada. Cyberpunk y Gamer pidieron cero redibujos en la última ventana de 10 s; Aura pidió 1,2 por segundo, sin causa atribuida. Los `Timer` de estado siguen a 2 Hz y el de interfaz a 10–15 Hz aunque no haya cambios visibles.
- La latencia se midió con el motor detenido, que es el caso con más trabajo interno (`baseline` solo se ejecuta entonces). No se midió el mismo cambio con audio activo.
- Estas cifras son debug GNU con renderer software. No demuestran el comportamiento en release ni permiten afirmar que el objetivo de 150 ms se incumpla en producción. La Fase 4 queda pendiente de confirmación.
