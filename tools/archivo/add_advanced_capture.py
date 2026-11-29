from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
anchor = """                    dropdown.set_open(false);
                }
            }
        }
        ui.hide().unwrap();
"""
add = """                    dropdown.set_open(false);

                    ui.invoke_change_config_open(true);
                    slint::platform::update_timers_and_animations();
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!(
                        "{label}-advanced-{}x{}.ppm",
                        size.width, size.height
                    ));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\\n{} {}\\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                    ui.invoke_change_config_open(false);
                }
            }
        }
        ui.hide().unwrap();
"""
assert anchor in t
p.write_text(t.replace(anchor, add, 1), encoding="utf-8")
print("ok")
