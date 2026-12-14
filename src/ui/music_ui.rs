use super::{model, strings, State, Studio};
use crate::{config, music, MusicView};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::{Cell, RefCell, RefMut},
    collections::VecDeque,
    io::Write as _,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Ready,
    Install,
    Permission,
    Include,
    IncludeBroken,
    Device,
    Hooked,
    Apply,
}

#[derive(Clone, Default)]
struct Session {
    confirmation: bool,
    confirmed: bool,
    question: bool,
    message: String,
    denied: bool,
    installed: bool,
    included: bool,
    include_broken: bool,
    managed: bool,
    writable: bool,
    device_ok: bool,
    hooked: bool,
    troubleshooting: bool,
    checking: bool,
    effect: Option<f32>,
    verified: bool,
    cancel: Option<Arc<AtomicBool>>,
    capture_warning: String,
    check_dir: Option<PathBuf>,
}

thread_local! {
    static SESSION: RefCell<Option<Rc<RefCell<Session>>>> = const { RefCell::new(None) };
}

/// Mensaje encolado por el callback de Slint. El callback solo encola; un
/// único timer drena la cola y aplica los cambios sin retener préstamos
/// mientras toca la UI, así un setter reentrante nunca choca con un
/// `borrow_mut()` abierto.
struct Msg {
    action: i32,
    index: i32,
    value: f32,
    text: String,
    attempts: u32,
}

#[derive(Clone)]
struct MusicCtx {
    state: Rc<RefCell<State>>,
    session: Rc<RefCell<Session>>,
    queue: Rc<RefCell<VecDeque<Msg>>>,
    scheduled: Rc<Cell<bool>>,
    effect: Rc<Timer>,
    log_path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
enum CheckOutcome {
    Applied(f32),
    NotVisible(f32),
    Cancelled,
    Failed(String),
}

enum ExternalKind {
    Url,
    Folder(PathBuf),
    Selector,
}

/// Trabajo que `process` pide hacer ya sin préstamos tomados.
enum After {
    Nothing,
    Show,
    TailSave,
    ApplyDeferred,
    ConfirmThenCheck,
    BeginCheck,
    Handoff(PathBuf),
    External(ExternalKind),
}

fn try_pair<'a>(
    state: &'a Rc<RefCell<State>>,
    session: &'a Rc<RefCell<Session>>,
) -> Option<(RefMut<'a, State>, RefMut<'a, Session>)> {
    let app = state.try_borrow_mut().ok()?;
    let view = session.try_borrow_mut().ok()?;
    Some((app, view))
}

fn sync_default(state: &mut State) {
    if !state.config.music.follow_default {
        return;
    }
    let Some((name, command)) = music::default_device() else {
        return;
    };
    if state.config.music.device != name || state.config.music.device_command != command {
        state.config.music.device = name;
        state.config.music.device_command = command;
        state.touch();
    }
}

/// Rellena el Device automático de la salida elegida si aún no es válido.
fn ensure_device(state: &mut State) {
    if music::valid_device(&state.config.music) {
        return;
    }
    if state.config.music.follow_default {
        sync_default(state);
    }
    if music::valid_device(&state.config.music) {
        return;
    }
    let selected = state.config.music.device.clone();
    if let Some(command) = music::device_for(&selected) {
        state.config.music.device_command = command;
        state.touch();
    }
}

fn need(session: &Session) -> Need {
    if !session.installed {
        Need::Install
    } else if !session.included && session.include_broken {
        Need::IncludeBroken
    } else if !session.included {
        if session.writable {
            Need::Include
        } else {
            Need::Permission
        }
    } else if !session.device_ok {
        Need::Device
    } else if !session.hooked {
        Need::Hooked
    } else if !session.managed {
        if session.writable {
            Need::Apply
        } else {
            Need::Permission
        }
    } else {
        Need::Ready
    }
}

fn detail(state: &State, session: &Session) -> String {
    let music = &state.config.music;
    if !session.installed {
        return format!(
            "Carpeta de Equalizer APO: no encontrada. Salida: {}. Instálalo en la salida de música y vuelve a abrir esta vista.",
            music.device
        );
    }
    let dir = music::config_dir();
    let path = dir
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "no encontrada".into());
    let include = if session.include_broken {
        "config.txt tiene el Include fuera del final"
    } else if session.included {
        "config.txt incluye micforge_music.txt"
    } else {
        "config.txt no incluye micforge_music.txt"
    };
    let device = if music.device_command.is_empty() {
        "Device: sin generar".to_owned()
    } else {
        music.device_command.clone()
    };
    let managed = if session.managed {
        "micforge_music.txt aplicado"
    } else {
        "micforge_music.txt sin aplicar"
    };
    let hooked = if session.hooked {
        "Equalizer APO registrado en la salida"
    } else {
        "Equalizer APO no registrado en la salida"
    };
    let accion = match need(session) {
        Need::Install => "Instala Equalizer APO en la salida de música.",
        Need::Permission => {
            "Copia la línea Device y pégala en config.txt con un editor con permisos, o ejecuta MicForge como administrador."
        }
        Need::Include => "Pulsa «Configurar» para añadir el Include (se guarda una copia de config.txt).",
        Need::IncludeBroken => "Mueve el Include de MicForge al final de config.txt.",
        Need::Device => "Ejecuta «Configurar» o elige el dispositivo predeterminado.",
        Need::Hooked => "Abre Device Selector y registra esta salida en Equalizer APO.",
        Need::Apply => "Pulsa «Aplicar» para escribir micforge_music.txt.",
        Need::Ready => "Pulsa «Comprobar» para medir si Equalizer APO procesa la salida.",
    };
    format!(
        "Carpeta: {path}. Escritura: {}. {include}. {device}. {managed}. Salida: {}. {hooked}{}. Acción recomendada: {accion}",
        if session.writable {
            "permitida"
        } else {
            "bloqueada"
        },
        music.device,
        if music.active {
            ""
        } else {
            " EQ de música apagado"
        },
    )
}

