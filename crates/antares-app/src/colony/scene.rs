//! The installed art defines 36 projected positions. Extra mod installations get another page.
use super::*;
use antares_assets::{AssetError, RgbaImage, SurfaceSprite};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Surface {
    pub residents: Vec<ResidentId>,
    scene: Option<Scene>,
    page: usize,
}
struct Scene {
    colony: ColonyId,
    terrain: usize,
    homes: usize,
    buildings: BTreeSet<String>,
    page: usize,
    pages: usize,
    layers: Vec<Layer>,
}
struct Layer {
    tex: TextureHandle,
    rect: Rect,
    coverage: Vec<u8>,
    slot: Option<usize>,
    building: Option<String>,
}

fn satellite(product: Option<usize>) -> Option<usize> {
    match product? {
        3 => Some(16),
        8 => Some(10),
        14 => Some(12),
        40 => Some(11),
        41 => Some(9),
        _ => None,
    }
}
fn project(p: Panel, rect: Rect) -> Rect {
    p.area(rect.left(), rect.top(), rect.width(), rect.height())
}

impl Layer {
    fn new(
        ctx: &Context,
        image: RgbaImage,
        pos: Pos2,
        id: Option<&str>,
        slot: Option<usize>,
    ) -> Self {
        let size = [image.width as usize, image.height as usize];
        let tex = ctx.load_texture(
            "Colony scenery",
            ColorImage::from_rgba_unmultiplied(size, &image.pixels),
            TextureOptions::NEAREST,
        );
        let coverage = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect();
        Self {
            rect: Rect::from_min_size(pos, tex.size_vec2()),
            tex,
            coverage,
            building: id.map(str::to_owned),
            slot,
        }
    }
    fn positioned(ctx: &Context, s: SurfaceSprite, id: Option<&str>, slot: Option<usize>) -> Self {
        Self::new(ctx, s.image, pos2(s.x as f32, s.y as f32), id, slot)
    }
    fn painted(&self, pos: Pos2) -> bool {
        let local = (pos - self.rect.min).floor();
        local.x >= 0.
            && local.y >= 0.
            && local.x < self.rect.width()
            && local.y < self.rect.height()
            && self.coverage[local.y as usize * self.tex.size()[0] + local.x as usize] >= 180
    }
}
fn center(corners: &[[f32; 2]; 4]) -> Pos2 {
    (corners.iter().fold(Vec2::ZERO, |s, p| s + vec2(p[0], p[1])) * 0.25).to_pos2()
}
fn inside(corners: &[[f32; 2]; 4], pos: Pos2) -> bool {
    let cross = |i: usize| {
        let a = Pos2::from(corners[i]);
        let d = Pos2::from(corners[(i + 1) % 4]) - a;
        d.x * (pos.y - a.y) - d.y * (pos.x - a.x)
    };
    (0..4).all(|i| cross(i) > 0.) || (0..4).all(|i| cross(i) < 0.)
}

