//! Live legends on the metal switch. A single skin belongs to each egui context.
use crate::{
    art::UV,
    lettering::{Face, fitted},
};
use eframe::egui::*;
use std::sync::Arc;

struct Skin {
    cap: TextureHandle,
    close: [TextureHandle; 4],
}
fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let im = image::load_from_memory(bytes)
        .expect("embedded key art")
        .into_rgba8();
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im),
        TextureOptions::LINEAR,
    )
}
pub fn install(ctx: &Context) {
    let skin = Skin {
        cap: texture(
            ctx,
            "Blank switch",
            include_bytes!("../../assets/keys/switch.png"),
        ),
        close: [
            include_bytes!("../../assets/keys/close-56.png").as_slice(),
            include_bytes!("../../assets/keys/close-88.png").as_slice(),
            include_bytes!("../../assets/keys/close-176.png").as_slice(),
            include_bytes!("../../assets/keys/close-lit.png").as_slice(),
        ]
        .map(|bytes| texture(ctx, "Engraved Close", bytes)),
    };
    ctx.data_mut(|d| d.insert_temp(Id::new("command key art"), Arc::new(skin)));
}
fn skin(p: &Painter) -> Arc<Skin> {
    p.ctx().data(|d| {
        d.get_temp(Id::new("command key art"))
            .expect("command key art installed at startup")
    })
}
pub fn legend(p: &Painter, face: Rect, label: &str, height: f32, lit: bool, tint: Color32) {
    if !face.is_positive() {
        return;
    }
    let p = p.with_clip_rect(face.intersect(p.clip_rect()));
    if label.eq_ignore_ascii_case("close") {
        let w = (height * 4.05).min(face.width() * 0.84);
        let px = w * p.ctx().pixels_per_point();
        let i = if lit {
            3
        } else if px < 69. {
            0
        } else if px < 123. {
            1
        } else {
            2
        };
        p.image(
            skin(&p).close[i].id(),
            Rect::from_center_size(face.center(), vec2(w, w * 21. / 88.)),
            UV,
            tint,
        );
    } else {
        let line = fitted(
            &p,
            face,
            &label.to_uppercase(),
            Face::Engraved.font(height * 1.05),
            height * 0.035,
        );
        let at = face.center() - line.size() * 0.5;
        let lip = (height * 0.047).clamp(0.55, 1.8);
        p.galley_with_override_text_color(
            at + vec2(lip * 0.45, lip),
            line.clone(),
            Color32::from_rgb(178, 177, 181).gamma_multiply(tint.r() as f32 / 255.),
        );
        let ink = if lit {
            Color32::from_rgb(255, 207, 130)
        } else {
            Color32::from_rgb(9, 9, 14)
        };
        p.galley_with_override_text_color(at, line, ink.gamma_multiply(tint.r() as f32 / 255.));
    }
}
pub fn paint(p: &Painter, rect: Rect, caption: &str, phase: usize, enabled: bool) {
    if !rect.is_positive() {
        return;
    }
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_gray(142)
    };
    let side = (rect.height() * 9. / 41.).min(rect.width() * 0.22);
    let y = phase as f32 / 4.;
    let xs = [
        rect.left(),
        rect.left() + side,
        rect.right() - side,
        rect.right(),
    ];
    let us = [0., 9. / 78., 69. / 78., 1.];
    let cap = skin(p);
    for i in 0..3 {
        p.image(
            cap.cap.id(),
            Rect::from_x_y_ranges(xs[i]..=xs[i + 1], rect.y_range()),
            Rect::from_min_max(pos2(us[i], y), pos2(us[i + 1], y + 0.25)),
            tint,
        );
    }
    let face = rect.shrink2(vec2(side, 0.)).translate(vec2(
        0.,
        rect.height() * (phase as f32 / 3. * 0.065 - 0.035),
    ));
    legend(p, face, caption, rect.height() * 0.5, phase >= 2, tint);
}
pub fn response(p: &Painter, rect: Rect, hit: &Response, caption: &str, selected: bool) {
    let down = hit.is_pointer_button_down_on() && hit.contains_pointer();
    paint(
        p,
        rect,
        caption,
        if selected ^ down { 3 } else { 0 },
        hit.enabled(),
    );
    if hit.has_focus() {
        p.rect_stroke(
            rect,
            1.,
            Stroke::new(1_f32, crate::art::AMBER),
            StrokeKind::Inside,
        );
    }
}

