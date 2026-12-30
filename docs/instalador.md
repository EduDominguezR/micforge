# Instalador de MicForge

`tools\crear-instalador.ps1` prepara los ZIP del candidato en `%TEMP%\opencode\micforge\candidato-*`.
Con `-WithInstaller` también compila el instalador de Inno Setup 6 en esa carpeta.

## Instalador

- Instala en `%LOCALAPPDATA%\Programs\MicForge` sin administrador.
- Crea accesos directos en el menú Inicio y, opcionalmente, en el escritorio.
- La tarea opcional "Iniciar con Windows" escribe `HKCU\...\Run` con
  `MicForge.exe --autostart` (sin elevación).
- No incluye VB-CABLE ni Equalizer APO. El asistente comprueba su configuración
  y enlaza a las páginas oficiales para la instalación manual.
- El desinstalador conserva `%APPDATA%\MicForge` salvo que el usuario responda
  Sí a la pregunta expresa de borrar configuración y presets.

Inno Setup 6: https://jrsoftware.org/isdl.php

## SmartScreen

Un instalador y un ejecutable sin firma muestran el aviso de SmartScreen
("Windows protegió tu PC"). Para evitarlo hace falta un certificado de firma de
código (EV o estándar con reputación) y firmar `MicForge.exe` y el instalador:

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /a MicForge.exe
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /a MicForge-Setup-0.1.0.exe
```

No se ha probado en una VM limpia ni se ha firmado en este cierre.