impl Scene {
    fn compose(
        ctx: &Context,
        a: &Art,
        c: &ContentRegistry,
        col: &Colony,
        terrain: usize,
        page: usize,
    ) -> Result<Self, AssetError> {
        let library = &a.surface;
        let mut catalog: Vec<_> = c
            .buildings()
            .values()
            .filter(|b| {
                b.kind == BuildingKind::Installation && satellite(b.original_product).is_none()
            })
            .collect();
        catalog.sort_by_key(|b| (b.original_product.unwrap_or(usize::MAX), &b.id));
        let ranks: BTreeMap<_, _> = catalog
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let (orbit, mut ground): (Vec<_>, Vec<_>) = col
            .buildings
            .iter()
            .filter_map(|id| c.buildings().get(id))
            .partition(|b| satellite(b.original_product).is_some());
        ground.sort_by_key(|b| {
            (
                ranks.get(b.id.as_str()).copied().unwrap_or(usize::MAX),
                &b.id,
            )
        });
        // Keep orbital controls clear of the corners even for packs with many orbital installations.
        let pages = ground
            .len()
            .div_ceil(36)
            .max(orbit.len().div_ceil(10))
            .max(1);
        let page = page.min(pages - 1);
        let mut layers = Vec::new();
        let homes = (col.population() as usize / 3 + 1).min(36);
        let mut rng = SimRng::new(u64::from(col.planet_id.0));
        let mut order: Vec<_> = (0..36).collect();
        for i in (1..order.len()).rev() {
            let pick = (rng.next_u64() % (i as u64 + 1)) as usize;
            order.swap(i, pick);
        }
        let mut plots = [None; 36];
        for b in ground.into_iter().skip(page * 36).take(36) {
            let rank = ranks.get(b.id.as_str()).copied().unwrap_or(0);
            if let Some(slot) = (0..36)
                .map(|i| order[(rank + i) % 36])
                .find(|s| plots[*s].is_none())
            {
                plots[slot] = Some(b);
            }
        }
        let mut houses = [false; 36];
        if page == 0 {
            for slot in order
                .iter()
                .rev()
                .filter(|i| plots[**i].is_none())
                .take(homes)
            {
                houses[*slot] = true;
            }
        }
        let mut roads = BTreeSet::new();
        for slot in 0..36 {
            if plots[slot].is_none() && !houses[slot] {
                continue;
            }
            let (c, r) = (slot % 6, slot / 6);
            let bits = rng.next_u64();
            roads.insert(if bits & 1 == 0 {
                c * 6 + r
            } else {
                42 + c * 7 + r
            });
            if bits & 2 != 0 {
                roads.insert((c + 1) * 6 + r);
            }
            if bits & 4 != 0 {
                roads.insert(42 + c * 7 + r + 1);
            }
        }
        for entry in roads.iter() {
            layers.push(Layer::positioned(
                ctx,
                library.road(*entry, terrain)?,
                None,
                None,
            ));
        }
        let climate = terrain / 3;
        let flora: &[usize] = match climate {
            0 => &[5, 9],
            1 | 2 => &[6, 4],
            3 => &[8],
            5 => &[7, 9, 11, 4],
            6 => &[10],
            7 => &[1],
            8 | 9 => &[12, 3, 0, 2],
            _ => &[4],
        };
        let mut depth: Vec<_> = (0..36).collect();
        depth.sort_by(|i, j| {
            center(&library.plots[*i])
                .y
                .total_cmp(&center(&library.plots[*j]).y)
        });
        for slot in depth {
            let (c, r) = (slot % 6, slot / 6);
            if plots[slot].is_some() || houses[slot] {
                let b = plots[slot];
                let product = b.map_or_else(
                    || [3, 14, 40, 41][slot % 4],
                    |b| {
                        b.original_product
                            .filter(|i| (1..=48).contains(i))
                            .unwrap_or(1)
                    },
                );
                layers.push(Layer::positioned(
                    ctx,
                    library.building(product, slot, terrain)?,
                    b.map(|b| b.id.as_str()),
                    Some(slot),
                ));
            } else {
                let bounds = &library.plots[slot];
                let at = center(bounds);
                let nearby = [
                    c * 6 + r,
                    (c + 1) * 6 + r,
                    42 + c * 7 + r,
                    42 + c * 7 + r + 1,
                ]
                .iter()
                .filter(|e| roads.contains(e))
                .count();
                for _ in 0..2 {
                    let bits = rng.next_u64();
                    if !bits.is_multiple_of(3 + nearby as u64) {
                        continue;
                    }
                    let ty = flora[(bits >> 8) as usize % flora.len()];
                    let variant = ((bits >> 16) as usize % 8).saturating_sub((c + r) / 2);
                    let img = library.plant(ty * 8 + variant, terrain)?;
                    let offset = |v: u8| f32::from(v) / 255. - 0.5;
                    let pos = at
                        + vec2(
                            img.width as f32 * (offset((bits >> 24) as u8) - 0.5),
                            img.height as f32 * (offset((bits >> 32) as u8) - 1.),
                        );
                    layers.push(Layer::new(ctx, img, pos, None, None));
                }
            }
        }
        for (i, b) in orbit.iter().skip(page * 10).take(10).enumerate() {
            let s = library.satellite(satellite(b.original_product).unwrap(), terrain)?;
            let x = if i % 2 == 0 { 1. } else { -1. } * i as f32 * 50.;
            // Wrap long modded orbital rows back onto the visible sky.
            let pos = pos2(
                295. + if i < 6 {
                    x
                } else {
                    (i - 6) as f32 * 80. - 240.
                } + s.x as f32,
                if i < 6 { 162. } else { 202. } + s.y as f32,
            );
            layers.push(Layer::new(ctx, s.image, pos, Some(&b.id), None));
        }
        Ok(Self {
            colony: col.id,
            terrain,
            homes,
            buildings: col.buildings.clone(),
            page,
            pages,
            layers,
        })
    }

    fn removed(&mut self, ctx: &Context, a: &Art, col: &Colony) -> Result<bool, AssetError> {
        if self.buildings.len() != col.buildings.len() + 1
            || !col.buildings.is_subset(&self.buildings)
        {
            return Ok(false);
        }
        let sold = self.buildings.difference(&col.buildings).next().unwrap();
        let Some(i) = self
            .layers
            .iter()
            .position(|l| l.building.as_ref() == Some(sold))
        else {
            return Ok(false);
        };
        if let Some(slot) = self.layers[i].slot {
            self.layers[i] = Layer::positioned(
                ctx,
                a.surface.building(8, slot, self.terrain)?,
                None,
                Some(slot),
            );
        } else {
            self.layers.remove(i);
        }
        self.buildings.clone_from(&col.buildings);
        Ok(true)
    }

