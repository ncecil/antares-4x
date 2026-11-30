//! Geometry and presentation time shared by orbital views.
use eframe::egui::{Color32, Pos2, Shape, Stroke, Ui, Vec2, vec2};
use std::time::Duration;

pub fn radii(slot: u8) -> Vec2 {
    match slot {
        0 => vec2(46.4, 24.2),
        1 => vec2(70.4, 37.2),
        2 => vec2(94.9, 50.2),
        3 => vec2(119.9, 63.2),
        _ => vec2(142.3, 75.1),
    }
}

/// A single etched orbit, with graduations drawn across the ellipse at its left and right edges.
pub fn focus_guide(center: Pos2, slot: u8, scale: f32) -> Shape {
    let radii = radii(slot) * scale;
    let ink = Stroke::new(0.65 * scale, Color32::from_rgb(145, 169, 146));
    let mut marks = Vec::with_capacity(11);
    marks.push(Shape::ellipse_stroke(center, radii, ink));
    for side in [-1., 1.] {
        for tick in -2_i32..=2 {
            let y = tick as f32 * 2.6 * scale;
            let x = side * radii.x * (1. - (y / radii.y).powi(2)).sqrt();
            let at = center + vec2(x, y);
            let normal = vec2(x / radii.x.powi(2), y / radii.y.powi(2)).normalized();
            let half_tick = if tick == 0 { 2.9 } else { 1.8 };
            let offset = normal * half_tick * scale;
            marks.push(Shape::line_segment([at - offset, at + offset], ink));
        }
    }
    Shape::Vec(marks)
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
