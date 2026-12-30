# Línea base de la auditoría

La línea base que sigue se conserva como historial. La revisión FFI de ronda 2 figura al final.

Rama: `correcciones-auditoria`. Estado recibido: `4598b88`. Los números de línea remiten a ese commit; la tabla describe lectura estática salvo cuando se indica otra prueba.

| ID | Estado inicial | Evidencia |
|---|---|---|
| E01 | Confirmado | `src/cable/install.rs:283,327,358`: ejecución de copia persistida y ruta de desinstalación tomada de un archivo. |
| E02 | Confirmado | `src/cable/install.rs:121,323` y `src/cable/download.rs:198`: nombre parcial y hash no obligatorio. |
| E03 | Confirmado | `.github/workflows/ci.yml:33`, `release.yml:19,42`: feature inexistente y dos archivos esperados. |
| E04 | Confirmado parcialmente | `rust-toolchain.toml:2` selecciona GNU, `.cargo/config.toml:1` y `README.md:41` apuntan a MSVC. Rustup de esta máquina sí acepta el archivo recibido. |
| E05 | Confirmado | `build.rs:12` duplica el icono normal. |
| E06 | Confirmado | `tools/smoke-theme.ps1:17` y `tools/stress-crash.ps1:17` no vigilan la ruta que usa `src/main.rs:36`. |
| E07 | Confirmado | `src/presets.rs:308`: escritura directa. |
| E08 | Confirmado | `src/ui/mod.rs:1020,1069`: el indicador de presentación también controla la concurrencia. |
| E09 | Confirmado | `src/cable/download.rs:55`: busca en el directorio actual. |
| E10 | Confirmado por código, no por medición de contraste | `src/ui/controls.slint`: ramas Gamer y Cut preceden a `primary`. |
| E11 | Confirmado | `src/ui/cyber-controls.slint`: el foco y el ratón no consultan `enabled`. |
| E12 | Confirmado | `src/ui/app.slint`: Esc solo cierra el desplegable; `src/ui/mod.rs:766` escucha un callback sin emisor de producción. |
| E13 | Riesgo confirmado; alcance no medido | `src/ui/app.slint`: Avanzado recorta el contenido y no tiene desplazamiento. |
| E14 | Confirmado por estructura | `src/ui/app.slint:579`: el aviso de instalación no captura entrada. |
| E15 | Confirmado | `src/ui/controls.slint:157,169`: el control asigna `checked` por su cuenta. |
| E16 | Confirmado | `src/ui/mod.rs:1177`: la rama de error llega al cierre. |
| E17 | Confirmado | `src/dsp/mod.rs:131–150`: setters sin guardas de rango o índice. |
| E18 | Confirmado | `src/ui/plot.rs:45`: resta dos a la longitud antes de indexar, sin guarda. |
| E19 | Confirmado | `config.toml:14`, archivo local ignorado; comparar los puntos de código con `config.example.toml`. |
| E20 | Confirmado | `src/ui/mod.rs:243–254`: mensaje manual tras programar reintento. |
| E21 | Confirmado | `src/ui/mod.rs:1075–1103` y `src/cable/install.rs:238`: sin confirmación y resolución de `shutdown.exe` por nombre. |
| E22 | Confirmado | `src/cable/download.rs:89–225`: argumentos, selección de enlace y carpetas de descarga. |
| E23 | Confirmado | `src/ui/app.slint:662`: texto negro fijo sobre el acento. |
| E24 | Confirmado en capturas anteriores | `src/ui/select.slint`: fondo Cut dibujado solo con `Path`; `draw_path` del renderer software 1.13.1 no lo pinta. |
| E25 | Causa confirmada por código; no reproducido aquí | `src/cable/install.rs:283–327`: se separa el ejecutable de los archivos del paquete antes de lanzarlo. |

La primera ejecución de línea base pasó `fmt`; Clippy y `test` se detuvieron al cargar `app.slint` en una copia temporal incompleta. Eso no es un fallo confirmado del código recibido. La ronda visual anterior ejecutó los 41 tests con GNU; no equivale a una ejecución MSVC de esta auditoría.

