from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn captures_button_states_headless() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let mut settings = config::Config::default();
        settings.theme = 1;
        settings.variant = 0;
        settings.accent = 0;
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        theme::apply(&ui, &settings, assets, true);
        let output = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR").map(PathBuf::from);
        if let Some(dir) = output {
            use std::io::Write as _;
            for size in [PhysicalSize::new(960, 620), PhysicalSize::new(1093, 614)] {
                window.set_size(size);
                for state in -1..=3 {
                    ui.global::<crate::TestState>().set_button_state(state);
                    slint::platform::update_timers_and_animations();
                    let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!("cyber-yellow-state-{}-{}x{}.ppm", state, size.width, size.height));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                }
            }
            ui.global::<crate::TestState>().set_button_state(-1);
        }
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("ok")
