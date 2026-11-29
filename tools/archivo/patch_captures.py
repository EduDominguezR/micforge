from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                }
            }
        }
        ui.hide().unwrap();
"""
new = """                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }

                    // Misma pantalla con el desplegable abierto sobre medidor y perillas.
                    let dropdown = ui.global::<Dropdown>();
                    dropdown.set_model(slint::ModelRc::from(vec![
                        slint::SharedString::from("Personalizado"),
                        slint::SharedString::from("Mic bajo (boost)"),
                        slint::SharedString::from("Voz clara"),
                        slint::SharedString::from("Streaming cálido"),
                        slint::SharedString::from("Sala ruidosa"),
                        slint::SharedString::from("Laptop integrado"),
                    ]));
                    dropdown.set_owner(1);
                    dropdown.set_current_index(1);
                    dropdown.set_highlighted(1);
                    dropdown.set_anchor_x(size.width as f32 - 220.0);
                    dropdown.set_anchor_y(210.0);
                    dropdown.set_anchor_w(150.0);
                    dropdown.set_anchor_h(33.0);
                    dropdown.set_open(true);
                    slint::platform::update_timers_and_animations();
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!(
                        "{label}-dropdown-{}x{}.ppm",
                        size.width, size.height
                    ));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\\n{} {}\\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                    dropdown.set_open(false);
                }
            }
        }
        ui.hide().unwrap();
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("captures ok")
