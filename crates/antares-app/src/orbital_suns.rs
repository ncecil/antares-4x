//! Stellar surface and atmospheric motion in system views.
use crate::art::{Art, picture};
use antares_sim::{Star, StarClass};
use eframe::egui::{epaint::Vertex, *};
use std::f32::consts::TAU;

pub fn paint(ui: &Ui, art: &Art, star: &Star, center: Pos2, scale: f32) {
    use StarClass::*;
    let sprite = &art.stars[star.class as usize];
    let (diameter, period) = match star.class {
        Blue => (1.18, 7.0),
        White => (1.02, 14.0),
        Yellow => (1.00, 10.0),
        Orange => (0.92, 16.0),
        Red => (1.26, 20.0),
        Brown => (0.85, 17.0),
        BlackHole => {
            picture(
                ui,
                &sprite.sun,
                Rect::from_center_size(center, sprite.sun_size * scale),
            );
            return;
        }
    };
    let rect = Rect::from_center_size(center, Vec2::splat(sprite.sun_size.x * scale * diameter));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let time = art.orbital_clock.sample(ui);
    let phase = TAU * ((time / period + f64::from(star.id.0) * 0.381966).fract() as f32);
    let mut mesh = Mesh::with_texture(sprite.sun.id());
    const STEPS: u32 = 24;
    mesh.reserve_vertices(((STEPS + 1) * (STEPS + 1)) as usize);
    mesh.reserve_triangles((STEPS * STEPS * 2) as usize);
    for row in 0..=STEPS {
        for col in 0..=STEPS {
            let uv = pos2(col as f32 / STEPS as f32, row as f32 / STEPS as f32);
            let p = uv.to_vec2() * 2.0 - Vec2::splat(1.0);
            let (offset, light) = motion(star.class, p, phase);
            mesh.vertices.push(Vertex {
                pos: center + (p + offset) * rect.size() * 0.5,
                uv,
                color: Color32::from_gray((light * 255.0).round() as u8),
            });
            if row < STEPS && col < STEPS {
                let i = row * (STEPS + 1) + col;
                let j = i + STEPS + 1;
                mesh.add_triangle(i, i + 1, j);
                mesh.add_triangle(i + 1, j + 1, j);
            }
        }
    }
    ui.painter().add(mesh);
}

// Coordinates are relative to the painted disc. Keep the center of emission
// steady while changing local flow or brightness inside its atmosphere.
fn motion(class: StarClass, p: Vec2, phase: f32) -> (Vec2, f32) {
    use StarClass::*;
    let radius = p.length();
    let face = (1.0 - radius * radius).max(0.0);
    let wave = |angle: f32| 0.5 + 0.5 * angle.sin();
    match class {
        Blue => {
            let wind = p.x.abs() * wave(phase - 7.0 * p.x.abs());
            (vec2(0.07 * p.x * wind, 0.0), 1.0 - 0.20 * wind)
        }
        White => {
            let halo = ((radius - 0.30) * 2.0).clamp(0.0, 1.0);
            (
                p * (0.06 * halo * phase.sin()),
                1.0 - 0.15 * halo * wave(phase),
            )
        }
        Yellow => {
            let loop_weight = ((p.x - p.y) * 1.5).clamp(0.0, 1.0) * radius.min(1.0);
            let rise = wave(phase);
            (
                vec2(0.032, -0.085) * (rise * loop_weight),
                1.0 - 0.18 * (1.0 - rise) * loop_weight,
            )
        }
        Orange => {
            let activity = wave(phase + 4.5 * p.x - 2.8 * p.y);
            (
                vec2(0.078 * phase.sin(), 0.012 * (phase + p.x).cos()) * face,
                1.0 - 0.23 * activity * face,
            )
        }
        Red => {
            let cell = phase + 3.7 * p.x - 2.4 * p.y;
            (
                vec2(0.041 * cell.cos(), 0.039 * (phase + 3.5 * p.y).sin()) * face,
                0.84 + 0.16 * wave(cell),
            )
        }
        Brown => {
            let band = phase + 7.0 * p.y;
            (
                vec2(0.105 * band.sin() * face, 0.0),
                1.0 - 0.14 * face * wave(band - 2.5 * p.x),
            )
        }
        BlackHole => (Vec2::ZERO, 1.0),
    }
}
