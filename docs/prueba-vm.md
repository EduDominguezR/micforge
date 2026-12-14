# Guion de Prueba en VM Limpia con Instantánea (MicForge)

**Objetivo**: Validar el flujo completo de instalación y configuración automática en Windows 10/11 limpio antes de distribuir.
**Requisito previo**: Crear una instantánea (`Snapshot 0 — Windows limpio sin VB-CABLE ni EAPO`).

> [!IMPORTANT]
> Si en la VM no aparece **"CABLE Input"** tras instalar VB-CABLE, activa una **tarjeta de sonido virtual** en los ajustes de la VM (p. ej. Intel HD Audio / AC'97) y repite la detección.

| Paso | Acción | Resultado esperado | Qué anotar si difiere |
| :--- | :--- | :--- | :--- |
| **1. Arranque inicial** | Abrir `micforge.exe` | Aparece el asistente de consentimiento con `[x] VB-CABLE`, `[ ] Confiar en editor VB-Audio` (desmarcado) y EAPO visible pero desactivado con su motivo si no se ha verificado Fase 0. | Si no aparece el asistente o aparece EAPO marcado por defecto. |
| **2. Consentimiento y UAC** | Pulsar **"Instalar y configurar todo"** | Se muestra **1 solo diálogo UAC** (`--elevated-step VbCableInstall`). | Si pide UAC más de una vez o falla la elevación. |
| **3. Diálogo del driver** | Esperar descarga e instalación | Windows puede mostrar el diálogo de seguridad del driver VB-Audio; el asistente lo espera sin bloquearse. | Código de salida de `VBCABLE_Setup_x64.exe` o si `-i -h` falla y reintenta visible. |
| **4. Reinicio y reanudación** | Si Windows pide reinicio | Cuenta atrás de 15 s con botón **"Cancelar"**. Tras reiniciar, MicForge arranca solo (`RunOnce --post-reboot`). | Si no se registra `RunOnce` o no reanuda tras iniciar sesión. |
| **5. Detección y autoconfig** | Tras instalar / reiniciar | `CableState::Ready`. Micrófono = predeterminado (nunca `CABLE Output`), salida = `CABLE Input`, preset `"Mic bajo (boost)"`, música = salida predeterminada. | Dispositivo seleccionado incorrectamente o preset no aplicado. |
| **6. Pantalla final** | Ver pantalla **"Listo"** | Muestra la instrucción de elegir `"CABLE Output"` en Discord/OBS y el botón **"Abrir Sonido"**. Al cerrar, no vuelve a salir en el siguiente arranque. | Si el asistente reaparece con todo instalado. |
| **7. Desinstalación** | Pulsar desinstalar cable | Ejecuta el desinstalador propio de VB-CABLE, revierte el certificado si se instaló y limpia `%ProgramData%\MicForge\staging`. | Si quedan restos en `TrustedPublisher` o en `staging`. |

## Casos de fallo a comprobar
- **UAC cancelado**: el asistente vuelve al estado de consentimiento sin marcar `completed`, sin dejar procesos colgados ni archivos en `staging`.
- **Sin internet**: `curl.exe` falla cerrado, no se ejecuta ningún instalador, `staging` se limpia y se muestra el error al usuario.
- **Reinicio cancelado**: pulsar **"Cancelar"** detiene la cuenta atrás de 15 s y permite reiniciar manualmente más tarde.
