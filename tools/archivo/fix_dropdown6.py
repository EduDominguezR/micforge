from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn seven_theme_states_are_reachable_only_from_dropdown() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let d = ui.global::<Dropdown>();
        let options = |n: usize| {
            slint::ModelRc::from(
                (0..n)
                    .map(|i| slint::SharedString::from(format!("opción {i}")))
                    .collect::<Vec<_>>()
                    .as_slice(),
            )
        };
        let states = [
            (0usize, 0usize, 0usize),
            (0, 1, 1),
            (0, 1, 2),
            (1, 0, 0),
            (1, 1, 1),
            (2, 0, 0),
            (2, 2, 0),
        ];
        for (theme, variant, accent) in states {
            d.set_owner(0);
            d.set_model(options(3));
            d.set_open(true);
            d.invoke_choose(theme as i32);
            flush_dropdown();
            d.set_owner(1);
            d.set_model(options(3));
            d.set_open(true);
            d.invoke_choose(variant as i32);
            flush_dropdown();
            if theme != 2 {
                d.set_owner(2);
                d.set_model(options(3));
                d.set_open(true);
                d.invoke_choose(accent as i32);
                flush_dropdown();
            }
            assert_eq!(ui.get_theme_index(), theme as i32, "tema");
            assert_eq!(ui.get_variant_index(), variant as i32, "variante");
            if theme != 2 {
                assert_eq!(ui.get_accent_index(), accent as i32, "acento");
            }
        }
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("test7 ok")
