#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
#[cfg(windows)]
mod cable;
mod config;
mod diagnostics;
mod dsp;
mod music;
mod presets;
mod setup;
mod ui;

slint::include_modules!();

const ISOLATED_NOTICE: &str = "Modo aislado: instalación deshabilitada";
static ISOLATED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_ISOLATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn isolated() -> bool {
    #[cfg(test)]
    if TEST_ISOLATED.get() {
        return true;
    }
    ISOLATED.get().copied().unwrap_or(false)
}

fn isolated_launch(args: &[std::ffi::OsString]) -> Result<bool, &'static str> {
    let isolated = args.iter().any(|arg| arg == "--aislado");
    if isolated
        && args.iter().any(|arg| {
            [
                "--cable-helper",
                "--elevated-step",
                "--post-reboot",
                "--music-check",
            ]
            .iter()
            .any(|flag| arg == *flag)
        })
    {
        return Err(ISOLATED_NOTICE);
    }
    Ok(isolated)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let _ = ISOLATED.set(isolated_launch(&args)?);
    #[cfg(windows)]
    if matches!(args.as_slice(), [flag] if flag == "--cable-probe") {
        cable::write_probe()?;
        return Ok(());
    }
    // Medición de «Comprobar» en un proceso hijo efímero: un cuelgue o un
    // crash nativo aquí nunca tumba la UI. Los ajustes llegan por stdin
    // (TOML) y el resultado sale por stdout como `MUSIC_CHECK_…`.
    #[cfg(windows)]
    if args.first().is_some_and(|arg| arg == "--music-check") {
        use std::io::Read as _;
        let guid = args.get(1).and_then(|arg| arg.to_str()).unwrap_or("");
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        let mut settings: music::Music = toml::from_str(&input).unwrap_or_default();
        if guid.is_empty() {
            println!("MUSIC_CHECK_ERR Falta el GUID del dispositivo");
            return Ok(());
        }
        settings.device_command = format!("Device: {guid}");
        if let Some(name) = args.get(2).and_then(|arg| arg.to_str()) {
            if !name.is_empty() {
                settings.device = name.to_owned();
            }
        }
        if settings.device.is_empty() {
            if let Some(name) = music::device_name_for_guid(guid) {
                settings.device = name;
            }
        }
        settings.active = true;
        let result = match music::config_dir() {
            Some(dir) => music::verify(&dir, &settings, &std::sync::atomic::AtomicBool::new(false)),
            None => Err("No se encontró la carpeta de Equalizer APO".into()),
        };
        match result {
            Ok(music::Effect::Applied(delta)) => println!("MUSIC_CHECK_OK applied {delta}"),
            Ok(music::Effect::NotVisible(delta)) => {
                println!("MUSIC_CHECK_OK notvisible {delta}")
            }
            Ok(music::Effect::Cancelled) => println!("MUSIC_CHECK_CANCELLED"),
            Err(error) => println!("MUSIC_CHECK_ERR {error}"),
        }
        return Ok(());
    }
    #[cfg(windows)]
    if args.first().is_some_and(|arg| arg == "--elevated-step") {
        let result = match args.as_slice() {
            [_, ids] => ids
                .to_str()
                .ok_or_else(|| "Lista de pasos no válida.".to_string())
                .and_then(setup::parse_elevated_steps)
                .and_then(|steps| setup::run_elevated_steps(&steps)),
            _ => Err("Uso: --elevated-step <id1,id2,...>".into()),
        };
        match result {
            Ok(code) => std::process::exit(code as i32),
            Err(error) => {
                diagnostics::alert(&error);
                std::process::exit(1);
            }
        }
    }
    #[cfg(windows)]
    if args.first().is_some_and(|arg| arg == "--cable-helper") {
        let result = match args.as_slice() {
            [_, action, id] => action
                .to_str()
                .zip(id.to_str())
                .ok_or_else(|| "Acción o identificador no válidos.".to_string())
                .and_then(|(action, id)| cable::cable_helper(action, id)),
            _ => Err("El auxiliar requiere una acción y un identificador de preparación.".into()),
        };
        match result {
            Ok(code) => std::process::exit(code as i32),
            Err(error) => {
                diagnostics::alert(&error);
                std::process::exit(1);
            }
        }
    }
    #[cfg(windows)]
    if args.iter().any(|arg| arg == "--selftest-cable") {
        diagnostics::attach_console();
        std::process::exit(if cable::selftest() { 0 } else { 1 });
    }
    let result = (|| {
        #[cfg(windows)]
        let _instance = {
            let mut acquired = diagnostics::Instance::acquire()?;
            if acquired.is_none() && isolated() {
                return Ok(());
            }
            if acquired.is_none() {
                match ui::native::notify_first_instance() {
                    ui::native::FirstInstance::Restored => return Ok(()),
                    ui::native::FirstInstance::Terminated => {
                        for _ in 0..15 {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            acquired = diagnostics::Instance::acquire()?;
                            if acquired.is_some() {
                                break;
                            }
                        }
                        if acquired.is_none() {
                            diagnostics::alert(
                                "No se pudo liberar la instancia anterior de MicForge.",
                            );
                            return Ok(());
                        }
                    }
                    ui::native::FirstInstance::AlreadyRunning => {
                        diagnostics::alert("MicForge ya está abierto en esta sesión.");
                        return Ok(());
                    }
                }
            }
            acquired
        };
        let path = config::settings_path()?;
        let logs = path
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join("logs");
        std::fs::create_dir_all(&logs)?;
        diagnostics::install_panic_hook(logs.join("crash.log"), path.clone());
        music::recover_logged(&path);
        #[cfg(windows)]
        if args.iter().any(|arg| arg == "--post-reboot") {
            diagnostics::log(
                &path,
                "Recuperación tras reinicio: reenumerate dispositivos",
            );
            let ready = cable::post_reboot_recovery();
            diagnostics::log(
                &path,
                if ready {
                    "CABLE detectado tras reinicio"
                } else {
                    "CABLE sigue sin aparecer tras reinicio"
                },
            );
        }
        let result = ui::run(
            path.clone(),
            launch_minimized(args.iter().cloned()),
            launch_autostart(args.iter().cloned()),
        );
        music::recover_logged(&path);
        result
    })();
    #[cfg(windows)]
    if let Err(error) = &result {
        diagnostics::alert(&format!("No se pudo iniciar MicForge. {error}"));
    }
    result
}

