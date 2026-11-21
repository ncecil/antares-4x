use antares_assets::{AssetAtlas, RgbaImage};
use eframe::egui::*;

pub const ACCENT: Color32 = Color32::from_rgb(112, 215, 202);
pub const AMBER: Color32 = Color32::from_rgb(244, 191, 112);
pub const MUTED: Color32 = Color32::from_rgb(150, 170, 193);
pub const UV: Rect = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));

pub struct Art {
    pub stars: Vec<TextureHandle>,
    pub suns: Vec<TextureHandle>,
    pub planets: Vec<TextureHandle>,
    fields: Vec<TextureHandle>,
    markers: Vec<TextureHandle>,
    console: TextureHandle,
}
impl Art {
    pub fn new(ctx: &Context, a: &AssetAtlas) -> Self {
        let buffer = |i: &RgbaImage| {
            ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.pixels)
        };
        let upload =
            |name: String, i: &RgbaImage| ctx.load_texture(name, buffer(i), TextureOptions::LINEAR);
        Self {
            stars: (0..6)
                .map(|i| upload(format!("star {i}"), a.galaxy_star(i)))
                .collect(),
            suns: (0..6)
                .map(|i| upload(format!("sun {i}"), a.system_sun(i)))
                .collect(),
            planets: (0..50)
                .map(|i| upload(format!("planet {i}"), a.orbital_planet(i / 5, i % 5)))
                .collect(),
            markers: a
                .fleet_markers()
                .iter()
                .enumerate()
                .map(|(i, s)| upload(format!("fleet color {i}"), s))
                .collect(),
            console: upload("galaxy console".into(), a.galaxy_console()),
            fields: a
                .starfield_layers()
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    ctx.load_texture(
                        format!("starfield {n}"),
                        buffer(i),
                        TextureOptions::LINEAR_REPEAT,
                    )
                })
                .collect(),
        }
    }
    pub fn backdrop(&self, p: &Painter, rect: Rect, scroll: Vec2) {
        p.rect_filled(rect, 0., Color32::from_rgb(5, 9, 18));
        for (depth, t) in self.fields.iter().enumerate() {
            let size = t.size_vec2() * 1.5;
            let offset = scroll * (0.05 + 0.09 * depth as f32) / size;
            let uv = Rect::from_min_size(offset.to_pos2(), rect.size() / size);
            p.image(t.id(), rect, uv, Color32::from_gray(195));
        }
    }
    pub fn console_picture(&self, source: [f32; 4], size: Vec2) -> Image<'static> {
        Image::new((self.console.id(), size)).uv(console_uv(source))
    }
    pub fn hud_picture(&self, ui: &mut Ui, source: [f32; 4]) {
        ui.add(self.console_picture(source, vec2(38., 36.)));
    }
    // Keep the riveted corners and stretch the undecorated rails. All four
    // sides use the original bezel without painting any inactive DOS buttons.
    pub fn bezel(&self, p: &Painter, rect: Rect) {
        let t = &self.console;
        let edge = 14.;
        let corner = 22.;
        let src_corner = console_uv([0., 0., 26., 26.]);
        let src_rail = console_uv([72., 0., 170., 19.]);
        let src_side = console_uv([0., 140., 18., 245.]);
        for right in [false, true] {
            for bottom in [false, true] {
                let origin = pos2(
                    if right {
                        rect.right() - corner
                    } else {
                        rect.left()
                    },
                    if bottom {
                        rect.bottom() - corner
                    } else {
                        rect.top()
                    },
                );
                let mut uv = src_corner;
                if right {
                    std::mem::swap(&mut uv.min.x, &mut uv.max.x);
                }
                if bottom {
                    std::mem::swap(&mut uv.min.y, &mut uv.max.y);
                }
                p.image(
                    t.id(),
                    Rect::from_min_size(origin, Vec2::splat(corner)),
                    uv,
                    Color32::WHITE,
                );
            }
        }
        for far in [false, true] {
            let mut h = src_rail;
            let mut v = src_side;
            if far {
                std::mem::swap(&mut h.min.y, &mut h.max.y);
                std::mem::swap(&mut v.min.x, &mut v.max.x);
            }
            let x = if far {
                rect.right() - edge
            } else {
                rect.left()
            };
            let y = if far {
                rect.bottom() - edge
            } else {
                rect.top()
            };
            p.image(
                t.id(),
                Rect::from_min_size(
                    pos2(rect.left() + corner, y),
                    vec2(rect.width() - 2. * corner, edge),
                ),
                h,
                Color32::WHITE,
            );
            p.image(
                t.id(),
                Rect::from_min_size(
                    pos2(x, rect.top() + corner),
                    vec2(edge, rect.height() - 2. * corner),
                ),
                v,
                Color32::WHITE,
            );
        }
    }
    pub fn fleet_icon(&self, rgb: [u8; 3]) -> TextureId {
        // Pick the closest installed livery to the campaign RGB, including modded colors.
        let liveries = [
            [210, 45, 40],
            [225, 200, 50],
            [48, 179, 73],
            [215, 215, 214],
            [65, 137, 211],
            [215, 133, 72],
            [141, 81, 178],
            [114, 79, 53],
        ];
        let (index, _) = liveries
            .iter()
            .enumerate()
            .min_by_key(|(_, color)| {
                rgb.iter()
                    .zip(color.iter())
                    .map(|(&a, &b)| (i32::from(a) - b).pow(2))
                    .sum::<i32>()
            })
            .expect("eight fleet liveries");
        self.markers[index].id()
    }
}

fn console_uv([x, y, right, bottom]: [f32; 4]) -> Rect {
    Rect::from_min_max(pos2(x / 640., y / 480.), pos2(right / 640., bottom / 480.))
}
