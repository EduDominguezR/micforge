# Rendimiento en release

Windows 10/11 x64, release GNU (`opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`, `strip`) con Slint 1.13.1 y renderer software. Código base `b00dff7`, el mismo que la [línea base debug](rendimiento-ui-linea-base.md), compilado con las sondas de `C:\mfbuild\medicion-ui` aplicadas al árbol de trabajo y retiradas después. El ejecutable medido pesa 8.795.136 B y usa `SLINT_BACKEND=winit-software`.

## Proceso

`APPDATA` aislado, ventana de 960×620 lógicos (1200×775 físicos con DPI al 125 %) y entrada `Microphone Array (2- Realtek(R) Audio)` hacia `CABLE Input`. No se abrió `CABLE Output` ni se guardó audio. Diez repeticiones por transición con el motor detenido y otras diez con el motor procesando señal. Todos los tiempos están en milisegundos y son medianas.

## Cambio de tema, variante y acento

Motor detenido. `Paleta y setters` incluye crear o destruir el deck; `Total UI` suma los tramos internos.

| Cambio | Paleta y setters | Arte | `theme::apply` | `eq_curve` | `baseline` | Presets | Total UI | Clic→fotograma | Máximo |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aura V0→V1 | 0,09 | 0,42 | 0,58 | 1,94 | 0,26 | 0,03 | 2,81 | 41,2 | 42,6 |
| Aura V1→V0 | 0,10 | 0,43 | 0,60 | 1,94 | 0,26 | 0,03 | 2,83 | 40,9 | 42,2 |
| Aura acento 0→1 | 0,08 | 0,00 | 0,15 | 1,94 | 0,26 | 0,03 | 2,38 | 41,7 | 45,5 |
| Aura acento 1→0 | 0,07 | 0,00 | 0,15 | 1,93 | 0,26 | 0,03 | 2,37 | 40,5 | 41,7 |
| Aura→Cyberpunk | 0,19 | 0,51 | 0,75 | 0,46 | 0,28 | 0,03 | 1,58 | 70,8 | 72,5 |
| Cyberpunk→Edgerunners | 0,19 | 0,51 | 0,75 | 0,50 | 0,30 | 0,04 | 1,59 | 77,0 | 87,6 |
| Edgerunners→Night City | 0,18 | 0,50 | 0,75 | 0,48 | 0,26 | 0,03 | 1,55 | 70,0 | 73,0 |
| Cyberpunk→Gamer | 0,19 | 0,37 | 0,62 | 1,92 | 0,26 | 0,03 | 2,84 | 64,9 | 67,3 |
| Gamer V0→V1 | 0,09 | 0,38 | 0,52 | 1,96 | 0,26 | 0,03 | 2,83 | 63,7 | 70,9 |
| Gamer V1→V0 | 0,09 | 0,38 | 0,53 | 1,96 | 0,26 | 0,03 | 2,79 | 64,2 | 64,7 |
| Gamer→Aura | 0,22 | 0,43 | 0,70 | 1,93 | 0,26 | 0,03 | 2,96 | 45,6 | 47,8 |

Ninguna mediana ni ningún máximo supera 150 ms, así que no se desglosa el fotograma ni se propone optimización de pintado. El coste interno es de 1,55 a 2,96 ms; el resto del clic→fotograma es cola de eventos y dibujo del backend.

## Release frente a debug

Medianas de clic→fotograma por transición.

| Cambio | Debug | Release detenido | Release activo | Aceleración |
| --- | ---: | ---: | ---: | ---: |
| Aura V0→V1 | 195,7 | 41,2 | 38,4 | 4,7× |
| Aura V1→V0 | 198,1 | 40,9 | 38,5 | 4,8× |
| Aura acento 0→1 | 197,1 | 41,7 | 38,6 | 4,7× |
| Aura acento 1→0 | 195,8 | 40,5 | 38,5 | 4,8× |
| Aura→Cyberpunk | 312,2 | 70,8 | 67,6 | 4,4× |
| Cyberpunk→Edgerunners | 367,0 | 77,0 | 58,3 | 4,8× |
| Edgerunners→Night City | 295,9 | 70,0 | 54,0 | 4,2× |
| Cyberpunk→Gamer | 366,6 | 64,9 | 45,5 | 5,6× |
| Gamer V0→V1 | 285,2 | 63,7 | 62,2 | 4,5× |
| Gamer V1→V0 | 283,8 | 64,2 | 60,8 | 4,4× |
| Gamer→Aura | 282,4 | 45,6 | 43,8 | 6,2× |