fn situation(state: &State, session: &Session) -> (String, &'static str, i32) {
    if session.checking {
        let status = if session.message.is_empty() {
            "Midiendo el efecto de Equalizer APO…".to_owned()
        } else {
            session.message.clone()
        };
        return (status, "Cancelar", 22);
    }
    if state.config.music.pending_restore {
        return ("Restauración pendiente".into(), "Restaurar", 11);
    }
    let (status, action, kind) = match need(session) {
        Need::Install => (
            "Equalizer APO no está instalado.".to_owned(),
            "Página oficial de Equalizer APO",
            13,
        ),
        Need::Permission => (
            "La carpeta de Equalizer APO no permite escribir sin administrador.".to_owned(),
            "Copiar Device y abrir carpeta",
            19,
        ),
        Need::Include if session.confirmation => (
            "¿Añadir el Include a config.txt? Se guarda una copia antes de modificarlo.".to_owned(),
            "Confirmar",
            9,
        ),
        Need::Include => (
            "Falta la línea Include de MicForge en config.txt.".to_owned(),
            "Configurar",
            9,
        ),
        Need::IncludeBroken => (
            "El Include de MicForge no está al final de config.txt.".to_owned(),
            "Abrir carpeta",
            21,
        ),
        Need::Device => (
            "No hay un Device válido para la salida elegida.".to_owned(),
            "Configurar",
            9,
        ),
        Need::Hooked => (
            "Equalizer APO no está registrado en esta salida.".to_owned(),
            "Abrir Device Selector",
            20,
        ),
        Need::Apply => (
            "El perfil de música aún no se aplicó.".to_owned(),
            "Aplicar",
            18,
        ),
        Need::Ready if session.confirmed => {
            let delta = session
                .effect
                .map(|delta| format!(" Atenuación medida: {delta:.1} dB."))
                .unwrap_or_default();
            (
                format!("Comprobado: Equalizer APO procesa esta salida.{delta}"),
                "Comprobar",
                10,
            )
        }
        Need::Ready => (
            "Aplicado; falta comprobar el efecto.".to_owned(),
            "Comprobar",
            10,
        ),
    };
    if session.message.is_empty() {
        (status, action, kind)
    } else {
        (session.message.clone(), action, kind)
    }
}

/// Vista pura: lee estado y sesión, no toca Slint. Se calcula con los
/// préstamos tomados y se pinta después de soltarlos.
fn snapshot(state: &State, session: &Session) -> MusicView {
    let music = &state.config.music;
    let outputs = state.devices.monitors.iter();
    let selected = outputs
        .clone()
        .position(|name| name == &music.device)
        .map_or(0, |i| i as i32 + 1);
    let (status, action_label, action_kind) = situation(state, session);
    MusicView {
        status: status.as_str().into(),
        action_label: action_label.into(),
        action_kind,
        detail: detail(state, session).as_str().into(),
        outputs: strings(
            std::iter::once("Selecciona un dispositivo").chain(outputs.map(String::as_str)),
        ),
        selected,
        profiles: strings(
            music::PROFILES
                .map(|(name, _)| name)
                .into_iter()
                .chain(["Personalizado"]),
        ),
        profile: music.profile as i32,
        values: model(music.gain.to_vec()),
        bands: model(music.enabled.to_vec()),
        automatic: music.automatic,
        attenuation: music.attenuation(),
        active: music.active,
        device_command: music.device_command.as_str().into(),
        follow_default: music.follow_default,
        troubleshooting: session.troubleshooting,
        manual: !session.device_ok,
        blocked: music.pending_restore,
        checking: session.checking,
        question: session.question,
        verified: session.verified,
        capture_warning: session.capture_warning.as_str().into(),
    }
}

/// Pinta una vista ya calculada. Nunca llamar con préstamos retenidos: los
/// setters de Slint pueden reentrar en callbacks de forma síncrona.
fn render(ui: &Studio, view: MusicView) {
    ui.set_music_view(view);
}

fn refresh(ui: &Studio, state: &Rc<RefCell<State>>, session: &Rc<RefCell<Session>>) -> bool {
    let Some((app, view)) = try_pair(state, session) else {
        return false;
    };
    let snap = snapshot(&app, &view);
    drop(view);
    drop(app);
    render(ui, snap);
    true
}

fn check_install(session: &mut Session, music: &music::Music) -> Option<PathBuf> {
    let dir = music::config_dir();
    session.installed = dir.is_some();
    session.included = false;
    session.include_broken = false;
    session.managed = false;
    session.writable = false;
    session.device_ok = false;
    session.hooked = false;
    session.capture_warning = music::capture_hooked().map_or_else(String::new, |name| {
        format!(
            "Equalizer APO también está registrado en la entrada «{name}». micforge_music.txt está limitado con «Device:» a la salida: el micrófono no debe verse afectado."
        )
    });
    let path = dir.as_ref()?;
    session.writable = music::writable(path);
    session.included = match music::has_include(path) {
        Ok(included) => included,
        Err(error) => {
            session.include_broken = true;
            set_error(session, &error);
            false
        }
    };
    session.device_ok = music::valid_device(music);
    session.hooked = session.device_ok && music::device_hooked(music);
    session.managed = std::fs::read_to_string(path.join("micforge_music.txt"))
        .is_ok_and(|text| text == music.text(session.device_ok, false));
    dir
}

