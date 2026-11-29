from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn mouse_click_opens_and_selects_from_dropdown() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let adapter: i_slint_core::window::WindowAdapterRc = window.clone();

        // Click en el selector de tema de la cabecera.
        i_slint_core::tests::slint_send_mouse_click(625.0, 38.0, &adapter);
        flush_dropdown();
        assert!(ui.global::<Dropdown>().get_open(), "el clic no abrió el desplegable");

        // Click en la segunda fila (Cyberpunk).
        i_slint_core::tests::slint_send_mouse_click(655.0, 90.0, &adapter);
        flush_dropdown();
        assert_eq!(ui.get_theme_index(), 1, "el clic en la fila no eligió");
        ui.hide().unwrap();
    }

    #[test]
    fn navigation_back_and_escape_close_advanced() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        ui.set_config_open(true);
        flush_dropdown();
        assert_eq!(ui.global::<Navigation>().get_view(), 1);
        ui.invoke_nav_back();
        flush_dropdown();
        assert!(!ui.get_config_open(), "Volver no cerró Avanzado");

        ui.set_config_open(true);
        flush_dropdown();
        ui.global::<Navigation>().invoke_back();
        flush_dropdown();
        assert!(!ui.get_config_open(), "Esc no cerró Avanzado");
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("tests ok")
