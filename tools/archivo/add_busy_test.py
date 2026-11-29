from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    #[test]
    fn theme_change_survives_busy_state() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        let guard = state.borrow_mut();
        ui.invoke_theme_changed(1);
        drop(guard);
        for _ in 0..12 {
            flush_dropdown();
        }
        assert_eq!(ui.get_theme_index(), 1, "cambio perdido con RefCell ocupado");
        ui.hide().unwrap();
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("ok")