fn set_error(session: &mut Session, error: &std::io::Error) {
    session.denied = error.kind() == std::io::ErrorKind::PermissionDenied;
    session.message = if session.denied {
        "Sin permiso de escritura en la carpeta de Equalizer APO".into()
    } else {
        format!("No se aplicó el EQ de música: {error}")
    };
}

/// Escribe el archivo gestionado (sin tocar la UI; quien llama pinta la
/// vista al soltar los préstamos).
fn apply_write(state: &State, session: &mut Session) {
    if state.config.music.pending_restore {
        return;
    }
    session.message.clear();
    session.denied = false;
    if let Some(dir) = check_install(session, &state.config.music) {
        if session.included {
            match music::write_managed(&dir, &state.config.music, false) {
                Ok(()) => {
                    session.managed = true;
                    session.confirmed = false;
                    session.verified = false;
                    session.effect = None;
                }
                Err(error) => set_error(session, &error),
            }
        }
    }
}

pub(super) fn restore_on_close(state: &mut State) {
    let path = state.path.clone();
    match music::config_dir() {
        Some(dir) => {
            if let Err(error) = music::restore(&dir, &mut state.config, &path) {
                crate::diagnostics::log(
                    &path,
                    &format!("EQ música: recuperación pendiente: {error}"),
                );
            }
        }
        None => {
            crate::diagnostics::log(&path, "EQ música: no se encontró la carpeta para restaurar")
        }
    }
}

/// Señala cancelación a la comprobación en curso (el vigilante del proceso
/// hijo la mata). Sin UI: seguro con la sesión prestada en modo lectura.
pub(super) fn cancel_running_check() {
    SESSION.with(|slot| {
        let session = slot.borrow().clone();
        if let Some(session) = session {
            if let Ok(view) = session.try_borrow() {
                if let Some(cancel) = &view.cancel {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
        }
    });
}

pub(super) fn flush_on_close(state: &mut State) {
    if !state.writable {
        return;
    }
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        config::save(&state.path, &state.config)?;
        if let Some(dir) = music::config_dir() {
            if music::has_include(&dir).unwrap_or(false) || dir.join("micforge_music.txt").is_file()
            {
                music::write_managed(&dir, &state.config.music, false)?;
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        crate::diagnostics::log(
            &state.path,
            &format!("EQ música: cambio sin aplicar al cerrar: {error}"),
        );
    } else {
        state.music_dirty = false;
    }
}

#[cfg(windows)]
fn open(target: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let wide: Vec<_> = target.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
        .0 > 32
    }
}

#[cfg(not(windows))]
fn open(_: &Path) -> bool {
    false
}

/// Copia la línea Device (o el Include) y abre la carpeta; nunca eleva
/// permisos. Se ejecuta sin préstamos: copia, abre, deja el mensaje con un
/// préstamo breve y refresca la vista.
fn handoff_after(ui: &Studio, ctx: &MusicCtx, dir: &Path) {
    let line = match ctx.state.try_borrow() {
        Ok(app) if music::valid_device(&app.config.music) => {
            app.config.music.device_command.clone()
        }
        _ => music::INCLUDE.to_owned(),
    };
    #[cfg(windows)]
    let copied = super::native::copy_text(&line).is_ok();
    #[cfg(not(windows))]
    let copied = false;
    let opened = open(dir);
    if let Ok(mut view) = ctx.session.try_borrow_mut() {
        view.message = format!(
            "Sin permiso de escritura. {} {}{}",
            if copied {
                format!("Copiada la línea «{line}».")
            } else {
                "No se pudo copiar la línea.".to_owned()
            },
            if opened {
                " Carpeta abierta."
            } else {
                " No se pudo abrir la carpeta."
            },
            ""
        );
    }
    refresh(ui, &ctx.state, &ctx.session);
}

/// Abre el selector de dispositivos de Equalizer APO (la 1.4.2 ya no trae
/// Configurator.exe).
fn open_selector(dir: &Path) -> bool {
    let Some(program) = dir.parent() else {
        return false;
    };
    let exe = program.join("DeviceSelector.exe");
    exe.is_file() && std::process::Command::new(exe).spawn().is_ok()
}

type CheckSlot = Arc<Mutex<Option<CheckOutcome>>>;

/// Resultado del proceso hijo: última línea `MUSIC_CHECK_…` de stdout.
/// Un crash nativo o un cuelgue no produce línea: el vigilante lo traduce a
/// `Failed` y la UI sigue viva.
fn parse_child_output(output: &str, success: bool) -> CheckOutcome {
    for line in output.lines().rev() {
        if let Some(rest) = line.strip_prefix("MUSIC_CHECK_OK applied ") {
            if let Ok(delta) = rest.trim().parse::<f32>() {
                return CheckOutcome::Applied(delta);
            }
        } else if let Some(rest) = line.strip_prefix("MUSIC_CHECK_OK notvisible ") {
            if let Ok(delta) = rest.trim().parse::<f32>() {
                return CheckOutcome::NotVisible(delta);
            }
        } else if line.trim() == "MUSIC_CHECK_CANCELLED" {
            return CheckOutcome::Cancelled;
        } else if let Some(rest) = line.strip_prefix("MUSIC_CHECK_ERR ") {
            return CheckOutcome::Failed(rest.trim().to_owned());
        }
    }
    CheckOutcome::Failed(if success {
        "el proceso de medición no devolvió resultado".into()
    } else {
        "el proceso de medición terminó sin resultado".into()
    })
}

fn settle(view: &mut Session, outcome: CheckOutcome) {
    match outcome {
        CheckOutcome::Applied(delta) => {
            view.confirmed = true;
            view.verified = true;
            view.effect = Some(delta);
            view.message = format!(
                "Comprobado automáticamente: {delta:.1} dB de atenuación con Preamp -15 dB."
            );
        }
        CheckOutcome::NotVisible(delta) => {
            view.confirmed = false;
            view.question = true;
            view.message = format!("La captura loopback no vio el efecto ({delta:.1} dB).");
        }
        CheckOutcome::Cancelled => {
            view.confirmed = false;
            view.question = false;
            view.message = "Comprobación cancelada.".into();
        }
        CheckOutcome::Failed(error) => {
            view.confirmed = false;
            view.message = format!("La comprobación falló: {error}");
        }
    }
}

/// Aplica el resultado y restaura el archivo gestionado real en cualquier
/// salida (éxito, fallo, cancelación o crash del hijo) vía `pending_restore`.
fn settle_and_restore(
    config: &mut crate::config::Config,
    path: &Path,
    view: &mut Session,
    outcome: CheckOutcome,
) {
    settle(view, outcome);
    view.checking = false;
    view.cancel = None;
    if config.music.pending_restore {
        if let Some(dir) = view.check_dir.clone() {
            match music::restore(&dir, config, path) {
                Ok(()) => view.check_dir = None,
                Err(error) => {
                    view.message = format!(
                        "La comprobación falló: no se pudo restaurar el EQ de música: {error}"
                    );
                }
            }
        }
    }
}

/// Proceso vigilante: lanza `micforge --music-check <guid> <salida>`, le pasa
/// los ajustes por stdin (TOML) y lo mata a los 15 s o si se cancela. Corre
/// en su propio hilo; la UI solo lee el slot desde un timer.
fn run_child(settings: &music::Music, guid: &str, cancel: &AtomicBool) -> CheckOutcome {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("micforge.exe"));
    let mut command = std::process::Command::new(exe);
    command
        .arg("--music-check")
        .arg(guid)
        .arg(&settings.device)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return CheckOutcome::Failed(format!(
                "no se pudo iniciar el proceso de medición: {error}"
            ))
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        if let Ok(text) = toml::to_string(settings) {
            let _ = stdin.write_all(text.as_bytes());
        }
        drop(stdin);
    }
    let mut stdout = child.stdout.take();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return CheckOutcome::Cancelled;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut text = String::new();
                if let Some(out) = stdout.as_mut() {
                    use std::io::Read as _;
                    let _ = out.read_to_string(&mut text);
                }
                return parse_child_output(&text, status.success());
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return CheckOutcome::Failed("tiempo agotado (15 s)".into());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                return CheckOutcome::Failed(format!(
                    "el proceso de medición no respondió: {error}"
                ))
            }
        }
    }
}