    fn target(&self, a: &Art, pos: Pos2) -> Option<&Layer> {
        for layer in self.layers.iter().rev() {
            if layer.painted(pos) {
                return layer.building.as_ref().map(|_| layer);
            }
        }
        self.layers.iter().rev().find(|l| {
            l.building.is_some() && l.slot.is_some_and(|s| inside(&a.surface.plots[s], pos))
        })
    }
}
impl Surface {
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        a: &Art,
        c: &ContentRegistry,
        col: &Colony,
        terrain: usize,
    ) -> Result<Option<ColonyAction>, AssetError> {
        let p = Panel::scene(ui);
        let homes = (col.population() as usize / 3 + 1).min(36);
        if self.scene.as_ref().is_none_or(|s| s.colony != col.id) {
            self.page = 0;
        }
        let reuse = if let Some(s) = &mut self.scene
            && s.colony == col.id
            && s.terrain == terrain
            && s.homes == homes
            && s.page == self.page
        {
            s.buildings == col.buildings || s.removed(ui.ctx(), a, col)?
        } else {
            false
        };
        if !reuse {
            self.scene = Some(Scene::compose(ui.ctx(), a, c, col, terrain, self.page)?);
        }
        let scene = self.scene.as_ref().unwrap();
        self.page = scene.page;
        for l in &scene.layers {
            picture(ui, &l.tex, project(p, l.rect));
        }
        if scene.pages > 1 {
            let area = p.area(8., 164., 170., 35.);
            let mut child = ui.new_child(UiBuilder::new().max_rect(area));
            child.horizontal(|ui| {
                if crate::management::action_key(ui, a, "‹", self.page > 0).clicked() {
                    self.page -= 1;
                }
                ui.label(
                    RichText::new(format!("Surface {} / {}", scene.page + 1, scene.pages))
                        .color(Color32::WHITE)
                        .background_color(Color32::from_black_alpha(225)),
                );
                if crate::management::action_key(ui, a, "›", self.page + 1 < scene.pages).clicked()
                {
                    self.page += 1;
                }
            });
        }
        if col.occupation.vacant || !self.residents.is_empty() {
            return Ok(None);
        }
        let Some(at) = ui.input(|i| i.pointer.hover_pos()) else {
            return Ok(None);
        };
        let pos = ((at - p.rect.min) / p.rect.size() * vec2(640., 480.)).to_pos2();
        if pos.y < 151. || pos.x >= 548. && pos.y >= 427. {
            return Ok(None);
        }
        let Some(l) = scene.target(a, pos) else {
            return Ok(None);
        };
        let b = &c.buildings()[l.building.as_ref().unwrap()];
        let rect = project(p, l.rect);
        let field = ui
            .interact(
                rect.union(Rect::from_center_size(at, Vec2::splat(3.))),
                ui.id().with(("installation", &b.id)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if field.hovered() {
            if let Some(slot) = l.slot {
                let points = a.surface.plots[slot].map(|v| p.area(v[0], v[1], 0., 0.).min);
                ui.painter().add(Shape::closed_line(
                    points.to_vec(),
                    Stroke::new(1.3_f32, AMBER),
                ));
            } else {
                ui.painter().rect_stroke(
                    rect.expand(1.),
                    1.,
                    Stroke::new(1_f32, AMBER),
                    StrokeKind::Outside,
                );
            }
            let w = (b.name.chars().count() as f32 * 9. + 16.).clamp(100., p.rect.width());
            // The game cursor is painted below its hotspot, in front of the label.
            let origin = (at + vec2(10., -28.)).clamp(p.rect.min, p.rect.max - vec2(w, 24.));
            let label = Rect::from_min_size(origin, vec2(w, 24.));
            ui.painter()
                .rect_filled(label, 2., Color32::from_black_alpha(225));
            crate::management::label(ui, a, label, &b.name, 16., AMBER);
        }
        if field.secondary_clicked() {
            let help = b.original_product
                .and(b.requires_tech.as_ref())
                .and_then(|id| c.techs().get(id))
                .and_then(|t| t.application)
                .and_then(|n| a.help_topics.get(n as usize))
                .filter(|s| !s.is_empty()).cloned()
                .unwrap_or_else(|| format!(
                    "Construction {} PP · upkeep {} BC before climate adjustments\nCommand capacity {:+}",
                    b.cost, b.maintenance, b.effects.command_points
                ));
            return Ok(Some(ColonyAction::Help(format!("{}\n{help}", b.name))));
        }
        Ok(field.clicked().then(|| ColonyAction::Sale(b.id.clone())))
    }
}