fn launch_minimized(args: impl IntoIterator<Item = std::ffi::OsString>) -> bool {
    args.into_iter()
        .any(|arg| arg == "--minimized" || arg == "--autostart")
}

fn launch_autostart(args: impl IntoIterator<Item = std::ffi::OsString>) -> bool {
    args.into_iter().any(|arg| arg == "--autostart")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_isolated_mode_and_rejects_combined_privileged_commands() {
        use std::ffi::OsString;
        let args = |values: &[&str]| values.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(isolated_launch(&args(&[])), Ok(false));
        assert_eq!(isolated_launch(&args(&["--aislado=no"])), Ok(false));
        assert_eq!(
            isolated_launch(&args(&["--minimized", "--aislado"])),
            Ok(true)
        );
        for flag in [
            "--cable-helper",
            "--elevated-step",
            "--post-reboot",
            "--music-check",
        ] {
            assert_eq!(
                isolated_launch(&args(&[flag, "--aislado"])),
                Err(ISOLATED_NOTICE)
            );
            assert_eq!(isolated_launch(&args(&[flag])), Ok(false));
        }
    }

    #[test]
    fn isolated_mode_blocks_apo_changes_but_normal_mode_adds_the_include() {
        let path =
            std::env::temp_dir().join(format!("micforge-apo-isolated-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let config = path.join("config.txt");
        std::fs::write(&config, "Preamp: -2 dB\n").unwrap();
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    TEST_ISOLATED.set(true);
                    assert!(!music::writable(&path));
                    assert!(music::prepare_include(&path).is_err());
                    assert!(music::write_managed(&path, &music::Music::default(), false).is_err());
                    assert!(music::remove_managed(&path).is_err());
                    assert!(!music::recover(&path.join("absent.toml")).unwrap());
                })
                .join()
                .unwrap();
        });
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "Preamp: -2 dB\n");
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 1);
        assert!(!isolated());
        music::prepare_include(&path).unwrap();
        assert!(music::has_include(&path).unwrap());
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn parses_minimized_as_an_exact_flag() {
        assert!(launch_minimized(
            ["--another", "--minimized"].map(Into::into)
        ));
        assert!(!launch_minimized(
            ["--minimized=no", "minimized"].map(Into::into)
        ));
        assert!(launch_autostart(["--autostart"].map(Into::into)));
        assert!(launch_minimized(["--autostart"].map(Into::into)));
        assert!(!launch_autostart(["--minimized"].map(Into::into)));
    }

    /// Benchmark sintético: N segundos por la cadena DSP completa, sin mic/cable.
    /// Ejecutar: cargo test --release -- --ignored --nocapture dsp_throughput_benchmark
    #[test]
    #[ignore = "benchmark de throughput; ejecutar explicitamente"]
    fn dsp_throughput_benchmark() {
        use std::time::Instant;
        let settings = crate::config::Dsp::default();
        assert!(
            settings.enabled.iter().all(|v| *v),
            "bench requiere todas las etapas"
        );
        assert!(
            settings.denoise_strength > 0.0,
            "bench requiere supresion activa"
        );
        let params = std::sync::Arc::new(crate::dsp::Parameters::new(&settings));
        let mut processor = crate::dsp::Processor::new(settings);
        let seconds = 10usize;
        let frames = seconds * 100; // 10 ms a 48 kHz = 480 muestras
        let mut times = Vec::with_capacity(frames);
        let mut phase = 0.0f32;
        for frame in 0..frames {
            let start = Instant::now();
            for _ in 0..480 {
                phase += 0.017;
                let x = 0.18 * phase.sin() + 0.01 * (phase * 7.3).sin();
                processor.push(x, &params, |_| {});
            }
            if frame >= 20 {
                times.push(start.elapsed().as_secs_f64() * 1_000_000.0);
            }
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        let p99 = times[(times.len() as f64 * 0.99) as usize];
        let max = *times.last().unwrap();
        println!(
            "DSP_BENCH frames={} mean_us={:.1} p99_us={:.1} max_us={:.1} budget_pct_p99={:.1}",
            times.len(),
            mean,
            p99,
            max,
            p99 / 10_000.0 * 100.0
        );
    }
}