enum Begin {
    Refused,
    Run {
        settings: music::Music,
        guid: String,
        cancel: Arc<AtomicBool>,
    },
}

/// Valida y arma la comprobación con préstamos breves (sin tocar la UI):
/// marca `pending_restore` y guarda la config antes de lanzar el hijo, de
/// modo que un crash de este proceso también restaura al arrancar.
fn begin_check(ui: &Studio, ctx: &MusicCtx, attempt: u32) {
    let Some((mut app, mut view)) = try_pair(&ctx.state, &ctx.session) else {
        if attempt < 10 {
            let weak = ui.as_weak();
            let ctx = ctx.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(ui) = weak.upgrade() {
                    begin_check(&ui, &ctx, attempt + 1);
                }
            });
        } else {
            crate::diagnostics::log(
                &ctx.log_path,
                "EQ música: comprobación descartada tras 10 reintentos: estado ocupado",
            );
        }
        return;
    };
    let begin = match music::config_dir() {
        None => {
            view.message = "No se encontró la carpeta de Equalizer APO.".into();
            Begin::Refused
        }
        Some(dir) if !app.writable || !music::writable(&dir) => {
            drop(view);
            drop(app);
            handoff_after(ui, ctx, &dir);
            return;
        }
        Some(dir) => {
            let settings = app.config.music.clone();
            if !music::valid_device(&settings) || !music::device_hooked(&settings) {
                view.message = "Aplica antes un Device registrado en Equalizer APO.".into();
                Begin::Refused
            } else {
                let guid = music::device_guid(&settings.device_command)
                    .unwrap_or_default()
                    .to_owned();
                app.config.music.pending_restore = true;
                app.config.music.restore_dir = Some(dir.clone());
                match config::save(&app.path, &app.config) {
                    Ok(()) => {
                        let cancel = Arc::new(AtomicBool::new(false));
                        view.checking = true;
                        view.question = false;
                        view.verified = false;
                        view.cancel = Some(cancel.clone());
                        view.check_dir = Some(dir.clone());
                        view.message = format!("Sonarán dos tonos breves por {}.", settings.device);
                        Begin::Run {
                            settings,
                            guid,
                            cancel,
                        }
                    }
                    Err(error) => {
                        app.config.music.pending_restore = false;
                        app.config.music.restore_dir = None;
                        view.message = format!(
                            "La comprobación falló: no se pudo guardar el estado de restauración: {error}"
                        );
                        Begin::Refused
                    }
                }
            }
        }
    };
    let snap = snapshot(&app, &view);
    drop(view);
    drop(app);
    render(ui, snap);
    let Begin::Run {
        settings,
        guid,
        cancel,
    } = begin
    else {
        return;
    };
    let slot: CheckSlot = Arc::new(Mutex::new(None));
    let outcome_slot = slot.clone();
    std::thread::spawn(move || {
        let outcome = run_child(&settings, &guid, &cancel);
        if let Ok(mut slot) = outcome_slot.lock() {
            *slot = Some(outcome);
        }
    });
    let weak = ui.as_weak();
    let state = ctx.state.clone();
    let session = ctx.session.clone();
    let log_path = ctx.log_path.clone();
    let effect = ctx.effect.clone();
    let ticks = Rc::new(Cell::new(0_u32));
    ctx.effect.stop();
    ctx.effect
        .start(TimerMode::Repeated, Duration::from_millis(100), move || {
            let outcome = slot.lock().ok().and_then(|mut slot| slot.take());
            let Some(outcome) = outcome else {
                let n = ticks.get() + 1;
                ticks.set(n);
                if n > 200 {
                    if let Ok(mut slot) = slot.lock() {
                        *slot = Some(CheckOutcome::Failed("tiempo agotado (15 s)".into()));
                    }
                }
                return;
            };
            let Some((mut app, mut view)) = try_pair(&state, &session) else {
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some(outcome);
                }
                let n = ticks.get() + 1;
                ticks.set(n);
                if n > 200 {
                    crate::diagnostics::log(
                        &log_path,
                        "EQ música: resultado de la comprobación sin aplicar tras 200 intentos",
                    );
                }
                return;
            };
            let path = app.path.clone();
            settle_and_restore(&mut app.config, &path, &mut view, outcome);
            let snap = snapshot(&app, &view);
            drop(view);
            drop(app);
            effect.stop();
            if let Some(ui) = weak.upgrade() {
                render(&ui, snap);
            }
        });
}

