from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
anchor = """    let ui = Studio::new()?;
"""
addition = anchor + r'''    #[cfg(windows)]
    {
        use windows::{
            Win32::Foundation::RECT,
            Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA},
        };
        let mut area = RECT::default();
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut area as *mut RECT).cast()),
                0,
            );
        }
        let scale = ui.window().with_winit_window(|w| w.scale_factor()) as f32;
        let design_w = 960.0f32 * scale;
        let design_h = 620.0f32 * scale;
        let limit_w = (area.right - area.left) as f32 * 0.9;
        let limit_h = (area.bottom - area.top) as f32 * 0.9;
        let width = design_w.min(limit_w).max(820.0) as u32;
        let height = design_h.min(limit_h).max(540.0) as u32;
        ui.window().set_size(slint::PhysicalSize::new(width, height));
    }
'''
assert anchor in t
t = t.replace(anchor, addition, 1)
p.write_text(t, encoding="utf-8")
print("size ok")
