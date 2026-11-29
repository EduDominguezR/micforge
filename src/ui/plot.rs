use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};

pub struct Plot(SharedPixelBuffer<Rgba8Pixel>);

impl Plot {
    const WIDTH: usize = 384;
    const HEIGHT: usize = 128;

    pub fn new() -> Self {
        Self(SharedPixelBuffer::new(
            Self::WIDTH as u32,
            Self::HEIGHT as u32,
        ))
    }

    pub fn trace(&mut self, values: &[f32], color: Color, thickness: f32) {
        if values.len() < 2 {
            return;
        }
        let pixels = self.0.make_mut_slice();
        let x_scale = (values.len() - 1) as f32 / (Self::WIDTH - 1) as f32;
        let mut previous = values[0] * (Self::HEIGHT - 1) as f32;
        for x in 0..Self::WIDTH {
            let index = x as f32 * x_scale;
            let base = (index as usize).min(values.len() - 2);
            let fraction = index - base as f32;
            let y = (values[base] + fraction * (values[base + 1] - values[base]))
                * (Self::HEIGHT - 1) as f32;
            let low = y.min(previous);
            let high = y.max(previous);
            let start = (low - thickness).floor().max(0.0) as usize;
            let end = ((high + thickness).ceil() as usize).min(Self::HEIGHT - 1);
            for row in start..=end {
                let distance = (low - row as f32).max(row as f32 - high).max(0.0);
                let alpha =
                    ((thickness - distance).clamp(0.0, 1.0) * color.alpha() as f32).round() as u8;
                if alpha > 0 {
                    blend(&mut pixels[row * Self::WIDTH + x], color, alpha);
                }
            }
            previous = y;
        }
    }

    pub fn response(&mut self, values: &[f32], colors: [Color; 3]) {
        if values.len() < 2 {
            return;
        }
        let pixels = self.0.make_mut_slice();
        let width = (Self::WIDTH - 1) as f32;
        let height = (Self::HEIGHT - 1) as f32;
        for x in 0..Self::WIDTH {
            let position = x as f32 / width;
            let sample = position * (values.len() - 1) as f32;
            let index = (sample as usize).min(values.len() - 2);
            let y = (values[index] + (sample - index as f32) * (values[index + 1] - values[index]))
                * height;
            let stop = usize::from(position >= 0.5);
            let blend_at = position * 2.0 - stop as f32;
            let color = colors[stop].mix(&colors[stop + 1], 1.0 - blend_at);
            for row in (y - 2.0).floor().max(0.0) as usize..Self::HEIGHT {
                let distance = row as f32 - y;
                let fill = if distance > 0.0 {
                    76.5 * (1.0 - distance / height)
                } else {
                    0.0
                };
                let stroke = (2.0 - distance.abs()).clamp(0.0, 1.0);
                let alpha = (fill + (255.0 - fill) * stroke).round() as u8;
                blend(&mut pixels[row * Self::WIDTH + x], color, alpha);
            }
        }
    }

    pub fn node(&mut self, x: f32, y: f32, color: Color) {
        let x = (x.clamp(0.0, 1.0) * (Self::WIDTH - 1) as f32).round() as usize;
        let y = (y.clamp(0.0, 1.0) * (Self::HEIGHT - 1) as f32).round() as usize;
        let pixels = self.0.make_mut_slice();
        for row in y.saturating_sub(2)..=(y + 2).min(Self::HEIGHT - 1) {
            for column in x.saturating_sub(2)..=(x + 2).min(Self::WIDTH - 1) {
                blend(&mut pixels[row * Self::WIDTH + column], color, 255);
            }
        }
    }

    #[cfg(any(windows, test))]
    pub fn ghosts(&mut self, trails: &[[f32; 96]; 3]) {
        for (i, trail) in trails.iter().enumerate().rev() {
            let color = if i % 2 == 0 {
                Color::from_argb_u8([130, 76, 33][i], 0, 229, 255)
            } else {
                Color::from_argb_u8(76, 255, 46, 136)
            };
            self.trace(trail, color, 1.3);
        }
    }

    pub fn clear(&mut self) {
        self.0.make_mut_slice().fill(Rgba8Pixel::default());
    }

    pub fn snapshot(&self) -> Image {
        Image::from_rgba8_premultiplied(self.0.clone())
    }

    pub fn image(self) -> Image {
        Image::from_rgba8_premultiplied(self.0)
    }
}

fn blend(dest: &mut Rgba8Pixel, color: Color, alpha: u8) {
    let over = |src: u8, dst: u8| {
        ((u16::from(src) * u16::from(alpha) + u16::from(dst) * (255 - u16::from(alpha)) + 127)
            / 255) as u8
    };
    dest.r = over(color.red(), dest.r);
    dest.g = over(color.green(), dest.g);
    dest.b = over(color.blue(), dest.b);
    dest.a = over(255, dest.a);
}