/// Revisa el Device guardado al reactivar la ventana o al pulsar Actualizar:
/// sigue al dispositivo predeterminado y reescribe el archivo gestionado si el
/// endpoint cambió o desapareció. Nunca lanza la comprobación automática.
fn resync(ui: &Studio, app: &mut State) {
    if app.config.music.pending_restore {
        return;
    }
    let Some(dir) = music::config_dir() else {
        return;
    };
    let before = (
        app.config.music.device.clone(),
        app.config.music.device_command.clone(),
    );
    if app.config.music.follow_default {
        sync_default(app);
    } else if !music::device_exists(&app.config.music) {
        ensure_device(app);
    }
    let Some(session) = SESSION.with(|slot| slot.borrow().clone()) else {
        return;
    };
    let mut view = match session.try_borrow_mut() {
        Ok(view) => view,
        Err(_) => return,
    };
    check_install(&mut view, &app.config.music);
    if view.writable
        && view.included
        && music::valid_device(&app.config.music)
        && !view.managed
        && music::write_managed(&dir, &app.config.music, false).is_ok()
    {
        view.managed = true;
    }
    if before
        != (
            app.config.music.device.clone(),
            app.config.music.device_command.clone(),
        )
    {
        app.touch();
    }
    let snap = snapshot(app, &view);
    drop(view);
    render(ui, snap);
}

pub(super) fn reactivate(ui: &Studio, state: &Rc<RefCell<State>>) {
    if let Ok(mut app) = state.try_borrow_mut() {
        resync(ui, &mut app);
    }
}

pub(super) fn reactivate_state(ui: &Studio, app: &mut State) {
    resync(ui, app);
}

/// Vista fabricada para las capturas de cada estado (solo tests).
#[cfg(test)]
pub(super) fn preview(ui: &Studio, state: &State, scenario: usize) {
    let mut session = Session {
        installed: true,
        writable: true,
        included: true,
        device_ok: true,
        hooked: true,
        managed: true,
        ..Default::default()
    };
    match scenario {
        0 => session.installed = false,
        1 => {
            session.writable = false;
            session.included = false;
        }
        2 => session.included = false,
        3 => {
            session.included = false;
            session.include_broken = true;
            session.message = "El Include de MicForge debe quedar al final de config.txt".into();
        }
        4 => {
            session.device_ok = false;
            session.hooked = false;
        }
        5 => session.hooked = false,
        6 => session.managed = false,
        9 => {
            session.question = true;
            session.message = "La captura loopback no vio el efecto (0,4 dB).".into();
        }
        8 => {
            session.confirmed = true;
            session.verified = true;
            session.effect = Some(15.4);
        }
        10 => {}
        11 => {
            session.capture_warning = "Equalizer APO también está registrado en la entrada «razer (2- Realtek(R) Audio)». micforge_music.txt está limitado con «Device:» a la salida: el micrófono no debe verse afectado.".into();
        }
        12 => {
            session.checking = true;
            session.message = format!(
                "Sonarán dos tonos breves por {}.",
                state.config.music.device
            );
        }
        _ => {}
    }
    render(ui, snapshot(state, &session));
}

