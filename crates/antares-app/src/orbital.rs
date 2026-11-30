//! Geometry and presentation time shared by orbital views.
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, Ui, Vec2, epaint::PathStroke, vec2};
use std::{f32::consts::TAU, time::Duration};

pub fn radii(slot: u8) -> Vec2 {
    match slot {
        0 => vec2(46.4, 24.2),
        1 => vec2(70.4, 37.2),
        2 => vec2(94.9, 50.2),
        3 => vec2(119.9, 63.2),
        _ => vec2(142.3, 75.1),
    }
}

/// A short amber arc registers the world's position. The rest of its track
/// recedes toward the back of the orbital plane.
pub fn guide(painter: &Painter, center: Pos2, radii: Vec2, angle: f32, scale: f32) -> Pos2 {
    let point = |lag: f32| {
        let (sin, cos) = (angle - lag).sin_cos();
        center + radii * vec2(cos, -sin)
    };
    let world = point(0.);
    const TAIL: f32 = 0.82;
    let trail = (0..=16).map(|i| point(TAIL * i as f32 / 16.)).collect();
    let tail_chord = 2. * (TAIL * 0.5).sin();
    painter.add(Shape::line(
        trail,
        PathStroke::new_uv(0.95 * scale, move |_, p| {
            let t = (1. - ((p - world) / radii).length() / tail_chord).clamp(0., 1.);
            Color32::from_rgba_unmultiplied(228, 185, 119, (28. + 158. * t) as u8)
        }),
    ));

    // Longer open arcs read differently from the granular asteroid belt.
    let divisions = (radii.x / (4.8 * scale)).round() as usize;
    let step = (TAU - TAIL) / divisions as f32;
    for i in 0..divisions {
        let start = TAIL + (i as f32 + 0.12) * step;
        let arc = (0..=4)
            .map(|j| point(start + 0.76 * step * j as f32 / 4.))
            .collect();
        let near = (1. - (angle - start - 0.38 * step).sin()) * 0.5;
        let ink = Color32::from_rgba_unmultiplied(109, 150, 163, (54. + 82. * near) as u8);
        painter.add(Shape::line(arc, Stroke::new(0.74 * scale, ink)));
    }
    world
}

#[derive(Default)]
pub struct OrbitalClock {
    elapsed: f64,
    previous: Option<f64>,
}

impl OrbitalClock {
    pub fn update(&mut self, now: f64, enabled: bool) {
        if let Some(previous) = self.previous {
            self.elapsed += now - previous;
        }
        self.previous = enabled.then_some(now);
    }

    /// Only visible orbital art asks for another frame.
    pub fn sample(&self, ui: &Ui) -> f64 {
        if self.previous.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        self.elapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentation_time_outlasts_a_planet_rotation_and_excludes_paused_time() {
        let mut clock = OrbitalClock::default();
        clock.update(31.0, true);
        clock.update(33.5, true);
        assert_eq!(clock.elapsed, 2.5);
        clock.update(46.0, false);
        clock.update(72.0, false);
        assert_eq!(clock.elapsed, 15.0);
        clock.update(76.0, true);
        assert_eq!(clock.elapsed, 15.0);
        clock.update(81.0, true);
        assert_eq!(clock.elapsed, 20.0);
    }
}