Con el motor activo las medianas quedan entre 38,4 y 67,6 ms y los máximos entre 39,7 y 74,7 ms. La señal en curso no añade latencia al cambio: el fotograma comparte planificador con los temporizadores de medidores, y el repintado del deck domina igual. El peor caso observado en toda la campaña release fue 87,6 ms (Cyberpunk→Edgerunners, detenido).

## CPU por hilo con el motor activo

Veinte segundos por tema, `GetThreadTimes` por hilo y `psapi` para memoria. `interfaz` es el hilo dueño de la ventana (`main`), `audio` el hilo `MicForge DSP` y `resto` los hilos `cpal_wasapi_in`/`cpal_wasapi_out` y auxiliares. Porcentaje de un núcleo.

| Tema | Motor | Interfaz | Audio | Resto | Proceso |
| --- | --- | ---: | ---: | ---: | ---: |
| Aura | Detenido | 0,16 | 0 | 0 | 0,16 |
| Aura | Activo | 63,81 | 6,79 | 1,02 | 71,46 |
| Cyberpunk | Detenido | 0,31 | 0 | 0 | 0,31 |
| Cyberpunk | Activo | 70,14 | 4,61 | 1,02 | 75,69 |
| Gamer | Detenido | 0,00 | 0 | 0 | 0,00 |
| Gamer | Activo | 82,95 | 3,98 | 0,55 | 87,32 |

El motor cuesta entre 4 y 7 puntos y el resto es repintado de la interfaz a la cadencia de 33 ms. En reposo el proceso queda por debajo de 0,4 puntos.

## Cadencia y redibujos en reposo

Ventana de 20 s tras 12 s de estabilización, con el cursor fuera de la ventana para no disparar efectos de hover.

| Tema | `frame`/s | `health`/s | Redibujos solicitados/s |
| --- | ---: | ---: | ---: |
| Aura | 9,95 | 2,00 | 0 |
| Cyberpunk | 14,80 | 2,00 | 0 |
| Gamer | 9,95 | 2,00 | 0 |

Los 1,2 redibujos/s de Aura en debug no persisten en release: con el cursor fuera de la ventana no hay ninguna solicitud en 20 s en los tres temas. La cifra debug se explica por el cursor sobre el deck al terminar la medición, no por una animación autónoma.

## Cadencia y señal con el motor activo

Sobre `a327c79` se bajó el osciloscopio a 20 fps (dibuja 2 de cada 3 ticks de 33 ms), se cuantizaron los medidores de Gamer a los 24 y 7 pasos que ya pinta `aero-deck.slint` y se quitó el fundido de 300 ms del degradado de su chasis, que reiniciaba a 60 Hz con cada cambio de nivel. El texto sigue a 5 Hz. Las 13 capturas de estado son idénticas píxel a píxel a las del release anterior: en reposo el degradado vale lo mismo, solo desaparece la transición. El ejecutable de esta fase pesa 8.792.064 B.

VB-CABLE dejó de enumerarse en WASAPI tras una actualización del equipo (dos instancias del driver en «Code 10»), así que la señal entró por altavoces y micrófono: ruido blanco constante con la ganancia del DSP a 20 dB, el nivel del protocolo anterior. 60 s por tanda, dos tandas alternadas por tema, porcentaje de un núcleo.

| Tema | Tanda 1 | Tanda 2 | Mediana | p95 | Máximo | Audio | Redibujos/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aura | 17,68 | 14,85 | 16,27 | 29,42 | 39,24 | 2,94 | 61 |
| Cyberpunk | 20,67 | 23,72 | 22,20 | 35,59 | 48,74 | 2,94 | 44–46 |
| Gamer | 17,75 | 20,72 | 19,24 | 32,21 | 49,93 | 2,95 | 38–42 |