/// Fase con préstamos: muta estado y sesión y decide el trabajo posterior.
/// Nunca llama a Slint; el llamador pinta al soltar los préstamos.
fn process(app: &mut State, view: &mut Session, msg: &Msg) -> After {
    if app.config.music.pending_restore && msg.action != 11 {
        return After::Show;
    }
    view.message.clear();
    let idx = msg.index.max(0) as usize;
    let value = msg.value;
    let text = &msg.text;
    match msg.action {
        0 => {
            let selected = idx
                .checked_sub(1)
                .and_then(|i| app.devices.monitors.get(i))
                .cloned()
                .unwrap_or_default();
            app.config.music.device = selected.clone();
            app.config.music.follow_default = false;
            app.config.music.device_command = music::device_for(&selected).unwrap_or_default();
            view.confirmed = false;
        }
        1 => {
            if idx > music::PROFILES.len() {
                return After::Nothing;
            }
            app.config.music.profile = idx;
            if let Some((_, gains)) = music::PROFILES.get(idx) {
                app.config.music.gain = *gains;
            }
        }
        2 => {
            app.config.music.device_command = text
                .trim_end_matches(['\n', '\r'])
                .chars()
                .take(1024)
                .collect();
            app.config.music.follow_default = false;
            view.confirmed = false;
        }
        3 => {
            let m = &mut app.config.music;
            m.active = value != 0.;
            if !m.active {
                view.confirmed = false;
            }
        }
        4 => {
            let m = &mut app.config.music;
            let Some(band) = m.gain.get_mut(idx) else {
                return After::Nothing;
            };
            *band = value;
            m.profile = music::PROFILES.len();
        }
        5 => {
            let m = &mut app.config.music;
            let Some(band) = m.enabled.get_mut(idx) else {
                return After::Nothing;
            };
            *band = value != 0.;
            m.profile = music::PROFILES.len();
        }
        6 => app.config.music.automatic = value != 0.,
        7 => app.config.music.preamp = value,
        8 => {
            let m = &mut app.config.music;
            m.gain = [0.; 10];
            m.enabled = [true; 10];
            m.profile = 0;
            m.automatic = true;
            m.preamp = 0.;
        }
        9 => {
            if !view.confirmation {
                view.confirmation = true;
                return After::Show;
            }
            view.confirmation = false;
            let Some(dir) = check_install(view, &app.config.music) else {
                return After::Show;
            };
            if !view.writable {
                return After::Handoff(dir);
            }
            ensure_device(app);
            if !music::valid_device(&app.config.music) {
                view.message =
                    "No se pudo identificar la salida elegida. Selecciona la salida predeterminada o revisa Device Selector."
                        .into();
                return After::Show;
            }
            return match music::prepare_include(&dir) {
                Ok(()) => {
                    check_install(view, &app.config.music);
                    apply_write(app, view);
                    app.music_dirty = false;
                    app.touch();
                    After::ConfirmThenCheck
                }
                Err(error) => {
                    set_error(view, &error);
                    if view.denied {
                        After::Handoff(dir)
                    } else {
                        After::Show
                    }
                }
            };
        }
        10 => return After::BeginCheck,
        11 => {
            // «Restaurar» (tras una comprobación interrumpida) quita la
            // integración por completo: copia de config.txt, sin la línea
            // Include y sin el archivo gestionado. La recuperación
            // automática al arrancar (`music::restore`) conserva el EQ.
            if app.config.music.pending_restore {
                match music::config_dir() {
                    Some(dir) => match music::remove_managed(&dir) {
                        Ok(()) => {
                            app.config.music.pending_restore = false;
                            app.config.music.restore_dir = None;
                            match config::save(&app.path, &app.config) {
                                Ok(()) => {
                                    view.message = "MicForge quitó su Include de Equalizer APO y borró micforge_music.txt (copia previa en config.txt.micforge.bak).".into();
                                }
                                Err(error) => {
                                    app.config.music.pending_restore = true;
                                    view.message = format!(
                                        "El EQ de música se quitó, pero no se pudo guardar la configuración: {error}"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            view.message = format!(
                                "No se pudo quitar el EQ de música de Equalizer APO: {error}"
                            );
                        }
                    },
                    None => {
                        view.message =
                            "No se encontró la carpeta de Equalizer APO para restaurarla.".into();
                    }
                }
                check_install(view, &app.config.music);
            }
            return After::Show;
        }
        12 => {
            if view.question {
                view.question = false;
                view.confirmed = value != 0.;
                view.message = if view.confirmed {
                    "Confirmado por el usuario.".into()
                } else {
                    "Equalizer APO no aplica el perfil en esta salida.".into()
                };
            }
            return After::Show;
        }
        13 => return After::External(ExternalKind::Url),
        14 => {
            sync_default(app);
            app.config.music.sanitize();
            check_install(view, &app.config.music);
            return After::Show;
        }
        15 => {
            let Some(range) = [0..3, 3..7, 7..10].get(idx).cloned() else {
                return After::Nothing;
            };
            let m = &mut app.config.music;
            let mean = m.gain[range.clone()].iter().sum::<f32>() / range.len() as f32;
            for band in &mut m.gain[range] {
                *band += value - mean;
            }
            m.profile = music::PROFILES.len();
        }
        16 => {
            view.troubleshooting = !view.troubleshooting;
            return After::Show;
        }
        17 => {
            app.config.music.follow_default = value != 0.;
            if app.config.music.follow_default {
                sync_default(app);
            }
        }
        18 => {
            apply_write(app, view);
            app.touch();
            return After::ApplyDeferred;
        }
        19 => {
            return match music::config_dir() {
                Some(dir) => After::Handoff(dir),
                None => After::Show,
            }
        }
        20 => return After::External(ExternalKind::Selector),
        21 => {
            return match music::config_dir() {
                Some(dir) => After::External(ExternalKind::Folder(dir)),
                None => After::Show,
            }
        }
        22 => {
            if let Some(cancel) = &view.cancel {
                cancel.store(true, Ordering::Relaxed);
                view.message = "Cancelando la comprobación…".into();
            }
            return After::Show;
        }
        _ => return After::Nothing,
    }
    app.config.music.sanitize();
    view.question = false;
    view.denied = false;
    view.confirmed = false;
    view.verified = false;
    app.music_dirty = true;
    app.touch();
    check_install(view, &app.config.music);
    After::TailSave
}

fn external_after(ui: &Studio, ctx: &MusicCtx, kind: ExternalKind) {
    let (opened, failure) = match &kind {
        ExternalKind::Url => (
            open(Path::new(music::GUIDE)),
            "No se pudo abrir la página oficial",
        ),
        ExternalKind::Folder(dir) => (open(dir), "No se pudo abrir la carpeta."),
        ExternalKind::Selector => (
            music::config_dir().is_some_and(|dir| open_selector(&dir)),
            "No se encontró Device Selector en la carpeta de Equalizer APO.",
        ),
    };
    if !opened {
        if let Ok(mut view) = ctx.session.try_borrow_mut() {
            view.message = failure.into();
        }
    }
    refresh(ui, &ctx.state, &ctx.session);
}

/// Guardado diferido (150 ms) tras cambios de EQ: guarda, aplica y pinta.
/// Reintenta con retardo cero si el estado está ocupado (acotado, con log).
fn deferred_save(ui: &Studio, ctx: &MusicCtx, attempt: u32) {
    let Some((mut app, mut view)) = try_pair(&ctx.state, &ctx.session) else {
        retry_zero(ui, ctx, attempt, deferred_save);
        return;
    };
    if app.writable {
        match config::save(&app.path, &app.config) {
            Ok(()) => {
                app.dirty = None;
                apply_write(&app, &mut view);
                app.music_dirty = view.denied || !view.message.is_empty();
            }
            Err(error) => {
                view.message = format!("No se guardó el EQ de música: {error}");
            }
        }
    }
    let snap = snapshot(&app, &view);
    drop(view);
    drop(app);
    render(ui, snap);
}

/// Tras «Aplicar»: guarda y repinta el estado real del archivo.
fn apply_deferred(ui: &Studio, ctx: &MusicCtx, attempt: u32) {
    let Some((app, mut view)) = try_pair(&ctx.state, &ctx.session) else {
        retry_zero(ui, ctx, attempt, apply_deferred);
        return;
    };
    let _ = config::save(&app.path, &app.config);
    check_install(&mut view, &app.config.music);
    let snap = snapshot(&app, &view);
    drop(view);
    drop(app);
    render(ui, snap);
}

/// Tras confirmar el Include: guarda y arranca la comprobación.
fn confirm_then_check(ui: &Studio, ctx: &MusicCtx, attempt: u32) {
    let saved = match ctx.state.try_borrow() {
        Ok(app) => config::save(&app.path, &app.config).is_ok(),
        Err(_) => {
            retry_zero(ui, ctx, attempt, confirm_then_check);
            return;
        }
    };
    let _ = saved;
    begin_check(ui, ctx, 0);
}

fn retry_zero(ui: &Studio, ctx: &MusicCtx, attempt: u32, job: fn(&Studio, &MusicCtx, u32)) {
    if attempt >= 10 {
        crate::diagnostics::log(
            &ctx.log_path,
            "EQ música: operación descartada tras 10 reintentos: estado ocupado",
        );
        return;
    }
    let weak = ui.as_weak();
    let ctx = ctx.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            job(&ui, &ctx, attempt + 1);
        }
    });
}

