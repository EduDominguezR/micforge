# Cambios

## Sin publicar

- El pulido visual unifica los tokens de color, foco y espaciado. La insignia del tema ya no comparte espacio con el título, y los deslizadores horizontales de Cyberpunk y Gamer tienen un relleno sólido.
- Presets separa el perfil actual, la gestión de la biblioteca y las operaciones con archivos. Los siete perfiles de micrófono de fábrica conservan el perfil de EQ seleccionado y sus cinco ganancias. Los perfiles de usuario solo incorporan EQ si se guarda explícitamente.
- Ajustes avanzados y Presets comparten una barra que cambia con el tema y aparece cuando el contenido desborda. En Avanzado, «Volver» queda fijo y Tab desplaza el panel para mostrar el control enfocado.
- El código activo está en OneDrive; los artefactos locales se guardan en `C:\mfbuild\target`. Véase [compilación y herramientas](tools/README.md).

## Auditoría, sin publicar

El binario de `dist/Auditoria-GNU/` es de auditoría, no oficial. La validación de CI con MSVC sigue pendiente.

- CI y release usan MSVC x64 con CRT estático y un solo artefacto, sin controlador empaquetado.
- Los botones de VB-CABLE remiten a la guía oficial. El auxiliar elevado queda desactivado hasta completar la validación manual.
- La biblioteca de presets guarda mediante un temporal y conserva una copia si el archivo está dañado.
- Los scripts de humo vigilan el registro real de fallos; las operaciones de VB-CABLE comparten una exclusión independiente de la ventana.
- Los paneles de configuración y presets admiten navegación de vuelta por teclado; se ajustaron controles y contraste sin cambiar los temas.
