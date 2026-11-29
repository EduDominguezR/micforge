from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn theme_change_after_three_failed_retries_is_logged_and_not_applied() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let log = state.borrow().path.clone();
        let _ = std::fs::remove_file(&log);

        let guard = state.borrow_mut();
        ui.invoke_theme_changed(2);
        for _ in 0..6 {
            flush_dropdown();
        }
        drop(guard);
        flush_dropdown();

        assert_eq!(ui.get_theme_index(), 0, "tema no aplicado no debe mostrarse");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(text.contains("descartado"), "el descarte debe quedar en el log: {text}");
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("ok")
