//! The river basin is a painted backdrop. All interactive scenery still belongs to Surface.
use super::*;
use std::cell::OnceCell;

#[derive(Default)]
pub(crate) struct RiverBasin {
    paintings: [OnceCell<TextureHandle>; 3],
}

fn development(population: u32, installations: usize) -> f32 {
    // Settle the peninsula first, then build out the two banks. A full small colony
    // or a vacant industrial world should not look like a planet-wide city.
    let residents = (population.saturating_sub(1) as f32 / 14.).min(1.);
    let facilities = (installations as f32 / 8.).min(1.);
    2. * residents.min(facilities)
}

impl RiverBasin {
    pub(crate) fn applies(terrain: usize) -> bool {
        terrain == PlanetClimate::Terran as usize * 3 + 2
    }

    fn texture(&self, ctx: &Context, stage: usize) -> &TextureHandle {
        self.paintings[stage].get_or_init(|| {
            let images: [&[u8]; 3] = [
                include_bytes!("../../assets/colony-river/frontier.png"),
                include_bytes!("../../assets/colony-river/settled.png"),
                include_bytes!("../../assets/colony-river/metropolis.png"),
            ];
            let img = image::load_from_memory(images[stage])
                .expect("built-in river basin painting")
                .into_rgb8();
            ctx.load_texture(
                format!("Terran river basin {stage}"),
                ColorImage::from_rgb([img.width() as usize, img.height() as usize], &img),
                TextureOptions::LINEAR,
            )
        })
    }

    pub(crate) fn paint(&self, painter: &Painter, window: Rect, panel: Panel, col: &Colony) {
        let progress = development(col.population(), col.buildings.len());
        let stage = progress.floor() as usize;
        let base = self.texture(painter.ctx(), stage);
        // Hold the terrace edge at native y=278. The rearmost installed road begins
        // at y=285. Cropping the panorama horizontally keeps every plot grounded.
        // Keep the open city decks outside the full width of the 6×6 foreground.
        let width = (2. * panel.rect.height()).max(window.width());
        let x = Rangef::new(
            panel.rect.center().x - width * 0.5,
            panel.rect.center().x + width * 0.5,
        );
        let brush = painter.with_clip_rect(window.intersect(painter.clip_rect()));
        let rows = [(150., 278., 0., 0.49), (278., 480., 0.49, 1.)];
        for (top, bottom, v0, v1) in rows {
            let y = panel.area(0., top, 1., bottom - top).y_range();
            let rect = Rect::from_x_y_ranges(x, y);
            brush.image(
                base.id(),
                rect,
                Rect::from_min_max(pos2(0., v0), pos2(1., v1)),
                Color32::WHITE,
            );
            let growth = progress.fract();
            if growth > 0. {
                let next = self.texture(painter.ctx(), stage + 1);
                // Advance a narrow, feathered boundary out from the peninsula.
                // The two paintings coincide at the river, mountains and horizon.
                let mut mesh = Mesh::with_texture(next.id());
                let reach = growth * 0.55;
                for (i, (u, alpha)) in [
                    (0.5 - reach, 0),
                    (0.5 - reach + 0.05, 255),
                    (0.5 + reach - 0.05, 255),
                    (0.5 + reach, 0),
                ]
                .into_iter()
                .enumerate()
                {
                    let u = if i < 2 { u.min(0.5) } else { u.max(0.5) }.clamp(0., 1.);
                    let color = Color32::from_white_alpha(alpha);
                    for (y, v) in [(rect.top(), v0), (rect.bottom(), v1)] {
                        mesh.vertices.push(epaint::Vertex {
                            pos: pos2(lerp(x, u), y),
                            uv: pos2(u, v),
                            color,
                        });
                    }
                    if i > 0 {
                        let j = 2 * i as u32;
                        mesh.add_triangle(j - 2, j - 1, j);
                        mesh.add_triangle(j, j - 1, j + 1);
                    }
                }
                brush.add(Shape::mesh(mesh));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn river_development_tracks_residents_and_finished_installations() {
        assert_eq!(development(1, 20), 0.);
        assert_eq!(development(20, 0), 0.);
        assert_eq!(development(8, 4), 1.);
        assert_eq!(development(15, 8), 2.);
        assert_eq!(development(u32::MAX, usize::MAX), 2.);
        for climate in 0..10 {
            for variant in 0..3 {
                assert_eq!(
                    RiverBasin::applies(3 * climate + variant),
                    climate == PlanetClimate::Terran as usize && variant == 2
                );
            }
        }
    }
}
