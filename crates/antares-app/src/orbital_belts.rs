//! Painted fragments sharing a texture atlas and moving along projected orbits.
use crate::{art::Art, orbital};
use antares_sim::{Planet, StarId};
use eframe::egui::{
    cache::{ComputerMut, FrameCache},
    epaint::Vertex,
    *,
};
use std::{f32::consts::TAU, sync::Arc};

struct Fragment {
    angle: f32,
    radius: f32,
    angular_speed: f32,
    height: f32,
    phase: f32,
    spin: f32,
    size: f32,
    light: f32,
    cell: u32,
}

#[derive(Default)]
struct BeltLayout;

impl ComputerMut<(StarId, u8), Arc<[Fragment]>> for BeltLayout {
    fn compute(&mut self, (star, slot): (StarId, u8)) -> Arc<[Fragment]> {
        let mut seed = 0xDA34_1AA5 ^ star.0 ^ (u32::from(slot) << 24);
        let mut sample = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.
        };
        // The orbit-three study has 350 chips and a 220-second period. Keep
        // spacing and lane thickness consistent as the circumference changes.
        let relative_radius = orbital::radii(slot).x / orbital::radii(2).x;
        let count = (350. * relative_radius).round() as usize;
        (0..count)
            .map(|i| {
                let angle = TAU * (i as f32 + 2.5 * (sample() - 0.5)) / count as f32;
                let radius = 1. + 0.045 * (sample() + sample() - 1.) / relative_radius;
                Fragment {
                    angle,
                    radius,
                    angular_speed: (TAU / 220.) * (relative_radius * radius).powf(-1.5),
                    height: (sample() + sample() - 1.) * 1.8,
                    phase: sample() * TAU,
                    spin: (0.11 + 0.13 * sample()) * if sample() < 0.5 { -1. } else { 1. },
                    size: 0.70 + 0.49 * sample(),
                    light: 0.68 + 0.32 * sample(),
                    cell: (64. * sample()) as u32,
                }
            })
            .collect()
    }
}

pub fn paint(ui: &Ui, art: &Art, planet: &Planet, center: Pos2, scale: f32) {
    let radii = orbital::radii(planet.orbit) * scale;
    let extent = radii + Vec2::splat(8. * scale);
    if !ui.is_rect_visible(Rect::from_center_size(center, extent * 2.)) {
        return;
    }
    let fragments = ui.ctx().memory_mut(|memory| {
        memory
            .caches
            .cache::<FrameCache<Arc<[Fragment]>, BeltLayout>>()
            .get((planet.star_id, planet.orbit))
    });
    let time = art.orbital_clock.sample(ui) as f32;
    let mut mesh = Mesh::with_texture(art.asteroid_chips.id());
    mesh.reserve_vertices(fragments.len() * 4);
    mesh.reserve_triangles(fragments.len() * 2);
    for rock in fragments.iter() {
        let angle = rock.angle + time * rock.angular_speed;
        let (y, x) = angle.sin_cos();
        let position =
            center + vec2(radii.x * x, radii.y * y) * rock.radius + vec2(0., rock.height * scale);
        let spin = rock.phase + time * rock.spin;
        let (sin, cos) = spin.sin_cos();
        let side = scale * rock.size * 2.;
        let axis_x = vec2(cos, sin) * side;
        let axis_y = vec2(-sin, cos) * side * (0.87 + 0.13 * cos);
        let light = (255. * rock.light * (0.94 + 0.06 * (angle - spin).cos())) as u8;
        let color = Color32::from_gray(light);
        // The 8 × 8 atlas has transparent padding around each fragment.
        let u = (rock.cell % 8) as f32 / 8.;
        let v = (rock.cell / 8) as f32 / 8.;
        let i = mesh.vertices.len() as u32;
        for (dx, dy) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            mesh.vertices.push(Vertex {
                pos: position + axis_x * dx + axis_y * dy,
                uv: pos2(u + (dx + 1.) / 16., v + (dy + 1.) / 16.),
                color,
            });
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    ui.painter().add(mesh);
}