Con voz sintetizada en bucle, Gamer queda en 23,76 de mediana, 32,69 de p95 y 38,60 de máximo. El binario del bloque A, con la misma señal y la misma ganancia, daba 35,23 en Gamer (30 s); el release anterior documentado daba 82,95 con señal por cable. La atribución por componentes con `MICFORGE_SONDEO` deja el coste de Gamer en medidores (~6 puntos), osciloscopio y texto el resto.

## Memoria

MiB, promedio de 20 muestras a 1 s.

| Tema | Motor | Working Set | Private Bytes |
| --- | --- | ---: | ---: |
| Aura | Detenido | 25,19 | 9,47 |
| Aura | Activo | 26,45 | 9,87 |
| Cyberpunk | Detenido | 25,14 | 9,17 |
| Cyberpunk | Activo | 26,88 | 9,89 |
| Gamer | Detenido | 26,48 | 10,84 |
| Gamer | Activo | 27,94 | 11,18 |

La referencia release histórica era 25,4 MiB de Working Set y unos 10,3 MiB de Private Bytes. Aura y Cyberpunk detenidos quedan por debajo. Gamer detenido pesa 1,1 MiB más de Working Set y 0,5 MiB más de Private, coherente con su deck mayor (68 nodos `Item` frente a 43 de Aura); el motor activo añade 1,1–1,5 MiB de Working Set y 0,3–0,4 MiB de Private.

Tras cambios de tema seguidos desde Aura, con el motor detenido:

| Momento | Working Set | Private Bytes |
| --- | ---: | ---: |
| Antes | 24,76 | 9,05 |
| Tras 10 cambios | 30,33 | 13,80 |
| 10 s después | 30,33 | 13,80 |
| Tras 20 cambios | 30,28 | 13,68 |
| 30 s después | 30,28 | 13,68 |

El primer recorrido por los tres temas deja 5,5 MiB de Working Set y 4,7 MiB de Private Bytes retenidos, y no los devuelve al quedar en reposo. No crece con los cambios siguientes ni con el tiempo: es una caché de una sola vez (superficies rasterizadas y glifos de los tres decks), no una fuga acumulativa. El coste es un 22 % sobre el Working Set de reposo de Aura. `theme::apply` aporta 0–2 KiB, `eq_curve` 192 KiB y el primer fotograma 0,8–1,9 MiB; el resto es la caché global de Slint. Una caché acotada por tema no se aplica porque Slint no expone forma de vaciarla.

## Decisión

Todas las medianas release quedan entre 38,4 y 77,0 ms, con un máximo de 87,6 ms: por debajo del umbral de 150 ms y sin margen para notar el cambio. No hay Fase 2 ni caché de arte (el SVG embebido cuesta 0,37–0,51 ms por cambio).

La excepción barata prevista —no recalcular `eq_curve` ni `baseline` en un cambio exclusivo de acento— no se aplica porque ambas imágenes llevan el color de acento dentro: `eq_curve` mezcla el acento en Aura (`src/ui/mod.rs:448-462`) y lo usa en los nodos de Gamer, y `baseline` dibuja con el acento (`src/ui/mod.rs:490`). Omitirlas dejaría la curva y la línea del osciloscopio con el color anterior en Aura y Gamer. El ahorro medido sería 2,2 ms de 41,7 ms (5 %), a cambio de un error visual. En Cyberpunk el `eq_curve` es blanco y sí sería prescindible, pero el ahorro de 0,5 ms no compensa la condición extra.

## Límites

La sonda mide desde el evento de entrada hasta el callback posterior al primer `RedrawRequested`; incluye cola de eventos y `draw()` del backend, pero no certifica cuándo presentó el compositor. La CPU por hilo sale de `GetThreadTimes` y la memoria de `GetProcessMemoryInfo`. Los redibujos en reposo se contaron con el cursor fuera de la ventana; con el cursor sobre el deck, los efectos de hover sí generan solicitudes. La campaña de esta fase no repitió la medición de minimizado y bandeja: el temporizador se detiene al minimizar (`src/ui/mod.rs:1754-1756`) y solo se reanuda con la ventana visible y no minimizada (`src/ui/mod.rs:1711-1715`).