fn drain(ui: &Studio, ctx: &MusicCtx) {
    loop {
        let msg = ctx.queue.borrow_mut().pop_front();
        let Some(msg) = msg else {
            ctx.scheduled.set(false);
            return;
        };
        let Some((mut app, mut view)) = try_pair(&ctx.state, &ctx.session) else {
            if msg.attempts >= 20 {
                crate::diagnostics::log(
                    &ctx.log_path,
                    &format!(
                        "EQ música: acción {} descartada tras {} reintentos: estado ocupado",
                        msg.action, msg.attempts
                    ),
                );
                continue;
            }
            ctx.queue.borrow_mut().push_front(Msg {
                attempts: msg.attempts + 1,
                ..msg
            });
            let weak = ui.as_weak();
            let ctx = ctx.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(ui) = weak.upgrade() {
                    drain(&ui, &ctx);
                }
            });
            return;
        };
        let after = process(&mut app, &mut view, &msg);
        let snap = snapshot(&app, &view);
        drop(view);
        drop(app);
        match after {
            After::Nothing => {}
            After::Show => render(ui, snap),
            After::TailSave => {
                render(ui, snap);
                let weak = ui.as_weak();
                let ctx2 = ctx.clone();
                Timer::single_shot(Duration::from_millis(150), move || {
                    if let Some(ui) = weak.upgrade() {
                        deferred_save(&ui, &ctx2, 0);
                    }
                });
            }
            After::ApplyDeferred => {
                render(ui, snap);
                let weak = ui.as_weak();
                let ctx2 = ctx.clone();
                Timer::single_shot(Duration::from_millis(150), move || {
                    if let Some(ui) = weak.upgrade() {
                        apply_deferred(&ui, &ctx2, 0);
                    }
                });
            }
            After::ConfirmThenCheck => {
                render(ui, snap);
                let weak = ui.as_weak();
                let ctx2 = ctx.clone();
                Timer::single_shot(Duration::from_millis(150), move || {
                    if let Some(ui) = weak.upgrade() {
                        confirm_then_check(&ui, &ctx2, 0);
                    }
                });
            }
            After::BeginCheck => {
                drop(snap);
                begin_check(ui, ctx, 0);
            }
            After::Handoff(dir) => handoff_after(ui, ctx, &dir),
            After::External(kind) => external_after(ui, ctx, kind),
        }
    }
}

