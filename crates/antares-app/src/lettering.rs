use antares_assets::{AssetAtlas, BitmapFont, Palette};
use eframe::egui::*;

pub struct ResearchInk {
    pub body: Lettering,
    pub title: Lettering,
}

pub struct StockFonts {
    pub hud: Lettering,
    pub hud_warning: [Lettering; 5],
    pub hud_outline: Color32,
    pub warning_outline: Color32,
    pub research: [[ResearchInk; 3]; 2],
    pub news: Lettering,
}

impl StockFonts {
    pub fn new(ctx: &Context, assets: &AssetAtlas) -> Self {
        let palettes = &assets.lettering_palettes;
        let sheet = |style: usize, palette: &Palette, ramp: [u8; 8], name| {
            let font = &assets.fonts[style - 1];
            let image = font.colored_sheet(palette, ramp);
            Lettering::new(
                font,
                ctx.load_texture(
                    name,
                    ColorImage::from_rgba_unmultiplied(
                        [image.width as usize, image.height as usize],
                        &image.pixels,
                    ),
                    TextureOptions::NEAREST,
                ),
            )
        };
        let color = |index: usize| {
            let [r, g, b, _] = palettes.galaxy[index];
            Color32::from_rgb(r, g, b)
        };
        // The stock selectors assign separate normal, hovered and current-project banks.
        let manual = [
            [225, 228, 228, 228, 227, 227, 228, 229],
            [225, 231, 231, 231, 229, 230, 231, 232],
            [225, 232, 232, 232, 231, 232, 232, 232],
        ];
        let mandatory = [
            [241, 244, 244, 244, 243, 243, 244, 245],
            [241, 247, 247, 247, 245, 246, 247, 248],
            [241, 248, 248, 248, 247, 248, 248, 249],
        ];
        Self {
            hud: sheet(
                2,
                &palettes.galaxy,
                [14, 23, 15, 23, 23, 23, 23, 23],
                "Galaxy lettering",
            ),
            hud_warning: std::array::from_fn(|pulse| {
                let mut ramp = [75, 77, 76, 77, 77, 77, 77, 77];
                for value in &mut ramp[1..] {
                    *value += pulse as u8;
                }
                sheet(2, &palettes.galaxy, ramp, "Galaxy warning lettering")
            }),
            hud_outline: color(2),
            warning_outline: color(73),
            research: [
                (&palettes.research_manual, manual),
                (&palettes.research_mandatory, mandatory),
            ]
            .map(|(palette, ramps)| {
                ramps.map(|ramp| ResearchInk {
                    body: sheet(3, palette, ramp, "Research lettering"),
                    title: sheet(4, palette, ramp, "Research heading lettering"),
                })
            }),
            news: sheet(
                4,
                &palettes.news,
                [248, 254, 253, 251, 252, 253, 254, 255],
                "GNN lettering",
            ),
        }
    }
}

