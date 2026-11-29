//! Scalable lettering shared by the strategic, management and tactical interfaces.

use eframe::egui::*;

pub const BLUE: Color32 = Color32::from_rgb(137, 166, 205);
pub const READOUT: Color32 = Color32::from_rgb(184, 209, 226);
pub const EMPHASIS: Color32 = Color32::from_rgb(231, 235, 236);
const ENGRAVED: &str = "Antares Engraved";
const HEADER: &str = "Chakra Petch";
const SEMIBOLD: &str = "Barlow Semi Condensed Semibold";

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let paths = [
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "C:/Windows/Fonts/msyh.ttc",
    ];
    if let Some(data) = paths.iter().find_map(|path| std::fs::read(path).ok()) {
        fonts
            .font_data
            .insert("System CJK".into(), FontData::from_owned(data).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .push("System CJK".into());
    }
    for (name, data) in [
        (
            "Barlow Semi Condensed",
            include_bytes!("../assets/fonts/BarlowSemiCondensed-Medium.ttf").as_slice(),
        ),
        (
            SEMIBOLD,
            include_bytes!("../assets/fonts/BarlowSemiCondensed-SemiBold.ttf").as_slice(),
        ),
        (
            ENGRAVED,
            include_bytes!("../assets/fonts/AntaresEngraved.ttf").as_slice(),
        ),
        (
            HEADER,
            include_bytes!("../assets/fonts/ChakraPetch-Bold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
        let mut chain = fonts.families[&FontFamily::Proportional].clone();
        chain.insert(0, name.into());
        let family = if name == "Barlow Semi Condensed" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        if let Some(f) = s.text_styles.get_mut(&TextStyle::Heading) {
            f.family = FontFamily::Name(HEADER.into());
        }
        if let Some(f) = s.text_styles.get_mut(&TextStyle::Button) {
            f.family = FontFamily::Name(SEMIBOLD.into());
        }
    });
}

#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Emphasis,
    Display,
    Engraved,
}
impl Face {
    pub fn font(self, size: f32) -> FontId {
        match self {
            Self::Body => FontId::proportional(size),
            Self::Emphasis => FontId::new(size, FontFamily::Name(SEMIBOLD.into())),
            Self::Engraved => FontId::new(size, FontFamily::Name(ENGRAVED.into())),
            Self::Display => FontId::new(size, FontFamily::Name(HEADER.into())),
        }
    }
}

/// Painted and measured through the same font fallback chain, including names supplied by mods.
pub struct Lettering {
    face: Face,
    height: f32,
    ink: Color32,
}
impl Lettering {
    pub fn new(face: Face, height: f32) -> Self {
        Self {
            face,
            height,
            ink: Color32::WHITE,
        }
    }
    pub fn native_height(&self) -> f32 {
        self.height
    }
    pub fn width(&self, p: &Painter, s: &str, h: f32) -> f32 {
        p.layout_no_wrap(s.into(), self.face.font(h), Color32::WHITE)
            .size()
            .x
    }
    pub fn wrap(&self, p: &Painter, s: &str, h: f32, w: f32) -> Option<Vec<String>> {
        if w <= 0. {
            return None;
        }
        Some(self.lines(p, s, h, w))
    }
    pub fn lines(&self, p: &Painter, s: &str, h: f32, w: f32) -> Vec<String> {
        p.layout(s.into(), self.face.font(h), Color32::WHITE, w.max(1.))
            .rows
            .iter()
            .map(|row| row.text())
            .collect()
    }
    pub fn paint(&self, p: &Painter, r: Rect, s: &str, h: f32, color: Color32) {
        self.paint_aligned(p, r, s, h, color, Align::Center);
    }
    pub fn paint_aligned(
        &self,
        p: &Painter,
        r: Rect,
        s: &str,
        h: f32,
        color: Color32,
        align: Align,
    ) {
        self.line(p, r, s, h, (color, Some(Color32::BLACK)), align);
    }
    pub fn paint_plain(&self, p: &Painter, r: Rect, s: &str, h: f32, color: Color32, align: Align) {
        self.line(p, r, s, h, (color, None), align);
    }
    pub fn paint_ink(
        &self,
        p: &Painter,
        r: Rect,
        s: &str,
        h: f32,
        outline: Option<Color32>,
        align: Align,
    ) {
        self.line(p, r, s, h, (self.ink, outline), align);
    }
    fn line(
        &self,
        p: &Painter,
        r: Rect,
        s: &str,
        h: f32,
        (color, shadow): (Color32, Option<Color32>),
        align: Align,
    ) {
        if !r.is_positive() || s.is_empty() {
            return;
        }
        let p = p.with_clip_rect(r.intersect(p.clip_rect()));
        let g = fitted(&p, r, s, self.face.font(h), 0.);
        let pos = Align2([align, Align::Center])
            .align_size_within_rect(g.size(), r)
            .min;
        if let Some(shadow) = shadow {
            p.galley_with_override_text_color(
                pos + vec2(0., (h * 0.055).max(0.6)),
                g.clone(),
                shadow,
            );
        }
        p.galley_with_override_text_color(pos, g, color);
    }
}
pub fn fitted(
    p: &Painter,
    r: Rect,
    s: &str,
    font: FontId,
    tracking: f32,
) -> std::sync::Arc<Galley> {
    let layout = |scale: f32| {
        let mut j = text::LayoutJob::default();
        j.append(
            s,
            0.,
            TextFormat {
                font_id: FontId::new((font.size * scale).max(0.1), font.family.clone()),
                extra_letter_spacing: tracking * scale,
                color: Color32::WHITE,
                ..Default::default()
            },
        );
        p.fonts(|f| f.layout_job(j))
    };
    let mut size = 1.;
    let mut line = layout(size);
    // Hinting snaps individual advances to device pixels. Recheck the actual
    // rasterized width after shrinking, especially for densely packed key caps.
    for _ in 0..4 {
        let ratio = (r.size() / line.size().max(Vec2::splat(0.1))).min_elem();
        if ratio >= 1. {
            break;
        }
        size *= ratio * 0.98;
        line = layout(size);
    }
    line
}
pub fn header(p: &Painter, r: Rect, s: &str, h: f32) {
    if !r.is_positive() {
        return;
    }
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let g = fitted(
        &p,
        r.expand2(vec2(0., h * 0.15)),
        s,
        Face::Display.font(h),
        h * 0.020,
    );
    let pos = r.center() - g.size() * 0.5;
    let unit = g.size().y / 22.;
    p.galley_with_override_text_color(pos + vec2(0., unit), g.clone(), Color32::from_rgb(3, 8, 15));
    p.galley_with_override_text_color(pos, g.clone(), Color32::from_rgb(96, 132, 180));
    let clip = Rect::from_min_max(r.min, pos2(r.right(), r.center().y + unit));
    p.with_clip_rect(p.clip_rect().intersect(clip))
        .galley_with_override_text_color(pos, g, BLUE);
}

