//! Presentation shared by the system inspector, settlement, survey and target selection windows.
use super::{Chrome, released};
use crate::art::{Panel, UV};
use eframe::egui::*;

const PHOSPHOR: Color32 = Color32::from_rgb(169, 203, 238);

pub(super) fn load(ctx: &Context) -> TextureHandle {
    let im = image::load_from_memory(include_bytes!("../../assets/orbital-console.png"))
        .expect("built-in orbital console")
        .into_rgba8();
    ctx.load_texture(
        "Orbital console",
        ColorImage::from_rgba_unmultiplied(
            [im.width() as usize, im.height() as usize],
            im.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}

pub fn legend(ui: &Ui, rect: Rect, text: &str, height: f32, ink: Color32) {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let layout = |size| p.layout_no_wrap(text.to_owned(), FontId::proportional(size), ink);
    let mut line = layout(height);
    if line.size().x > rect.width() {
        line = layout(height * rect.width() / line.size().x);
    }
    p.galley(rect.center() - line.size() * 0.5, line, ink);
}

impl Chrome {
    pub fn orbital_window(&self, ui: &Ui, panel: &Panel, title: &str) {
        ui.painter()
            .image(self.orbital.id(), panel.rect, UV, Color32::WHITE);
        let glass = panel.area(16., 11., 315., 23.);
        legend(ui, glass, title, glass.height() * 0.81, PHOSPHOR);
    }

    pub fn orbital_key(&self, ui: &mut Ui, panel: &Panel, caption: &str, help: &str) -> bool {
        let area = panel.area(263., 236., 67., 23.);
        let key = self.blank_key(ui, area, help, false, |p, face, height, ink| {
            p.text(
                face.center(),
                Align2::CENTER_CENTER,
                caption,
                FontId::proportional(height),
                ink,
            );
        });
        released(&key)
    }
}

/// Four red sight marks leave the planetary illustration visible at every size.
pub fn reticle(ui: &Ui, body: Rect, scale: f32) {
    let outer = body.expand(3. * scale);
    let size = (outer.width().min(outer.height()) * 0.23).min(5.5 * scale);
    for (corner, x, y) in [
        (outer.left_top(), 1., 1.),
        (outer.right_top(), -1., 1.),
        (outer.left_bottom(), 1., -1.),
        (outer.right_bottom(), -1., -1.),
    ] {
        let triangle = [
            corner,
            corner + vec2(x * size, 0.),
            corner + vec2(0., y * size),
        ];
        ui.painter().add(Shape::convex_polygon(
            triangle.to_vec(),
            Color32::from_rgb(234, 81, 54),
            Stroke::new(0.55 * scale, Color32::from_rgb(81, 30, 30)),
        ));
    }
}
