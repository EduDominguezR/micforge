# Seguridad de los instaladores de componentes

La instalación automática de VB-CABLE y Equalizer APO está desactivada. El asistente orienta hacia las páginas oficiales y comprueba la configuración existente. La exención de una VM limpia para VB-CABLE no exime las comprobaciones previas a la elevación.

## VB-CABLE Pack 45

| Comprobación estática | Resultado |
|---|---|
| [ZIP oficial](https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip), SHA-256 | `b950e39f01af1d04ea623c8f6d8eb9b6ea5c477c637295fabf20631c85116bfb` |
| `VBCABLE_Setup_x64.exe`, Authenticode | `Valid`, `BUREL VINCENT Entrepreneur individuel` |
| Certificado DER, SHA-256 | `6c37d5dda6b7e880b38339e233689c302e7d26ccfdac019b3c3f4bd16330a794` |
| Instalador x64, SHA-256 | `734c35dfa6d98f48782a451633ceb471166ec70d60482fd89a1123d0ee3c4f41` |

En la ronda 1 el código intentaba crear staging protegido sin privilegios y el auxiliar elegía la fase más reciente. Solo volvía a verificar el instalador y la desinstalación preparaba el paquete después de elevar. La sección de ronda 2 explica cómo cambió ese flujo y qué impide habilitarlo.

## Equalizer APO 1.4.2

La descarga desde la [página oficial](https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download) dio 11.980.366 bytes y SHA-256 `7403be7427bbe1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa`. Authenticode: `NotSigned`. El asistente solo lee si la salida física activa tiene registro de APO. Esto no mide si se está procesando el audio.

## Defender

El 29/12/2026 se escanearon el ZIP oficial, los tres EXE extraídos de VB-CABLE, el EXE de Equalizer APO y el directorio de muestras completo. Los seis escaneos terminaron con código 0 y sin amenazas. Los 13 `DetectionID` eran los mismos antes y después. Registros: `%TEMP%\opencode\micforge\defender-paquetes-{scan,antes,despues}.txt`.

## Ronda 2

Las descargas oficiales dieron los mismos SHA-256. El certificado x64 de VB-CABLE fue `Valid` y conservó la huella DER indicada arriba. Equalizer APO llegó por HTTPS al espejo `cfhcable.dl.sourceforge.net`; Windows devolvió `NotSigned`. Su suma de 64 dígitos está ahora en `versions.toml` para identificar la muestra. No se verificó una interfaz de registro soportada ni una firma para elevar ese instalador; la instalación y el registro siguen guiados.

Para VB-CABLE se sustituyó la búsqueda por fecha por un identificador hexadecimal exacto. El proceso sin privilegios pre-verifica ZIP y firma y prepara un inventario. El auxiliar copia el ZIP correspondiente a una carpeta nueva con descriptor para SYSTEM y Administradores, comprueba el pin del ZIP, extrae de nuevo y coteja todos los hashes contra el inventario inmediatamente antes de ejecutar. El inventario no sustituye el pin: el ZIP de origen es la fuente de los archivos de la fase protegida. Tanto instalar como desinstalar usan la misma verificación.

VB-CABLE sigue desactivado: queda sin demostrar que el ejecutable elevado proceda de una ubicación protegida contra sustitución por el usuario que inicia la operación. Tampoco se probó la DACL efectiva del auxiliar en ejecución real. El traspaso usa el directorio temporal de la cuenta: con credenciales de otro administrador no se ha establecido que ambos procesos resuelvan la misma raíz. La prueba de VM limpia de instalación está dispensada; estas comprobaciones de la frontera con el auxiliar no lo están.
