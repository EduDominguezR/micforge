from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("        for _ in 0..8 {\n            slint::platform::update_timers_and_animations();\n        }",
              "        for _ in 0..8 {\n            i_slint_core::tests::slint_mock_elapsed_time(50);\n            slint::platform::update_timers_and_animations();\n        }", 1)
t = t.replace("i_slint_core::tests::slint_send_mouse_click(655.0, 90.0, &adapter);",
              "i_slint_core::tests::slint_send_mouse_click(655.0, 120.0, &adapter);", 1)
p.write_text(t, encoding="utf-8")
print("ok")
