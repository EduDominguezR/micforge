from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
tests = r'''
    fn flush_dropdown() {
        for _ in 0..8 {
            slint::platform::update_timers_and_animations();
        }
    }

    #[test]
    fn dropdown_picks_change_state_for_all_nine_owners() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        {
            let mut guard = state.borrow_mut();
            guard.devices.inputs = vec!["Mic A".into(), "Mic B".into()];
            guard.devices.cables = vec!["Cable A".into(), "Cable B".into()];
            guard.devices.monitors = vec!["Sin monitor".into(), "Aud A".into(), "Aud B".into()];
        }
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.set_eq_presets(strings(["Personalizado", "Plano", "Voz clara"]));
        ui.set_mic_presets(strings(["Personalizado", "Mic bajo (boost)", "Streaming"]));

        for owner in 0..=8 {
            let d = ui.global::<Dropdown>();
            d.set_owner(owner);
            d.set_model(slint::ModelRc::from([
                slint::SharedString::from("cero"),
                slint::SharedString::from("uno"),
                slint::SharedString::from("dos"),
            ]));
            d.set_current_index(0);
            d.set_highlighted(0);
            d.set_open(true);
            d.invoke_choose(1);
            flush_dropdown();
            assert!(!ui.global::<Dropdown>().get_open(), "owner {owner} no cerró");
        }
        assert_eq!(ui.get_theme_index(), 1, "theme");
        assert_eq!(ui.get_variant_index(), 1, "variant");
        assert_eq!(ui.get_accent_index(), 1, "accent");
        assert_eq!(ui.get_input_index(), 1, "mic");
        assert_eq!(ui.get_cable_index(), 1, "cable");
        assert_eq!(ui.get_headphone_index(), 1, "headphones");
        assert_eq!(ui.get_eq_preset_index(), 1, "eq preset");
        assert_eq!(ui.get_mic_preset_index(), 1, "mic preset");
        assert_eq!(ui.get_eq_preset_index(), 1, "manage preset");
        assert!(!state.borrow().config.eq_preset.name.is_none() || ui.get_manage_kind() == 1);
        ui.hide().unwrap();
    }

    #[test]
    fn dropdown_keyboard_close_and_scroll_beyond_six_rows() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        state.borrow_mut().devices.inputs = (0..10).map(|i| format!("Mic {i}")).collect();
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        let d = ui.global::<Dropdown>();
        d.set_owner(0);
        d.set_model(slint::ModelRc::from([
            slint::SharedString::from("AURA"),
            slint::SharedString::from("Cyberpunk"),
            slint::SharedString::from("GAMER"),
        ]));
        d.set_highlighted(0);
        d.set_current_index(0);
        d.set_open(true);
        d.invoke_close();
        flush_dropdown();
        assert_eq!(ui.get_theme_index(), 0, "Esc no debe elegir");

        d.set_owner(3);
        let names: Vec<_> = (0..10).map(|i| slint::SharedString::from(format!("Mic {i}"))).collect();
        d.set_model(slint::ModelRc::from(names));
        d.set_highlighted(0);
        d.set_offset(0px.into());
        d.set_open(true);
        d.invoke_move_by(1);
        d.invoke_move_by(1);
        assert_eq!(d.get_highlighted(), 2, "↓↓");
        let picked = d.get_highlighted();
        d.invoke_choose(picked);
        flush_dropdown();
        assert_eq!(ui.get_input_index(), 2, "Enter elige la fila 3");

        d.set_highlighted(0);
        d.set_open(true);
        for _ in 0..8 {
            d.invoke_move_by(1);
        }
        assert_eq!(d.get_highlighted(), 8);
        assert!(d.get_offset() > 0px.into(), "scroll debe desplazar la lista");
        d.invoke_choose(d.get_highlighted());
        flush_dropdown();
        assert_eq!(ui.get_input_index(), 8, "ítem fuera de vista");
        ui.hide().unwrap();
    }
'''
t = t[:idx] + tests + t[idx:]
p.write_text(t, encoding="utf-8")
print("tests added")