## Avance

- Fase 1 (`b366299`): CI y release seleccionan MSVC x64 y publican un solo ejecutable. `fmt`, Clippy y 41 pruebas (un benchmark ignorado) pasaron con GNU en Windows. Clippy y test con MSVC no llegaron al proyecto: falta `link.exe`. No se ejecutó GitHub Actions ni se retiraron features de Windows sin esta comprobación.
- Fase 2 parcial: hash fijo obligatorio antes de extraer, nombres de firmante exactos en el flujo de instalación, ZIP local solo junto al EXE o en su `vendor/vbcable`, descargas HTTPS acotadas y limpieza de temporales. No se ha probado el firmante del ZIP oficial ni se ha ejecutado UAC.
- Fase 2a (`8bb9ecd`): eliminada la ejecución de copias persistidas y de rutas de desinstalación leídas de `%APPDATA%`. Los botones remiten a VB-Audio. El reinicio pide confirmación y usa `shutdown.exe` desde System32. Pasaron formato, Clippy y 43 pruebas con GNU; no se ejecutó el reinicio.
- Fase 2b (`664f37f`): auxiliar que valida el token, crea staging en ProgramData, verifica y extrae el ZIP completo, y conserva la carpeta hasta que termina el proceso. Pasaron formato, Clippy y 47 pruebas con GNU. `tar.exe` conservó una subcarpeta en una prueba sintética. No se verificaron Authenticode, DACL efectiva ni UAC con el paquete oficial. La integración sigue desactivada; no se ha comprobado E25 con un controlador real.
- Fases 3 y 4 (`355f5da`, `c363780`): cada una pasó formato, Clippy y 50 pruebas con GNU, con el benchmark ignorado. Una primera versión del marco nine-slice de E24 falló en el renderer software; se sustituyó por un rectángulo de borde simple.
- Fase 5 (`d43ad9c`): 69 parches archivados, comprobación de UTF-8 activa y README revisado. Se conservaron los CSV de igual nombre porque sus hashes difieren. Se pospusieron la deduplicación de capturas y el resto de código muerto.

## Estado por hallazgo

| ID | Estado de entrega |
|---|---|
| E01 | Mitigado: sin elevación integrada en la distribución actual. Auxiliar protegido implementado, sin validación manual. |
| E02 | Endurecido: hash obligatorio y nombre exacto. Falta comprobar el certificado del paquete oficial en Windows. |
| E03 | Corregido en el workflow; no se ejecutó CI remoto. |
| E04 | Configuración alineada a MSVC; compilación nativa MSVC bloqueada por falta de `link.exe`. |
| E05 | Corregido en recursos; icono de bandeja pendiente de prueba visual nativa. |
| E06 | Corregida la ruta y el filtro temporal de los dos scripts; falta ejecutar humo nativo. |
| E07 | Guardado y recuperación corregidos; prueba con biblioteca dañada y temporal huérfano. |
| E08 | Exclusión independiente del overlay; prueba de adquisición de la exclusión, no UAC simultáneo. |
| E09 | Búsqueda limitada a rutas junto al EXE. No se ejecutó descarga oficial en esta ronda. |
| E10 | Primario Cut/Gamer usa acento con texto adaptado; falta medir todas las combinaciones de color. |
| E11 | `enabled` aplicado a teclado, ratón y acción accesible; no probado con lector de pantalla. |
| E12 | Esc comprobado por evento Slint en Avanzado. Presets, Alt+← y retorno de foco nativo pendientes. |
| E13 | Avanzado desplazable por Flickable y teclas de página; accesibilidad completa a 820×540 pendiente de Windows real. |
| E14 | Scrim y aislamiento de vistas implementados. Falta comprobar el ciclo de Tab en los tres overlays. |
| E15 | Los toggles ya no rompen su binding; rechazo de hotkey y autoinicio pendiente de prueba nativa. |
| E16 | El cierre conserva la ventana si falla la bandeja; no se inyectó un fallo de Explorer. |
| E17 | Setters acotados, con prueba de valores no finitos e índices inválidos. No cambió `Processor::push`. |
| E18 | Guarda para respuesta de EQ con menos de dos valores. |
| E19 | Configuración local corregida, excluida de Git y prueba de codificación de fuentes activas. El redondeo TOML se pospuso. |
| E20 | Se muestra el próximo intento; desconexión de USB no probada. |
| E21 | Confirmaciones y ruta de sistema implementadas; no ejecutadas. Los botones de VB-CABLE siguen sin elevar. |
| E22 | Descargas HTTPS con límites, validación de argumentos y limpieza; prueba unitaria del selector de nombres. |
| E23 | Texto resaltado usa luminancia del acento; contraste de todas las variantes no medido en esta ronda. |
| E24 | Fondo y borde dibujados sin `Path`; pasan las pruebas del renderer software. |
| E25 | Mitigado mediante guía manual; el auxiliar preserva el árbol y exige INF/CAT/SYS. Falta instalación real. |