fn schedule_drain(weak: &slint::Weak<Studio>, ctx: &MusicCtx) {
    if ctx.scheduled.replace(true) {
        return;
    }
    let weak = weak.clone();
    let ctx = ctx.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            drain(&ui, &ctx);
        } else {
            ctx.scheduled.set(false);
        }
    });
}

/// Al arrancar: si el EQ de música está activado y hay Device/Include
/// válidos, se escribe el archivo gestionado sin sonar ningún tono (así el
/// panel abre en «Aplicado» sin clic). Nunca con `pending_restore`.
fn startup_apply(ui: &Studio, ctx: &MusicCtx) {
    let Some((mut app, mut view)) = try_pair(&ctx.state, &ctx.session) else {
        return;
    };
    ensure_device(&mut app);
    if app.config.music.active && !app.config.music.pending_restore {
        if let Some(dir) = music::config_dir() {
            if music::writable(&dir)
                && music::has_include(&dir).unwrap_or(false)
                && music::valid_device(&app.config.music)
            {
                let _ = music::write_managed(&dir, &app.config.music, false);
            }
        }
    }
    check_install(&mut view, &app.config.music);
    let snap = snapshot(&app, &view);
    drop(view);
    drop(app);
    render(ui, snap);
}

pub(super) fn attach(ui: &Studio, state: &Rc<RefCell<State>>) {
    if let Ok(mut app) = state.try_borrow_mut() {
        sync_default(&mut app);
    }
    let log_path = state
        .try_borrow()
        .map_or_else(|_| PathBuf::new(), |app| app.path.clone());
    let session = Rc::new(RefCell::new(Session::default()));
    SESSION.with(|slot| *slot.borrow_mut() = Some(session.clone()));
    let ctx = Rc::new(MusicCtx {
        state: state.clone(),
        session,
        queue: Rc::new(RefCell::new(VecDeque::new())),
        scheduled: Rc::new(Cell::new(false)),
        effect: Rc::new(Timer::default()),
        log_path,
    });
    let weak = ui.as_weak();
    let ctx_cb = ctx.clone();
    ui.on_music_action(move |action, index, value, text| {
        // Solo encolar: ni préstamos largos ni llamadas a Slint aquí dentro.
        ctx_cb.queue.borrow_mut().push_back(Msg {
            action,
            index,
            value,
            text: (*text).to_owned(),
            attempts: 0,
        });
        schedule_drain(&weak, &ctx_cb);
    });
    startup_apply(ui, &ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "micforge-music-ui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn resultado_del_hijo_se_aplica_y_restaura_en_toda_salida() {
        let dir = sandbox();
        let path = dir.join("micforge.toml");
        let mut config = crate::config::Config::default();
        config.music.pending_restore = true;
        config.music.restore_dir = Some(dir.clone());
        std::fs::write(
            dir.join("micforge_music.txt"),
            format!("{}Device: falso\r\nPreamp: -15.0 dB\r\n", music::HEADER),
        )
        .unwrap();
        for (outcome, esperado) in [
            (CheckOutcome::Applied(15.4), "Comprobado automáticamente:"),
            (CheckOutcome::NotVisible(0.4), "La captura loopback no vio"),
            (CheckOutcome::Cancelled, "Comprobación cancelada."),
            (
                CheckOutcome::Failed("sin tono".into()),
                "La comprobación falló: sin tono",
            ),
        ] {
            config.music.pending_restore = true;
            config.music.restore_dir = Some(dir.clone());
            std::fs::write(
                dir.join("micforge_music.txt"),
                format!("{}Device: falso\r\nPreamp: -15.0 dB\r\n", music::HEADER),
            )
            .unwrap();
            let mut view = Session {
                checking: true,
                cancel: Some(Arc::new(AtomicBool::new(false))),
                check_dir: Some(dir.clone()),
                ..Default::default()
            };
            settle_and_restore(&mut config, &path, &mut view, outcome);
            assert!(!view.checking && view.cancel.is_none() && view.check_dir.is_none());
            assert!(!config.music.pending_restore && config.music.restore_dir.is_none());
            assert!(view.message.starts_with(esperado), "{}", view.message);
            assert_eq!(
                std::fs::read_to_string(dir.join("micforge_music.txt")).unwrap(),
                music::HEADER
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn selector_y_carpeta_ausentes_devuelven_falso_sin_panico() {
        let dir = sandbox();
        assert!(!open_selector(&dir));
        assert!(!open(&dir.join("no-existe-xyz")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn salida_del_hijo_se_parsea_y_el_crash_es_fallo() {
        assert_eq!(
            parse_child_output("MUSIC_CHECK_OK applied 15.47\n", true),
            CheckOutcome::Applied(15.47)
        );
        assert_eq!(
            parse_child_output("ruido\nMUSIC_CHECK_OK notvisible 0.4\n", true),
            CheckOutcome::NotVisible(0.4)
        );
        assert_eq!(
            parse_child_output("MUSIC_CHECK_CANCELLED\n", true),
            CheckOutcome::Cancelled
        );
        assert_eq!(
            parse_child_output("MUSIC_CHECK_ERR No se encuentra la salida\n", false),
            CheckOutcome::Failed("No se encuentra la salida".into())
        );
        assert_eq!(
            parse_child_output("", false),
            CheckOutcome::Failed("el proceso de medición terminó sin resultado".into())
        );
        assert_eq!(
            parse_child_output("otra cosa\n", true),
            CheckOutcome::Failed("el proceso de medición no devolvió resultado".into())
        );
    }
}
