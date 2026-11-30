//! A painted longitude map turns under a light fixed to the system sun.
use antares_sim::{Body, Planet, PlanetClimate};
use eframe::egui::{epaint::Vertex, *};
use std::{f32::consts::PI, time::Duration};

const ROTATION_SECONDS: f64 = 10.0;

#[derive(Default)]
struct Rotation {
    turns: f64,
    previous: Option<f64>,
}

impl Rotation {
    fn update(&mut self, now: f64, enabled: bool) {
        if let Some(previous) = self.previous {
            self.turns = (self.turns + (now - previous) / ROTATION_SECONDS).rem_euclid(1.0);
        }
        self.previous = enabled.then_some(now);
    }
}

struct SurfacePoint {
    projected: Vec2,
    depth: f32,
    uv: Pos2,
}

pub struct Globes {
    climates: Vec<TextureHandle>,
    gas: TextureHandle,
    points: Vec<SurfacePoint>,
    triangles: Vec<u32>,
    clock: Rotation,
}

impl Globes {
    pub fn new(ctx: &Context) -> Self {
        let load = |name: &str, bytes: &[u8]| {
            let pixels = image::load_from_memory(bytes)
                .expect("built-in orbital surface")
                .into_rgba8();
            ctx.load_texture(
                format!("Orbital surface: {name}"),
                ColorImage::from_rgba_unmultiplied(
                    [pixels.width() as usize, pixels.height() as usize],
                    pixels.as_raw(),
                ),
                TextureOptions::LINEAR_REPEAT.with_mipmap_mode(Some(TextureFilter::Linear)),
            )
        };
        macro_rules! surface {
            ($name:literal) => {
                load(
                    $name,
                    include_bytes!(concat!("../assets/orbital-worlds/", $name, ".png")),
                )
            };
        }
        use PlanetClimate::*;
        let climates = PlanetClimate::ALL
            .iter()
            .map(|climate| match climate {
                Toxic => surface!("toxic"),
                Radiated => surface!("radiated"),
                Barren => surface!("barren"),
                Desert => surface!("desert"),
                Tundra => surface!("tundra"),
                Ocean => surface!("ocean"),
                Swamp => surface!("swamp"),
                Arid => surface!("arid"),
                Terran => surface!("terran"),
                Gaia => surface!("gaia"),
            })
            .collect();

        // Only the facing hemisphere is visible. Continuous U coordinates let the
        // sampler wrap the map seam even as it moves across a triangle.
        const STEPS: u32 = 32;
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for row in 0..=STEPS {
            let v = row as f32 / STEPS as f32;
            let (y, parallel) = ((v - 0.5) * PI).sin_cos();
            for col in 0..=STEPS {
                let u = col as f32 / STEPS as f32 - 0.5;
                let (x, z) = (u * PI).sin_cos();
                points.push(SurfacePoint {
                    projected: vec2(x * parallel, y),
                    depth: z * parallel,
                    uv: pos2(u * 0.5, v),
                });
                if row < STEPS && col < STEPS {
                    let i = row * (STEPS + 1) + col;
                    let j = i + STEPS + 1;
                    triangles.extend([i, i + 1, j, j, i + 1, j + 1]);
                }
            }
        }
        Self {
            climates,
            gas: surface!("gas-giant"),
            points,
            triangles,
            clock: Rotation::default(),
        }
    }

    pub fn update_clock(&mut self, now: f64, animations: bool) {
        self.clock.update(now, animations);
    }

    pub fn paint(&self, ui: &Ui, planet: &Planet, climate: PlanetClimate, rect: Rect, sun: Pos2) {
        let texture = if planet.body == Body::GasGiant {
            &self.gas
        } else {
            &self.climates[climate as usize]
        };
        let tilt = if planet.body == Body::Planet && climate == PlanetClimate::Terran {
            12.0_f32
        } else {
            -7.0
        };
        let (sin, cos) = tilt.to_radians().sin_cos();
        let center = rect.center();
        let light = (sun - center).normalized();
        let radius = rect.size() * 0.5;
        let offset = (f64::from(planet.id.0) * 0.381966 + 0.24 + self.clock.turns).fract() as f32;
        let pixels = radius.min_elem() * ui.ctx().pixels_per_point();
        let half_texel = 0.5 / texture.size()[1] as f32;
        let mut mesh = Mesh::with_texture(texture.id());
        mesh.indices.clone_from(&self.triangles);
        mesh.vertices.extend(self.points.iter().map(|p| {
            let normal = vec2(
                cos * p.projected.x - sin * p.projected.y,
                sin * p.projected.x + cos * p.projected.y,
            );
            let daylight = (0.937 * normal.dot(light) + 0.35 * p.depth).max(0.0);
            let shade = ((0.19 + 0.94 * daylight.sqrt()) * 255.).min(255.) as u8;
            let coverage = (0.5 + pixels * (1.0 - normal.length())).clamp(0.0, 1.0);
            Vertex {
                pos: center + radius * normal,
                uv: pos2(offset + p.uv.x, p.uv.y.clamp(half_texel, 1.0 - half_texel)),
                color: Color32::from_rgba_unmultiplied(
                    shade,
                    shade,
                    shade,
                    (255.0 * coverage) as u8,
                ),
            }
        }));
        ui.painter().add(mesh);
        if self.clock.previous.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_second_rotation_survives_pausing_and_variable_frame_rates() {
        let mut clock = Rotation::default();
        clock.update(31.0, true);
        clock.update(33.5, true);
        assert_eq!(clock.turns, 0.25);
        clock.update(36.0, false);
        clock.update(72.0, false);
        assert_eq!(clock.turns, 0.5);
        clock.update(76.0, true);
        clock.update(81.0, true);
        assert_eq!(clock.turns, 0.);
    }
}