En una terminal de desarrollador de Visual Studio con la carga de trabajo C++ y Windows SDK, ejecutar:

```powershell
rustup override set stable-x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Las pruebas nativas pendientes están en [manual-windows-checklist.md](manual-windows-checklist.md). La cadena de validación no se sustituye por una prueba sintética de ZIP ni por un build GNU.

Verificación final del código `1913311` en Windows con GNU: formato, Clippy con `-D warnings`, 51 pruebas aprobadas (un benchmark ignorado) y build release pasaron. Copia local: `dist/Auditoria-GNU/MicForge.exe`, 8.016.384 bytes, SHA-256 `8EE62E4E5D4907C6027471005E53A0ACB9257C3510AEB6105B9D8C4B968A6101`. No se reemplazó el binario histórico ni se publicó un release oficial MSVC.

## Contraste de la ronda de cierre (E10 y E23)

Peor resultado por variante entre sus acentos disponibles, calculado sobre los colores opacos que consumen los controles. La prueba `wcag_primary_and_highlight_contrast_in_every_variant` falla si una combinación da menos de 4,5:1.

| Variante | Primario | Ítem resaltado |
|---|---:|---:|
| Pizarra | 7,258:1 | 5,021:1 |
| Cálido | 6,891:1 | 8,167:1 |
| Night City | 4,602:1 | 4,602:1 |
| Edgerunners | 5,847:1 | 5,847:1 |
| RGB | 18,636:1 | 18,636:1 |
| Matrix | 16,268:1 | 16,268:1 |
| Sangre | 5,941:1 | 5,941:1 |

## Ronda 2: revisión estática de FFI

La tabla identifica los bloques por función y llamada para que se puedan localizar tras cambios de línea. «Prestado» significa que el valor vive hasta que vuelve la llamada y que Win32 no recibe su propiedad, salvo indicación expresa. Los recursos Win32 entregados al proceso se listan con su cierre. Esta lectura no sustituye a la ejecución nativa de todas las ramas de error.

| Bloque | Motivo, propiedad, hilo y cierre | Riesgo o límite |
|---|---|---|
| `music::hooked`: `RegOpenKeyExW` | Clave UTF-16 prestada; salida `HKEY` solo si la apertura de lectura termina correctamente; hilo que consulta el endpoint. | Falta de clave equivale a registro no detectado. |
| `music::hooked`: `RegCloseKey` | Cierra el `HKEY` anterior en la misma función; no se usa tras cerrarlo. | No cierra la constante `HKEY_LOCAL_MACHINE`. |
| `music::subkeys` | La clave y los buffers de 64 UTF-16 viven durante la enumeración; copia nombres antes de soltar el buffer; cierra la clave al salir del bucle. | La lista se limita a lo que devuelve la consulta; no modifica el registro. |
| `music::registry_string` | Ruta, nombre y buffer son del llamante; `RRF_RT_REG_SZ`; llamadas síncronas en el hilo de consulta, sin propiedad transferida. | Limitar longitud al buffer y respetar el terminador es parte del contrato de lectura. |
| `music::registry_dword` | `u32` local y longitud en bytes prestados; `RRF_RT_REG_DWORD` garantiza tipo y contenido. | El valor no se consume si falla la llamada. |
| `ui::native::copy_text` | Hilo de UI; `OpenClipboard` se empareja con `CloseClipboard`. La memoria global se bloquea solo para copiar; `SetClipboardData` toma propiedad en éxito y `GlobalFree` limpia en fallo. | Cambia el portapapeles; las pruebas sin escritorio excluyen la acción real. |
| `ui::native::notify_first_instance` | Clase/título y resultado prestados; `HWND` ajeno no se libera. Mensaje acotado. Si el usuario decide cerrar la otra instancia, `OpenProcess` entrega un handle que se cierra en ambas ramas. | Clase/título no constituyen autenticación del PID. En aislado no se entra en esta ruta si hay otra instancia. |
| `ui::native::Desktop::new` | Hilo de UI; módulo actual prestado; clase y `WNDPROC` vivos durante el proceso; el `HWND` exitoso pertenece a `Desktop`. | Si falla tras registrar la clase, permanece registrada hasta terminar el proceso. |
| `ui::native::Desktop::set_hotkey` | Registra y revierte el atajo en el hilo propietario del `HWND`. El estado cambia solo en éxito. | La tecla es global; no se activa sobre otras aplicaciones durante las pruebas. |
| `ui::native::Desktop::notify_tray_active_once` | `NOTIFYICONDATAW` local con texto acotado; hilo de UI, sin propiedad transferida. | El fallo del globo no altera la propiedad del icono. |
| `ui::native::Desktop::update_icon` | Icono compartido de recurso del módulo, sin `DestroyIcon`; `NOTIFYICONDATAW` prestado; UI; `NIM_DELETE` retira el icono. | Conserva estado si Explorer rechaza el mensaje. |
| `ui::native::Desktop::drop` | Elimina atajo e icono e invalida TLS antes de `DestroyWindow`; corre en el hilo creador. | Los fallos en el cierre de recursos se tratan como mejor esfuerzo y quedan fuera de la prueba de reinicio de Explorer. |
| `ui::native::show_menu` | Menú y submenú creados en UI; etiquetas UTF-16 vivas hasta que la API las copia; el menú raíz se destruye al cerrar. | La propiedad del submenú depende de que se haya adjuntado correctamente. |
| `ui::native::window_proc` | `extern "system"` de Windows en el hilo dueño del HWND. Lee mensajes y sus valores, no punteros recibidos. El mensaje original y sus parámetros se prestan a `DefWindowProcW`. | El código encolado recupera el `Weak` antes de tocar la interfaz, también si la ventana ya se cerró. |
| `setup::run_uac_process` | Rutas y argumentos prestados durante ShellExecute; handle de proceso devuelto se cierra después de la espera y lectura del resultado. No se usa desde `--aislado`. | Elevar por ruta exige confiar en la identidad del EXE; esta frontera no autoriza habilitar el instalador. |
| `ui::attach`: diálogo de instalación VB-CABLE | UTF-16 constantes; hilo de UI; diálogo modal, sin recurso entregado. | Consentimiento antes de arrancar el trabajador. |
| `ui::attach`: diálogo de reinicio | Igual propiedad y vida; se abandona antes de mostrar el diálogo si hay aislamiento. | El diálogo no es una prueba de reinicio real. |
| `ui::attach`: diálogo de desinstalación VB-CABLE | Igual propiedad y vida; aceptación explícita, luego ruta de preparación. | Instalar y desinstalar siguen apagados. |
| `ui::attach`: medidor `K32GetProcessMemoryInfo` | Pseudohandle de proceso sin cierre; tamaño y buffer local de `PROCESS_MEMORY_COUNTERS_EX`; hilo de UI. | No lee los campos si la API falla. |
| `ui::run`: `SPI_GETWORKAREA` | `RECT` local y sin flags de persistencia; hilo de arranque, no cambia la configuración de pantalla. | Un fallo no da datos fiables de un monitor secundario. |
| `diagnostics::attach_console` | Consola del padre o nueva consola; no transfiere buffer ni handle. Se usa en el diagnóstico CLI. | Se excluye del arranque normal silencioso. |
| `diagnostics::alert` | Buffer UTF-16 con terminador vivo hasta volver `MessageBoxW`; hilo del fallo. | Cuadro modal fuera de la secuencia de cierre. |
| `diagnostics::Instance::acquire` | `CreateMutexW` entrega handle del proceso; al detectar otra instancia destruye el guard local y cierra su handle. | Se comparte por sesión; modo aislado no notifica a otra instancia. |
| `diagnostics::Instance::drop` | Cierra una sola vez el handle del mutex, también al retornar por error. | No requiere liberar propiedad del mutex porque no solicita adquisición inicial. |
| `diagnostics::set_autostart`: `RegSetKeyValueW` | Constante `HKEY_CURRENT_USER` no se cierra; buffer del comando prestado hasta devolver; hilo de UI. | La bandera evita entrar antes de leer o escribir la clave. |
| `diagnostics::set_autostart`: `RegDeleteKeyValueW` | Nombre estático y clave raíz prestada. Ausencia de valor es aceptable. | También inaccesible en modo aislado. |
| `audio::wasapi::stop_worker_thread` | El `JoinHandle` conserva el handle nativo durante la espera. Si termina se hace `join`; tras timeout se libera el handle al soltarlo sin crear otro hilo. | Un hilo realmente atascado puede seguir vivo hasta terminar el proceso. |
| `audio::probe::MixFormat::drop` | Memoria de `IAudioClient::GetMixFormat` devuelta con `CoTaskMemFree` tanto en éxito como con `?`. | El guard vive en el hilo COM de la captura. |
| `audio::probe::Com::acquire` | El HRESULT decide si el hilo adquiere una cuota de inicialización. Con `RPC_E_CHANGED_MODE` no se adquiere cuota nueva. | No desinicializar el estado de otro llamante. |
| `audio::probe::Com::drop` | Libera la cuota adquirida por el guard, incluso al salir por error, en el mismo hilo. | El guard no cruza de hilo. |
| `audio::probe::capture_tone` | Interfaces COM propias soltadas antes de desinicializar el hilo; datos de `GetBuffer` prestados hasta `ReleaseBuffer`. Se libera el paquete antes de propagar el error de decodificación. | El puntero y el número de tramas vienen del contrato WASAPI; la prueba acústica real es manual. |
| `audio::probe::parse_format` | Lee estructura base y GUID desalineado solo si hay `cbSize` suficiente, mientras vive el guard de formato. Contrasta ancho y alineación. | Formatos no admitidos devuelven error sin reinterpretarlos. |
| `ui::music_ui::open` | `ShellExecuteW` recibe ruta UTF-16 prestada; la aplicación no adquiere handle de proceso. | Abre una acción explícita; no se usa para la comprobación automática. |
| `cable::open` | Literal terminado en cero; `ShellExecuteW` sin `runas` ni handle persistente. | Una acción manual puede abrir una página o el panel de Sonido. |
| `audio::priority::Priority::acquire` | El trabajador adquiere un registro MMCSS o conserva la prioridad anterior. El pseudohandle de hilo es prestado. | Si no se pudo cambiar la prioridad, no hay nada que revertir. |
| `audio::priority::Priority::drop` | Revierte MMCSS o devuelve la prioridad anterior en el mismo trabajador. | Reversión de mejor esfuerzo si Windows rechaza la operación. |
| `cable::install::sha256_hex` | BCrypt usa un handle predefinido; slices de entrada y salida internos prestados durante la llamada, sin cierre. | Un resultado de error no cuenta como hash válido. |
| `cable::install::create_protected_directory` | `ConvertStringSecurityDescriptorToSecurityDescriptorW` entrega descriptor liberado con `LocalFree` incluso si falla `CreateDirectoryW`. | La validación de la DACL efectiva del auxiliar no se ejecutó. |
| `cable::install::verify_signature` | Estado de confianza WinTrust se cierra con `WTD_STATEACTION_CLOSE`. Punteros a cadena, certificado y bytes DER prestados por ese estado, nunca se conservan tras cerrar. | La revocación sin conexión solo puede continuar con coincidencia de los pines. |
| `cable::install::run_elevated` | `SHELLEXECUTEINFOW` presta argumentos; se cierra el handle del hijo tras esperarlo y leer su estado. | Solo código autorizado podría abrir esta ruta; `--aislado` y el apagado del instalador la bloquean. |
| `cable::install::set_run_once` | Nombre, clave raíz y datos prestados. Guarda el comando de reanudación antes de reiniciar. | No se usa en aislado; reinicio real no probado. |
| `cable::install::post_reboot_recovery` | Nombre y clave raíz prestados; retira el valor tras iniciar y vuelve a enumerar. | No se usa en aislado; recuperación tras reinicio real no probada. |
| `cable::install::stage_and_verify` | `CoCreateGuid` produce un valor por copia, sin handle; precede a la creación exclusiva del directorio de preparación. | Un fallo no entrega identificador ni eleva. |
| `cable::install::program_data` | `SHGetKnownFolderPath` devuelve cadena propia, copiada antes de `CoTaskMemFree`; el llamante recibe `PathBuf`. | Rechaza rutas no absolutas. |
| `cable::install::token_elevated` | Pseudohandle de proceso prestado; token propio cerrado aun si `GetTokenInformation` falla. | El código de error se devuelve antes de usar el resultado. |
| `cable::install::tests::fixture` | `CoCreateGuid` devuelve un valor; el directorio pertenece al guard de la prueba. | No ejecuta el contenido del ZIP. |
| `cable::download::system_tool` | Buffer local de System32 durante la llamada; devuelve ruta absoluta, no un handle. | Rechaza error y truncamiento. |
| `cable::download::verify_hash` | BCrypt usa handle predefinido y memoria local acotada; no se transfiere propiedad. | Ante error o hash distinto, el paquete se rechaza. |
| `cable::detection::default_render_id` | Inicializa/desequilibra COM en su hilo y libera cada ID con `CoTaskMemFree`; interfaces COM por RAII. | No establece otro dispositivo predeterminado. |
| `cable::detection::endpoints`: enumeración | `IMMDeviceEnumerator`, colección, dispositivos, almacenes y variantes viven dentro del guard COM. | Al fallar un endpoint se evita declarar una lista completa por error. |
| `cable::detection::endpoints`: destructor `Com` | Revierte la cuota solo si se adquirió, en el mismo hilo. | El guard se destruye después de las interfaces. |
| `cable::detection::property_name` | La cadena UTF-16 es prestada por `PROPVARIANT` y se copia antes de su destrucción. Se valida tipo y puntero no nulo. | No liberar ni reutilizar la cadena extraída como puntero. |
| `cable::detection::driver_present`: consulta | DLL de System32 y punteros `extern "system"` con aridad fijada, vivos hasta salir del bloque. | El ABI es un contrato de Windows, no se sustituye por símbolos de un directorio de usuario. |
| `cable::detection::driver_present`: `SetupApi::drop` | Libera la DLL en el mismo hilo, después de destruir el conjunto de dispositivos. | Los punteros a símbolos no sobreviven a la DLL. |
| `cable::detection::driver_present`: `DeviceSet::drop` | Devuelve a SetupAPI el conjunto del que es propietario, incluso al fallar la consulta. | No se cierra con `CloseHandle`; usa el destructor de SetupAPI. |
| `dsp::Tracked::alloc` | Instrumentación de pruebas en el hilo llamante; entrega a `System` el `Layout` original y devuelve su puntero. | Propiedad idéntica al asignador de sistema. |
| `dsp::Tracked::alloc_zeroed` | Mismo contrato, con inicialización a cero hecha por `System`. | No inicializa memoria por su cuenta. |
| `dsp::Tracked::realloc` | Reutiliza puntero y layout del llamante; solo `System` transfiere la propiedad o devuelve error. | El llamante conserva las condiciones del `GlobalAlloc`. |
| `dsp::Tracked::dealloc` | Devuelve al mismo `System` el puntero y layout de la asignación. | El contador no modifica el puntero, ni el asignador entra en el ejecutable normal. |
