//! The cast perimeter, physical Game key and five curved instruments share an orthographic atlas.
use super::{Chrome, DeckLayout, pressure_key};
use eframe::egui::text::LayoutJob;
use eframe::egui::*;

pub(super) struct FrameArt(TextureHandle);

impl FrameArt {
    pub(super) fn new(ctx: &Context) -> Self {
        let image = image::load_from_memory(include_bytes!("../../assets/galaxy-console.png"))
            .expect("built-in galaxy console")
            .into_rgba8();
        let pixels = ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        Self(ctx.load_texture("Galaxy instrument housing", pixels, TextureOptions::LINEAR))
    }

    fn draw(&self, p: &Painter, dest: Rect, xywh: [f32; 4], tint: Color32) {
        if !dest.is_positive() {
            return;
        }
        let [x, y, w, h] = xywh;
        let size = self.0.size_vec2() / 4.;
        let uv = Rect::from_min_max(
            (vec2(x, y) / size).to_pos2(),
            (vec2(x + w, y + h) / size).to_pos2(),
        );
        p.image(self.0.id(), dest, uv, tint);
    }
}

const SIDE: f32 = 9.;
const TOP: f32 = 12.;
const CORNER: f32 = 16.;

impl DeckLayout {
    fn game_socket(&self) -> Rect {
        Rect::from_center_size(
            self.field.center_top() + vec2(0., 10.5 * self.scale),
            vec2(76., 21.) * self.scale,
        )
    }
    pub(super) fn perimeter_covers(&self, pos: Pos2) -> bool {
        if !self.field.contains(pos) {
            return false;
        }
        let distance = (pos.x - self.field.left()).min(self.field.right() - pos.x) / self.scale;
        let y = (pos.y - self.field.top()) / self.scale;
        distance < SIDE
            || y < TOP
            || (distance < CORNER && y < 14.)
            || self.game_socket().contains(pos)
    }
}

impl Chrome {
    pub fn map_frame(&self, ui: &mut Ui, layout: &DeckLayout, label: &str) -> Response {
        let r = layout.field;
        let unit = layout.scale;
        let p = ui.painter();
        let tint = if ui.is_enabled() {
            Color32::WHITE
        } else {
            Color32::from_gray(142)
        };
        let width = unit * SIDE;
        let top = r.top() + unit * TOP;
        // Render the end clamps at their authored size on both rails.
        let ys = [top, top + 7. * unit, r.bottom() - 7. * unit, r.bottom()];
        for (i, (y, h)) in [(24., 7.), (32., 104.), (137., 7.)].into_iter().enumerate() {
            let band = ys[i]..=ys[i + 1];
            self.frame.draw(
                p,
                Rect::from_x_y_ranges(r.left()..=r.left() + width, band.clone()),
                [112., y, 9., h],
                tint,
            );
            self.frame.draw(
                p,
                Rect::from_x_y_ranges(r.right() - width..=r.right(), band),
                [121., y, -9., h],
                tint,
            );
        }
        let left = r.left() + CORNER * unit;
        let right = r.right() - CORNER * unit;
        for (x, src) in [(r.left(), 112.), (right, 228.)] {
            self.frame.draw(
                p,
                Rect::from_min_size(pos2(x, r.top()), vec2(CORNER, 14.) * unit),
                [src, 0., CORNER, 14.],
                tint,
            );
        }
        let count = ((right - left) / (98. * unit)).round().max(1.) as usize;
        for i in 0..count {
            let x = |step| left + (right - left) * step as f32 / count as f32;
            self.frame.draw(
                p,
                Rect::from_x_y_ranges(x(i)..=x(i + 1), r.top()..=top),
                [129., 0., 98., TOP],
                tint,
            );
        }
        let socket = layout.game_socket();
        pressure_key(
            ui,
            ui.id().with("galaxy Game"),
            socket,
            label,
            false,
            |p, phase, tint, hover| {
                self.frame
                    .draw(p, socket, [112., 152. + 23. * phase as f32, 76., 21.], tint);
                super::keys::reflect(p, socket, super::keys::Cap::Game, hover);
                let face = Rect::from_center_size(
                    socket.center() + vec2(0., (phase as f32 * 0.35 - 0.9) * unit),
                    vec2(43., 15.) * unit,
                );
                super::keys::legend(p, face, "Game", 11.6 * unit, phase >= 2, tint);
            },
        )
    }

