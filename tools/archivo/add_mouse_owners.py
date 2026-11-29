from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn mouse_click_opens_each_visible_owner() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let adapter: i_slint_core::window::WindowAdapterRc = window.clone();
        ui.set_eq_presets(strings(["Personalizado", "Plano", "Voz clara"]));
        ui.set_mic_presets(strings(["Personalizado", "Mic bajo (boost)", "Streaming"]));

        // (x, y, owner esperado): tema, variante, acento, preset EQ, preset mic.
        for (x, y, owner) in [
            (625.0, 38.0, 0),
            (760.0, 38.0, 1),
            (885.0, 38.0, 2),
            (270.0, 155.0, 6),
            (745.0, 155.0, 7),
        ] {
            i_slint_core::tests::slint_send_mouse_click(x, y, &adapter);
            flush_dropdown();
            let d = ui.global::<Dropdown>();
            assert!(d.get_open(), "owner {owner}: el clic en ({x},{y}) no abrió");
            assert_eq!(d.get_owner(), owner, "owner incorrecto");
            d.invoke_close();
            flush_dropdown();
        }
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("ok")