pub struct Lettering {
    sheet: TextureHandle,
    widths: [u8; 95],
    cell: f32,
    height: f32,
    spacing: f32,
}
impl Lettering {
    pub fn new(font: &BitmapFont, sheet: TextureHandle) -> Self {
        Self {
            sheet,
            widths: font.widths,
            cell: font.cell as f32,
            height: font.height as f32,
            spacing: font.spacing as f32,
        }
    }
    pub fn native_height(&self) -> f32 {
        self.height
    }
    fn glyph(&self, ch: char) -> Option<usize> {
        let ch = match ch {
            '·' => '.',
            '–' | '—' | '−' => '-',
            '×' => 'x',
            '›' => '>',
            '‹' => '<',
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            ch => ch,
        };
        let index = (ch as usize).checked_sub(32)?;
        self.widths.get(index).filter(|&&width| width > 0)?;
        Some(index)
    }
    pub fn width(&self, text: &str, height: f32) -> Option<f32> {
        let mut units = 0.;
        for ch in text.chars() {
            units += f32::from(self.widths[self.glyph(ch)?]) + self.spacing;
        }
        Some((units - self.spacing).max(0.) * height / self.height)
    }
    /// Wrap installed glyphs at their painted width; let the client lay out Unicode with its fallback face.
    pub fn wrap(&self, text: &str, height: f32, width: f32) -> Option<Vec<String>> {
        let gap = (f32::from(self.widths[0]) + 2. * self.spacing) * height / self.height;
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            let mut used = 0.;
            for word in paragraph.split_whitespace() {
                let size = self.width(word, height)?;
                if size > width {
                    return None;
                }
                if !line.is_empty() {
                    if used + gap + size > width {
                        lines.push(std::mem::take(&mut line));
                        used = 0.;
                    } else {
                        line.push(' ');
                        used += gap;
                    }
                }
                line.push_str(word);
                used += size;
            }
            lines.push(line);
        }
        Some(lines)
    }
    pub fn lines(&self, painter: &Painter, text: &str, height: f32, width: f32) -> Vec<String> {
        self.wrap(text, height, width).unwrap_or_else(|| {
            painter
                .layout(
                    text.to_owned(),
                    FontId::proportional(height),
                    Color32::WHITE,
                    width,
                )
                .rows
                .iter()
                .map(|row| row.text())
                .collect()
        })
    }
    /// Fit a centered single line. Switch the entire line to native type for Unicode.
    pub fn paint(&self, p: &Painter, rect: Rect, text: &str, height: f32, color: Color32) {
        self.paint_aligned(p, rect, text, height, color, Align::Center);
    }
    pub fn paint_aligned(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        height: f32,
        color: Color32,
        horizontal: Align,
    ) {
        self.line(
            p,
            rect,
            text,
            height,
            (color, Some(Color32::BLACK)),
            horizontal,
        );
    }
    pub fn paint_plain(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        height: f32,
        color: Color32,
        horizontal: Align,
    ) {
        self.line(p, rect, text, height, (color, None), horizontal);
    }
    pub fn paint_stock(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        height: f32,
        outline: Option<Color32>,
        horizontal: Align,
    ) {
        self.line(p, rect, text, height, (Color32::WHITE, outline), horizontal);
    }
    /// Dark ink on a light, metal key does not need an exterior black outline.
    pub fn key_caption(&self, p: &Painter, rect: Rect, text: &str, height: f32, color: Color32) {
        self.line(p, rect, text, height, (color, None), Align::Center);
    }
    fn line(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        height: f32,
        (color, outline): (Color32, Option<Color32>),
        horizontal: Align,
    ) {
        if text.is_empty() {
            return;
        }
        let p = p.with_clip_rect(p.clip_rect().intersect(rect));
        let Some(width) = self.width(text, self.height) else {
            let font = FontId::proportional(height);
            let galley = p.layout_no_wrap(text.to_owned(), font, color);
            let scale = (rect.size() / galley.size()).min_elem().min(1.);
            let bounds = Align2([horizontal, Align::Center])
                .align_size_within_rect(galley.size() * scale, rect);
            let mut line = Shape::galley(Pos2::ZERO, galley, color);
            line.transform(emath::TSTransform::new(bounds.min.to_vec2(), scale));
            p.add(line);
            return;
        };
        let scale = (height.min(rect.height()) / self.height).min(rect.width() / width.max(1.));
        let dst = Align2([horizontal, Align::Center])
            .align_size_within_rect(vec2(width, self.height) * scale, rect);
        let mut at = dst.min;
        for ch in text.chars() {
            let n = self.glyph(ch).expect("glyph measured above");
            let origin = vec2((n % 16) as f32 * self.cell, (n / 16) as f32 * self.height);
            let size = vec2(f32::from(self.widths[n]) + 8., self.height);
            let uv = Rect::from_min_max(
                (origin / self.sheet.size_vec2()).to_pos2(),
                ((origin + size) / self.sheet.size_vec2()).to_pos2(),
            );
            let lift = if ch == '·' {
                self.height * scale * 0.27
            } else {
                0.
            };
            let dst = Rect::from_min_size(at - vec2(0., lift), size * scale);
            if let Some(ink) = outline {
                for offset in [vec2(1., 0.), vec2(-1., 0.), vec2(0., 1.), vec2(0., -1.)] {
                    p.image(self.sheet.id(), dst.translate(offset), uv, ink);
                }
            }
            p.image(self.sheet.id(), dst, uv, color);
            at.x += (f32::from(self.widths[n]) + self.spacing) * scale;
        }
    }
}

/// Egui supplies Latin, Greek and Cyrillic. Add the platform's CJK face when installed.
pub fn install_fallback(ctx: &Context) {
    let paths = [
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "C:/Windows/Fonts/msyh.ttc",
    ];
    if let Some(data) = paths.iter().find_map(|path| std::fs::read(path).ok()) {
        let mut fonts = FontDefinitions::default();
        let name = "System CJK".to_owned();
        fonts
            .font_data
            .insert(name.clone(), FontData::from_owned(data).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .push(name);
        ctx.set_fonts(fonts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_punctuation_and_wrapping_use_the_painted_metrics() {
        let ctx = Context::default();
        let letters = Lettering {
            sheet: ctx.load_texture(
                "test lettering",
                ColorImage::new([1, 1], Color32::WHITE),
                TextureOptions::NEAREST,
            ),
            widths: [4; 95],
            cell: 12.,
            height: 10.,
            spacing: 1.,
        };
        assert_eq!(
            letters.width("Human · 3504.0", 10.),
            letters.width("Human . 3504.0", 10.)
        );
        assert_eq!(
            letters.width("Turn 2 — 4×", 10.),
            letters.width("Turn 2 - 4x", 10.)
        );
        assert!(letters.width("星", 10.).is_none());
        assert_eq!(letters.wrap("A B", 10., 14.).unwrap(), ["A B"]);
        assert_eq!(letters.wrap("A B", 10., 13.).unwrap(), ["A", "B"]);
    }
}
