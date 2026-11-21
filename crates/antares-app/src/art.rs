use antares_assets::{AssetAtlas, AssetSource, RgbaImage, ShipIconKind};
use antares_sim::{ContentRegistry, Fleet, GameState};
use eframe::egui::*;

pub const ACCENT: Color32 = Color32::from_rgb(112, 215, 202);
pub const AMBER: Color32 = Color32::from_rgb(244, 191, 112);
pub const MUTED: Color32 = Color32::from_rgb(150, 170, 193);
pub const UV: Rect = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));

pub struct Art {
    pub source_label: &'static str,
    pub stars: Vec<TextureHandle>,
    pub suns: Vec<TextureHandle>,
    pub planets: Vec<TextureHandle>,
    ships: Vec<(TextureHandle, Rect)>,
    fields: Vec<TextureHandle>,
    markers: Vec<Option<TextureHandle>>,
    console: Option<TextureHandle>,
}
impl Art {
    pub fn new(ctx: &Context, a: &AssetAtlas) -> Self {
        let buffer = |i: &RgbaImage| {
            ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.pixels)
        };
        let upload =
            |name: String, i: &RgbaImage| ctx.load_texture(name, buffer(i), TextureOptions::LINEAR);
        Self {
            source_label: match a.source() {
                AssetSource::Lbx(_) => "LBX",
                AssetSource::ProceduralFallback => "Procedural",
            },
            stars: (0..6)
                .map(|i| upload(format!("star {i}"), a.galaxy_star(i)))
                .collect(),
            suns: (0..6)
                .map(|i| upload(format!("sun {i}"), a.system_sun(i)))
                .collect(),
            planets: (0..50)
                .map(|i| upload(format!("planet {i}"), a.orbital_planet(i / 5, i % 5)))
                .collect(),
            ships: ShipIconKind::ALL
                .iter()
                .map(|&k| {
                    let sprite = a.ship_icon(k);
                    (upload(format!("{k:?}"), sprite), visible_uv(sprite))
                })
                .collect(),
            markers: (0..8)
                .map(|i| {
                    a.fleet_marker(i)
                        .map(|s| upload(format!("fleet color {i}"), s))
                })
                .collect(),
            console: a
                .galaxy_console()
                .map(|i| upload("galaxy console".into(), i)),
            fields: (0..3)
                .filter_map(|n| {
                    let i = a.starfield_layer(n)?;
                    // Extra installed star layers contain sparse, transparent pixels.
                    // A generated, opaque fallback belongs only in the base layer.
                    if n > 0 && !i.pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0) {
                        return None;
                    }
                    Some(ctx.load_texture(
                        format!("starfield {n}"),
                        buffer(i),
                        TextureOptions::LINEAR_REPEAT,
                    ))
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
    pub fn console_picture(&self, source: [f32; 4], size: Vec2) -> Option<Image<'static>> {
        let t = self.console.as_ref()?;
        Some(Image::new((t.id(), size)).uv(console_uv(source)))
    }
    pub fn hud_picture(&self, ui: &mut Ui, source: [f32; 4]) {
        if let Some(img) = self.console_picture(source, vec2(38., 36.)) {
            ui.add(img);
        }
    }
    // Keep the riveted corners and stretch the undecorated rails. All four
    // sides use the original bezel without painting any inactive DOS buttons.
    pub fn bezel(&self, p: &Painter, rect: Rect) {
        let Some(t) = &self.console else {
            return;
        };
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
    pub fn fleet_icon(&self, g: &GameState, c: &ContentRegistry, f: &Fleet) -> (TextureId, Rect) {
        // Pick the closest installed livery to the campaign RGB, including modded colors.
        let rgb = g.empires()[&f.owner].color_rgb;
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
        if let Some((index, _)) = liveries.iter().enumerate().min_by_key(|(_, color)| {
            rgb.iter()
                .zip(color.iter())
                .map(|(&a, &b)| (i32::from(a) - b).pow(2))
                .sum::<i32>()
        }) && let Some(t) = &self.markers[index]
        {
            return (t.id(), UV);
        }
        let kind = f
            .ships
            .first()
            .and_then(|s| c.hulls().get(&g.ships()[s].hull_id))
            .map(|h| {
                if h.can_colonize {
                    ShipIconKind::Colony
                } else if h.hull_class == "Destroyer" {
                    ShipIconKind::Destroyer
                } else if h.id == "scout" {
                    ShipIconKind::Scout
                } else {
                    ShipIconKind::Frigate
                }
            })
            .unwrap_or(ShipIconKind::Frigate);
        let (texture, uv) = &self.ships[kind as usize];
        (texture.id(), *uv)
    }
}

// LBX ships sit in padded animation cells. Frame the hull itself in small map markers.
fn visible_uv(image: &RgbaImage) -> Rect {
    let width = image.width as usize;
    let mut bounds = Rect::NOTHING;
    for (i, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] != 0 {
            let corner = pos2((i % width) as f32, (i / width) as f32);
            bounds.extend_with(corner);
            bounds.extend_with(corner + Vec2::splat(1.));
        }
    }
    if !bounds.is_positive() {
        return UV;
    }
    let size = vec2(image.width as f32, image.height as f32);
    Rect::from_min_max(
        (bounds.min.to_vec2() / size).to_pos2(),
        (bounds.max.to_vec2() / size).to_pos2(),
    )
}

fn console_uv([x, y, right, bottom]: [f32; 4]) -> Rect {
    Rect::from_min_max(pos2(x / 640., y / 480.), pos2(right / 640., bottom / 480.))
}
