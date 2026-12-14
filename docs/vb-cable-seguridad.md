# VB-CABLE: condición para reactivar el auxiliar

El auxiliar sigue desactivado. Para instalar VB-CABLE, MicForge remite a la guía oficial.

El flujo actual eleva primero el auxiliar de MicForge. Ya elevado, copia o descarga el ZIP en una carpeta protegida de `ProgramData`, comprueba su SHA-256, extrae el paquete completo y verifica la firma del instalador antes de ejecutarlo. El EXE se ejecuta desde la carpeta que contiene los `.inf`, `.cat` y `.sys`; así se evita el fallo «Missing inf» al separar el EXE del paquete.

Antes de reactivar:

1. Comprobar el SHA-256 fijado del ZIP y la firma y el firmante del instalador en el proceso sin privilegios, antes de solicitar elevación. Definir qué hacer cuando Windows no puede consultar la revocación.
2. Reservar la elevación para ejecutar el instalador previamente verificado desde una carpeta de `ProgramData` sin acceso de escritura para usuarios normales. La transferencia al directorio protegido debe preservar la identidad de los archivos: volver a comprobarlos allí antes de ejecutarlos y rechazar sustituciones. Conservar la carpeta completa y usar rutas absolutas.
3. Validar en una VM limpia la instalación, desinstalación, cancelación de UAC, reinicio y rechazo de paquetes alterados. No activar el auxiliar hasta completar esas pruebas.
