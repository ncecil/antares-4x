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
    field: Option<TextureHandle>,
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
            planets: (0..30)
                .map(|i| upload(format!("planet {i}"), a.planet_thumb(i / 3, i % 3)))
                .collect(),
            ships: ShipIconKind::ALL
                .iter()
                .map(|&k| {
                    let sprite = a.ship_icon(k);
                    (upload(format!("{k:?}"), sprite), visible_uv(sprite))
                })
                .collect(),
            field: a.starfield_backdrop().map(|i| {
                ctx.load_texture(
                    "starfield",
                    buffer(i),
                    TextureOptions::LINEAR_MIRRORED_REPEAT,
                )
            }),
        }
    }
    pub fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0., Color32::from_rgb(6, 12, 23));
        if let Some(t) = &self.field {
            let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / (t.size_vec2() * 1.5));
            p.image(t.id(), rect, uv, Color32::from_gray(143));
        }
    }
    pub fn fleet_icon(&self, g: &GameState, c: &ContentRegistry, f: &Fleet) -> (TextureId, Rect) {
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
