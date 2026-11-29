# Cambios

## Auditoría, sin publicar

El binario de `dist/Auditoria-GNU/` es de auditoría, no oficial. La validación de CI con MSVC sigue pendiente.

- CI y release usan MSVC x64 con CRT estático y un solo artefacto, sin controlador empaquetado.
- Los botones de VB-CABLE remiten a la guía oficial. El auxiliar elevado queda desactivado hasta completar la validación manual.
- La biblioteca de presets guarda mediante un temporal y conserva una copia si el archivo está dañado.
- Los scripts de humo vigilan el registro real de fallos; las operaciones de VB-CABLE comparten una exclusión independiente de la ventana.
- Los paneles de configuración y presets admiten navegación de vuelta por teclado; se ajustaron controles y contraste sin cambiar los temas.
