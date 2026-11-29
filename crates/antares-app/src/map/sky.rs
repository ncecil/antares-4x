use super::*;

impl StarMap {
    pub(super) fn paint_sky(&mut self, p: &Painter, rect: Rect, scroll: Vec2, sky: GalaxySky) {
        let texture = self.sky.get_or_insert_with(|| {
            use GalaxySky::*;
            let png: &[u8] = match sky {
                DustLane => include_bytes!("../../assets/galaxy-skies/dust-lane.png"),
                BrokenShell => include_bytes!("../../assets/galaxy-skies/broken-shell.png"),
                GlacialShoals => include_bytes!("../../assets/galaxy-skies/glacial-shoals.png"),
                TidalVeil => include_bytes!("../../assets/galaxy-skies/tidal-veil.png"),
                CinderRift => include_bytes!("../../assets/galaxy-skies/cinder-rift.png"),
            };
            let image = image::load_from_memory(png)
                .expect("built-in galaxy sky")
                .into_rgb8();
            p.ctx().load_texture(
                format!("galaxy sky {sky:?}"),
                ColorImage::from_rgb([image.width() as usize, image.height() as usize], &image),
                TextureOptions::LINEAR,
            )
        });
        let area = sky_rect(rect, texture.size_vec2(), scroll);
        p.with_clip_rect(p.clip_rect().intersect(rect)).image(
            texture.id(),
            area,
            UV,
            Color32::WHITE,
        );
    }
}

fn sky_rect(field: Rect, image: Vec2, scroll: Vec2) -> Rect {
    // Cover at every aspect ratio, with a little extra room to pan on both axes.
    let size = image * (field.width() / image.x).max(field.height() / image.y) * 1.05;
    let margin = (size - field.size()) * 0.5;
    let drift = (scroll * 0.025).clamp(-margin, margin);
    Rect::from_center_size(field.center() - drift, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_covers_the_field_at_pan_limits_and_drifts_behind_the_far_stars() {
        let image = vec2(1672., 941.);
        for size in [vec2(720., 720.), vec2(1680., 950.), vec2(3200., 900.)] {
            let field = Rect::from_min_size(pos2(8., 10.), size);
            let rest = sky_rect(field, image, Vec2::ZERO);
            let moved = sky_rect(field, image, vec2(100., 0.));
            assert_eq!(rest.center().x - moved.center().x, 2.5);
            for offset in [-100_000., 100_000.] {
                assert!(sky_rect(field, image, Vec2::splat(offset)).contains_rect(field));
            }
        }
    }
}