pub struct ResearchInk {
    pub body: Lettering,
    pub title: Lettering,
}
pub struct Typography {
    pub small: Lettering,
    pub body: Lettering,
    pub emphasis: Lettering,
    pub large: Lettering,

    pub research: [[ResearchInk; 3]; 2],
    pub news: Lettering,
}
impl Typography {
    pub fn new() -> Self {
        let text = |face: Face, height: f32, ink: Color32| Lettering { face, height, ink };
        Self {
            small: Lettering::new(Face::Body, 9.),
            body: Lettering::new(Face::Body, 12.),
            emphasis: Lettering::new(Face::Emphasis, 13.),
            large: Lettering::new(Face::Emphasis, 15.),
            research: [
                [READOUT, Color32::WHITE, Color32::from_rgb(164, 213, 242)],
                [
                    Color32::from_rgb(218, 189, 139),
                    Color32::WHITE,
                    Color32::from_rgb(255, 210, 122),
                ],
            ]
            .map(|states| {
                states.map(|ink| ResearchInk {
                    body: text(Face::Body, 13., ink),
                    title: text(Face::Display, 15., ink),
                })
            }),
            news: text(Face::Emphasis, 15., Color32::from_rgb(246, 230, 183)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_unicode_legends_fit_and_body_wraps_at_the_measured_width() {
        let ctx = Context::default();
        install(&ctx);
        let _ = ctx.run(RawInput::default(), |ctx| {
            let painter = ctx.debug_painter();
            let fonts = Typography::new();
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(64., 17.));
            for name in [
                "Mentar",
                "Colonía Ω–21",
                "An unusually long player-entered star name",
            ] {
                let g = fitted(&painter, bounds, name, Face::Display.font(22.), 0.4);
                assert!(
                    g.size().x <= bounds.width() + 1. && g.size().y <= bounds.height() + 1.,
                    "{name}: {:?}",
                    g.size()
                );
            }
            let width = fonts.body.width(&painter, "Mentar Prime", 16.) + 0.5;
            let rows = fonts
                .body
                .lines(&painter, "Mentar Prime Survey", 16., width);
            assert!(rows.len() > 1);
            assert_eq!(
                rows.iter().map(|s| s.trim()).collect::<Vec<_>>().join(" "),
                "Mentar Prime Survey"
            );
            assert!(
                rows.iter()
                    .all(|row| fonts.body.width(&painter, row.trim(), 16.) <= width)
            );
        });
    }
}
