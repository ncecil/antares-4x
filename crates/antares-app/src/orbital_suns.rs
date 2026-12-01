//! Painted stellar coronae in the orbital viewer. Each sheet holds a ten-second loop.
use crate::art::{Art, UV};
use antares_sim::{Star, StarClass};
use eframe::egui::*;

const COLUMNS: usize = 20;
const ROWS: usize = 10;
const LOOP_SECONDS: f64 = 10.0;
const SHEETS: [&[u8]; 6] = [
    include_bytes!("../assets/orbital-suns/blue.png"),
    include_bytes!("../assets/orbital-suns/white.png"),
    include_bytes!("../assets/orbital-suns/yellow.png"),
    include_bytes!("../assets/orbital-suns/orange.png"),
    include_bytes!("../assets/orbital-suns/red.png"),
    include_bytes!("../assets/orbital-suns/brown.png"),
];

/// Frames are square and cropped symmetrically around the steady stellar core.
pub(super) fn load(ctx: &Context, index: usize) -> (TextureHandle, Vec2) {
    let sheet = image::load_from_memory(SHEETS[index])
        .expect("embedded orbital sun")
        .into_rgba8();
    let size = [sheet.width() as usize, sheet.height() as usize];
    let frame_width = size[0] / COLUMNS;
    assert_eq!(size, [frame_width * COLUMNS, frame_width * ROWS]);
    // Match the artwork's sRGB compositing over the dark orbital field.
    // Linear-light premultiplication would make the faint outer corona too bright.
    let pixels = sheet
        .pixels()
        .map(|pixel| {
            let [r, g, b, a] = pixel.0;
            let premultiply = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            Color32::from_rgba_premultiplied(premultiply(r), premultiply(g), premultiply(b), a)
        })
        .collect();
    let texture = ctx.load_texture(
        format!("Orbital sun {:?}", StarClass::ALL[index]),
        ColorImage { size, pixels },
        TextureOptions::LINEAR,
    );
    // The paintings were composed at 1.875 pixels per orbital layout unit.
    (texture, Vec2::splat(frame_width as f32 / 1.875))
}

fn frame_uv(seconds: f64) -> Rect {
    let frame =
        (seconds.rem_euclid(LOOP_SECONDS) * (COLUMNS * ROWS) as f64 / LOOP_SECONDS) as usize;
    let step = vec2(1.0 / COLUMNS as f32, 1.0 / ROWS as f32);
    let cell = vec2((frame % COLUMNS) as f32, (frame / COLUMNS) as f32);
    Rect::from_min_size((cell * step).to_pos2(), step)
}

pub fn paint(ui: &Ui, art: &Art, star: &Star, center: Pos2, scale: f32) {
    let sprite = &art.stars[star.class as usize];
    let rect = Rect::from_center_size(center, sprite.sun_size * scale);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let uv = if star.class == StarClass::BlackHole {
        UV
    } else {
        let offset = f64::from(star.id.0) * 0.381966 * LOOP_SECONDS;
        frame_uv(art.orbital_clock.sample(ui) + offset)
    };
    ui.painter()
        .image(sprite.sun.id(), rect, uv, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_uses_every_tile_in_row_order_and_returns_to_the_first() {
        for frame in 0..COLUMNS * ROWS {
            let seconds = (frame as f64 + 0.5) * LOOP_SECONDS / (COLUMNS * ROWS) as f64;
            let uv = frame_uv(seconds);
            assert_eq!((uv.center().x * COLUMNS as f32) as usize, frame % COLUMNS);
            assert_eq!((uv.center().y * ROWS as f32) as usize, frame / COLUMNS);
        }
        assert_eq!(frame_uv(LOOP_SECONDS), frame_uv(0.0));
    }
}
