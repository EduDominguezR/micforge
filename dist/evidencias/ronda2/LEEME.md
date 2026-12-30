# Evidencia de ronda 2

- `final-tests-*.txt` y `final-scan-*.txt`: suite GNU de cierre y escaneo exacto.
- `paquetes.sha256` y `paquetes-scan.txt`: muestras oficiales, sin ejecución. Los detalles de firma figuran en `docs/vb-cable-seguridad.md`.
- `ventana-debug.txt`, `ciclos-debug.txt` e `instancia-propia.txt`: ensayos nativos con `--aislado`. No son mediciones A/B de release.
- `goertzel-opt.txt`: comparación de las funciones del espectro en un ejecutable sintético optimizado.
- `guardas.txt`, `r2-auditoria-wip-preservacion.txt` y `publicacion-intacta.sha256`: verificación de los cambios permitidos y preservación de lo publicado.
- `reposo-ab/`, `soak-900-reposo-msvc/` y `ciclos-release/`: muestras y resultados de MSVC release con motor apagado.
- `candidato-no-publicado/`: ZIP portable y de fuentes con sus sumas. Se conservan para revisión, separados de lo publicado.
- `pe-msvc-manifiesto.txt`, `portable-final-nativo.txt` y `candidato-final-scan.txt`: manifiesto PE y verificaciones del portable.
- `limpieza.txt`: espacio inicial, mínimo observado, medición final y diferencia respecto al objetivo.