/// The installed frame pairs establish hit geometry. Keep pictograms on scroll and
/// quantity controls, and give worded switches a live caption independent of their tooltip.
#[derive(Clone, Copy)]
enum Mark {
    Symbol,
    Caption(&'static str),
}
pub fn register_frames(ctx: &Context, a: &crate::art::Art) {
    ctx.data_mut(|data| {
        let mut mark = |frames: &[TextureHandle; 2], kind: Mark| {
            data.insert_temp(Id::new(("switch legend", frames[0].id())), kind);
        };
        for frames in [
            &a.design_keys[&1],
            &a.design_keys[&2],
            &a.design_keys[&13],
            &a.design_keys[&14],
            &a.fleet_keys[&58],
            &a.fleet_keys[&59],
            &a.info_keys[&14],
            &a.info_keys[&15],
            &a.research_keys[&11],
            &a.research_keys[&12],
            &a.research_keys[&25],
            &a.research_keys[&26],
            &a.report_keys[0],
            &a.report_keys[1],
            &a.planet_keys[10],
            &a.planet_keys[11],
            &a.refit_keys[0],
            &a.refit_keys[1],
            &a.freighter_keys[0],
            &a.freighter_keys[1],
        ]
        .into_iter()
        .chain(&a.officer_keys[2..6])
        .chain(&a.roster_keys[..4])
        {
            mark(frames, Mark::Symbol);
        }
        for (frames, caption) in a.battle_keys.iter().zip([
            "Weapons", "Specials", "Auto", "Scan", "Board", "Retreat", "Wait", "Done", "Options",
        ]) {
            mark(frames, Mark::Caption(caption));
        }
        for (index, caption) in [
            (61, "Attack Antares"),
            (62, "Colonize Planet"),
            (63, "Engage"),
            (64, "Unload Troops"),
            (65, "Build Outpost"),
            (66, "Close"),
            (67, "Attack Antares"),
            (68, "Engage"),
            (69, "Colonize Planet"),
            (70, "Unload Troops"),
            (71, "Build Outpost"),
            (72, "Close"),
        ] {
            mark(&a.fleet_keys[&index], Mark::Caption(caption));
        }
        for (frames, text) in [
            (&a.surface_keys[0], "Change"),
            (&a.surface_keys[1], "Buy"),
            (&a.occupation_keys[&60], "Halt"),
            (&a.occupation_keys[&55], "Bombard"),
            (&a.name_key, "Accept"),
            (&a.fleet_keys[&60], "All"),
            (&a.report_keys[2], "Close"),
            (&a.design_keys[&3], "Clear"),
            (&a.design_keys[&4], "Cancel"),
            (&a.design_keys[&5], "Build"),
            (&a.design_keys[&26], "Cancel"),
            (&a.design_keys[&27], "Accept"),
            (&a.design_keys[&71], "Cancel"),
            (&a.research_keys[&10], "Return"),
            (&a.research_keys[&24], "Return"),
            (&a.research_keys[&27], "Cancel"),
            (&a.info_keys[&2], "Return"),
            (&a.info_keys[&20], "More"),
            (&a.info_keys[&21], "Back"),
            (&a.session_keys[1], "Accept"),
            (&a.custom_keys[1], "Clear"),
            (&a.custom_keys[2], "Accept"),
            (&a.setup_keys[4], "Accept"),
        ] {
            mark(frames, Mark::Caption(text));
        }
    });
}
pub fn framed(
    p: &Painter,
    r: Rect,
    hit: &Response,
    frames: &[TextureHandle; 2],
    label: &str,
    selected: bool,
) {
    let kind = p
        .ctx()
        .data(|d| d.get_temp::<Mark>(Id::new(("switch legend", frames[0].id()))));
    match kind {
        Some(Mark::Symbol) => {
            let down = hit.is_pointer_button_down_on() && hit.contains_pointer();
            let tint = if hit.enabled() {
                Color32::WHITE
            } else {
                Color32::from_gray(115)
            };
            p.image(frames[usize::from(selected ^ down)].id(), r, UV, tint);
            if hit.has_focus() {
                p.rect_stroke(
                    r,
                    1.,
                    Stroke::new(1_f32, crate::art::AMBER),
                    StrokeKind::Inside,
                );
            }
        }
        Some(Mark::Caption(s)) => response(p, r, hit, s, selected),
        None => response(p, r, hit, label, selected),
    }
}
