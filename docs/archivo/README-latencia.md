# Instrumentación de latencia archivada

`latencia-instrumentacion.patch` conserva únicamente las diferencias de latencia de la copia anterior.
`src/audio/latency.rs` contiene series preasignadas y calcula media, p50, p99 y máximo fuera de los callbacks.
`src/audio/wasapi.rs` instrumenta captura, reproducción y ocupación de colas; la medición del DSP queda incompleta.
`src/ui/mod.rs` y `src/ui/app.slint` muestran los contadores y distinguen la latencia interna de la medición extremo a extremo.
No se portó: faltan `mod latency` y la conexión de `--selftest-latency`, y hay lecturas de reloj aun sin traza.
Es un respaldo, no un cambio listo para compilar. Un portado requeriría una opción de depuración y no debe alterar la ruta de audio normal.
