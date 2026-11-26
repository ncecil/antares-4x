use antares_assets::BitmapFont;
use eframe::egui::*;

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
    pub fn width(&self, text: &str, height: f32) -> Option<f32> {
        let mut units = 0.;
        for ch in text.bytes() {
            let glyph = *self.widths.get(usize::from(ch.checked_sub(32)?))?;
            if glyph == 0 {
                return None;
            }
            units += f32::from(glyph) + self.spacing;
        }
        Some((units - self.spacing).max(0.) * height / self.height)
    }
    /// Wrap installed glyphs at their painted width; let the client lay out Unicode with its fallback face.
    pub fn wrap(&self, text: &str, height: f32, width: f32) -> Option<Vec<String>> {
        let limit = width * self.height / height;
        let gap = f32::from(self.widths[0]) + self.spacing;
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            let mut used = 0.;
            for word in paragraph.split_whitespace() {
                let mut size = 0.;
                for ch in word.bytes() {
                    let glyph = *self.widths.get(usize::from(ch.checked_sub(32)?))?;
                    if glyph == 0 {
                        return None;
                    }
                    size += f32::from(glyph) + self.spacing;
                }
                if size > limit {
                    return None;
                }
                if !line.is_empty() {
                    if used + gap + size > limit {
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
        self.line(p, rect, text, height, (color, true), horizontal);
    }
    /// Dark ink on a light, metal key does not need an exterior black outline.
    pub fn key_caption(&self, p: &Painter, rect: Rect, text: &str, height: f32, color: Color32) {
        self.line(p, rect, text, height, (color, false), Align::Center);
    }
    fn line(
        &self,
        p: &Painter,
        rect: Rect,
        text: &str,
        height: f32,
        (color, outline): (Color32, bool),
        horizontal: Align,
    ) {
        if text.is_empty() {
            return;
        }
        let p = p.with_clip_rect(p.clip_rect().intersect(rect));
        let index = |ch: u8| usize::from(ch - 32);
        if !text
            .bytes()
            .all(|ch| (32..127).contains(&ch) && self.widths[index(ch)] > 0)
        {
            let font = FontId::proportional(height);
            let galley = p.layout_no_wrap(text.to_owned(), font, color);
            let scale = (rect.size() / galley.size()).min_elem().min(1.);
            let bounds = Align2([horizontal, Align::Center])
                .align_size_within_rect(galley.size() * scale, rect);
            let mut line = Shape::galley(Pos2::ZERO, galley, color);
            line.transform(emath::TSTransform::new(bounds.min.to_vec2(), scale));
            p.add(line);
            return;
        }
        let width = text
            .bytes()
            .map(|ch| f32::from(self.widths[index(ch)]) + self.spacing)
            .sum::<f32>()
            - self.spacing;
        let scale = (height.min(rect.height()) / self.height).min(rect.width() / width.max(1.));
        let dst = Align2([horizontal, Align::Center])
            .align_size_within_rect(vec2(width, self.height) * scale, rect);
        let mut at = dst.min;
        for ch in text.bytes() {
            let n = index(ch);
            let origin = vec2((n % 16) as f32 * self.cell, (n / 16) as f32 * self.height);
            let size = vec2(f32::from(self.widths[n]) + 8., self.height);
            let uv = Rect::from_min_max(
                (origin / self.sheet.size_vec2()).to_pos2(),
                ((origin + size) / self.sheet.size_vec2()).to_pos2(),
            );
            let dst = Rect::from_min_size(at, size * scale);
            if outline {
                for offset in [vec2(1., 0.), vec2(-1., 0.), vec2(0., 1.), vec2(0., -1.)] {
                    p.image(self.sheet.id(), dst.translate(offset), uv, Color32::BLACK);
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