    pub fn instrument_tower(&self, ui: &Ui, bounds: Rect) -> Instruments {
        let unit = (bounds.width() / 103.).min(bounds.height() / 420.);
        let extra = (bounds.height() - 420. * unit).max(0.);
        let tint = if ui.is_enabled() {
            Color32::WHITE
        } else {
            Color32::from_gray(142)
        };
        // Keep the date and Turn anchored. Each bay retains square glass as more
        // of the ventilated casting is exposed between sockets on tall screens.
        let spacing = extra / 6.;
        let tower = Instruments {
            origin: bounds.min,
            unit,
            spacing,
        };
        if spacing < 0.01 {
            self.frame
                .draw(ui.painter(), bounds, [0., 0., 103., 420.], tint);
            return tower;
        }
        let mut y = bounds.top();
        let mut band = |source: [f32; 4], height| {
            let dest = Rect::from_x_y_ranges(bounds.x_range(), y..=y + height);
            self.frame.draw(ui.painter(), dest, source, tint);
            y += height;
        };
        band([0., 0., 103., 46.], 46. * unit);
        let vent_height = (spacing / unit).min(104.);
        let vent = [112., 308. - vent_height / 2., 103., vent_height];
        for i in 0..5 {
            band(vent, spacing);
            band([0., 46. + 74. * i as f32, 103., 74.], 74. * unit);
        }
        band(vent, spacing);
        band([0., 416., 103., 4.], 4. * unit);
        tower
    }
}

pub struct Instruments {
    origin: Pos2,
    unit: f32,
    spacing: f32,
}
impl Instruments {
    pub fn date(&self) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(21., 16.) * self.unit,
            vec2(61., 17.) * self.unit,
        )
    }
    pub fn monitor(&self, i: usize) -> Rect {
        Rect::from_min_size(
            self.origin
                + vec2(14.5, 46. + 74. * i as f32) * self.unit
                + vec2(0., self.spacing * (i + 1) as f32),
            Vec2::splat(74. * self.unit),
        )
    }
}

/// Set one live line of CRT type with a dark edge against the lit picture. A
/// capacity suffix remains steady when the available count pulses below zero.
pub fn readout(ui: &Ui, rect: Rect, value: &str, suffix: &str, warning: bool) {
    let normal = Color32::from_rgb(243, 238, 225);
    let ink = if warning {
        let pulse = ui.input(|i| (i.time * 5.).cos()) as f32;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(84));
        Color32::from_rgb(255, (127. + 42. * pulse) as u8, 83)
    } else {
        normal
    };
    let compose = |height| {
        let mut job = LayoutJob::default();
        for (text, color) in [(value, ink), (suffix, normal)] {
            job.append(
                text,
                0.,
                TextFormat {
                    font_id: FontId::proportional(height),
                    color,
                    ..Default::default()
                },
            );
        }
        ui.fonts(|f| f.layout_job(job))
    };
    let mut galley = compose(rect.height());
    if galley.size().x > rect.width() {
        galley = compose(rect.height() * rect.width() / galley.size().x);
    }
    let pos = rect.center() - galley.size() * 0.5;
    let edge = (rect.height() * 0.075).max(0.7);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for d in [
        vec2(-edge, 0.),
        vec2(edge, 0.),
        vec2(0., -edge),
        vec2(0., edge),
    ] {
        p.galley_with_override_text_color(pos + d, galley.clone(), Color32::from_rgb(13, 13, 16));
    }
    p.galley(pos, galley, normal);
}
