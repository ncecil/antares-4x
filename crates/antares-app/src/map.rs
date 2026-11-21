use super::art::*;
use antares_sim::*;
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};

pub struct StarMap {
    pub star: Option<StarId>,
    pub fleet: Option<FleetId>,
    center: Vec2,
    zoom: f32,
    target: Option<Vec2>,
}
impl StarMap {
    pub fn new(dim: [f32; 2], home: Option<StarId>) -> Self {
        Self {
            star: home,
            fleet: None,
            center: Vec2::from(dim) * 0.5,
            zoom: 1.,
            target: None,
        }
    }
    pub fn focus(&mut self, s: &Star) {
        self.star = Some(s.id);
        self.target = Some(s.position.into());
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        cmd: &mut Option<PlayerCommand>,
        keyboard: bool,
    ) {
        let (r, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = r.rect;
        let [w, h] = g.galaxy_dimensions();
        let fit = (rect.width() / w).min(rect.height() / h).max(0.001);
        let selected = self.fleet.and_then(|id| g.fleets().get(&id));
        let friendly = selected.filter(|f| f.owner == g.player_empire());
        let input = if keyboard {
            ui.input(|i| {
                let axis = |neg: Key, alt_neg: Key, pos: Key, alt_pos: Key| {
                    i32::from(i.key_down(pos) || i.key_down(alt_pos)) as f32
                        - i32::from(i.key_down(neg) || i.key_down(alt_neg)) as f32
                };
                (
                    vec2(
                        axis(Key::A, Key::ArrowLeft, Key::D, Key::ArrowRight),
                        axis(Key::W, Key::ArrowUp, Key::S, Key::ArrowDown),
                    ) * i.stable_dt.min(0.05)
                        * 580.,
                    i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                    i.key_pressed(Key::Minus),
                    i.key_pressed(Key::Home),
                )
            })
        } else {
            (Vec2::ZERO, false, false, false)
        };
        if input.3 {
            self.zoom = 1.;
            self.center = vec2(w, h) * 0.5;
            self.target = None;
        }
        let mut pan = input.0;
        if r.dragged_by(PointerButton::Middle)
            || (friendly.is_none() && r.dragged_by(PointerButton::Secondary))
        {
            pan -= r.drag_delta();
        }
        if pan != Vec2::ZERO {
            self.center += pan / (fit * self.zoom);
            self.target = None;
            ui.ctx().request_repaint();
        }
        let mut factor = if input.1 {
            1.2
        } else if input.2 {
            1. / 1.2
        } else {
            1.
        };
        let mut anchor = rect.center();
        if r.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0. {
                factor *= (scroll * 0.004).exp();
                anchor = r.hover_pos().unwrap_or(anchor);
            }
        }
        if factor != 1. {
            let old = self.zoom;
            self.zoom = (self.zoom * factor).clamp(0.35, 3.);
            self.center += (anchor - rect.center()) * (1. / old - 1. / self.zoom) / fit;
            self.target = None;
        }
        if let Some(target) = self.target {
            let delta = target - self.center;
            if delta.length() * fit * self.zoom < 0.6 {
                self.center = target;
                self.target = None;
            } else {
                self.center += delta * (1. - (-12. * ui.input(|i| i.stable_dt.min(0.1))).exp());
                ui.ctx().request_repaint();
            }
        }
        self.center = self
            .center
            .clamp(vec2(-w * 0.15, -h * 0.15), vec2(w * 1.15, h * 1.15));
        let scale = fit * self.zoom;
        let project = |point: [f32; 2]| rect.center() + (Vec2::from(point) - self.center) * scale;
        a.backdrop(&p, rect, self.center * scale);
        let human = &g.empires()[&g.player_empire()];
        if let Some(f) = friendly
            && let Ok(range) = g.fleet_fuel_range_pc(c, f.id)
        {
            let bases: BTreeSet<_> = g
                .colonies()
                .values()
                .filter(|b| b.owner == human.id)
                .map(|b| b.star_id)
                .collect();
            let centers: Vec<_> = bases
                .iter()
                .map(|id| project(g.stars()[id].position))
                .collect();
            let radius = range * PARSECS_TO_WORLD * scale;
            for &at in &centers {
                for (start, end) in exposed_arcs(at, radius, &centers) {
                    let segments = ((end - start) * 24.).ceil() as usize;
                    let arc: Vec<_> = (0..=segments)
                        .map(|i| {
                            let angle = start + (end - start) * i as f32 / segments as f32;
                            at + Vec2::angled(angle) * radius
                        })
                        .collect();
                    p.extend(Shape::dashed_line(
                        &arc,
                        Stroke::new(1_f32, Color32::from_rgb(72, 130, 141)),
                        5.,
                        4.,
                    ));
                }
            }
        }
        let cursor = r.interact_pointer_pos().or(r.hover_pos());
        let mut hit_star = None;
        for s in g.stars().values() {
            let at = project(s.position);
            if !rect.expand(45.).contains(at) {
                continue;
            }
            let known = human.explored_stars.contains(&s.id);
            let in_range =
                friendly.is_none_or(|f| g.is_star_in_fuel_range(c, human.id, f.id, s.id));
            let diameter = (30. * self.zoom.sqrt()).clamp(16., 42.);
            let tint = if !in_range {
                Color32::from_gray(80)
            } else if known {
                Color32::WHITE
            } else {
                Color32::from_gray(168)
            };
            p.image(
                a.stars[s.class as usize].id(),
                Rect::from_center_size(at, Vec2::splat(diameter)),
                UV,
                tint,
            );
            if known {
                let owners: BTreeSet<_> = s
                    .planets
                    .iter()
                    .filter_map(|id| g.planets()[id].colony_id)
                    .map(|id| g.colonies()[&id].owner)
                    .collect();
                for (n, owner) in owners.iter().enumerate() {
                    p.circle_stroke(
                        at,
                        14. + n as f32 * 2.,
                        Stroke::new(1.5_f32, empire_color(&g.empires()[owner])),
                    );
                }
            }
            if self.star == Some(s.id) {
                p.circle_stroke(at, 18., Stroke::new(1_f32, ACCENT));
            } else if friendly.is_some() && in_range {
                p.circle_stroke(at, 11., Stroke::new(1_f32, Color32::from_rgb(64, 118, 124)));
            }
            let name = if known {
                s.name.clone()
            } else {
                format!("{} ?", s.name)
            };
            p.text(
                at + vec2(0., (diameter * 0.5).max(16.)),
                Align2::CENTER_TOP,
                name,
                FontId::proportional(13.),
                if !in_range {
                    Color32::GRAY
                } else if known {
                    Color32::WHITE
                } else {
                    MUTED
                },
            );
            if cursor.is_some_and(|pos| pos.distance(at) < 17.) {
                hit_star = Some(s.id);
            }
        }
        let mut hit_fleet = None;
        let mut slots = BTreeMap::<StarId, u32>::new();
        for f in g.fleets().values() {
            let mut at = project(f.position);
            let color = empire_color(&g.empires()[&f.owner]);
            match f.location {
                FleetLocation::Orbiting(id) => {
                    if f.owner != human.id && !human.explored_stars.contains(&id) {
                        continue;
                    }
                    let slot = slots.entry(id).or_default();
                    at += vec2(22. + *slot as f32 * 23., -15.);
                    *slot += 1;
                }
                FleetLocation::InTransit { destination, .. } => {
                    if f.owner != human.id {
                        continue;
                    }
                    let dest = project(g.stars()[&destination].position);
                    p.extend(Shape::dashed_line(
                        &[at, dest],
                        Stroke::new(1_f32, color),
                        5.,
                        5.,
                    ));
                    if let Some(eta) = g.fleet_eta_turns(c, f.id, destination) {
                        let mid = at.lerp(dest, 0.5);
                        p.rect_filled(
                            Rect::from_center_size(mid, vec2(32., 18.)),
                            4.,
                            Color32::from_rgb(20, 37, 51),
                        );
                        p.text(
                            mid,
                            Align2::CENTER_CENTER,
                            format!("{eta}t"),
                            FontId::monospace(11.),
                            Color32::WHITE,
                        );
                    }
                }
            }
            let marker = Rect::from_center_size(at, vec2(22., 19.));
            p.rect_filled(marker, 4., Color32::from_rgb(26, 41, 57));
            let icon = a.fleet_icon(g.empires()[&f.owner].color_rgb);
            p.image(icon, marker.shrink(2.), UV, Color32::WHITE);
            p.line_segment(
                [marker.left_bottom(), marker.right_bottom()],
                Stroke::new(2_f32, color),
            );
            if self.fleet == Some(f.id) {
                p.rect_stroke(
                    marker.expand(2.),
                    4.,
                    Stroke::new(1_f32, ACCENT),
                    StrokeKind::Outside,
                );
            }
            if cursor.is_some_and(|pos| marker.contains(pos)) {
                hit_fleet = Some(f.id);
            }
        }
        if r.clicked() {
            if let Some(id) = hit_fleet {
                self.fleet = Some(id);
                if let FleetLocation::Orbiting(star) = g.fleets()[&id].location {
                    self.star = Some(star);
                }
            } else if let Some(id) = hit_star {
                self.star = Some(id);
            } else {
                self.fleet = None;
                self.star = None;
            }
        }
        if r.secondary_clicked()
            && let (Some(f), Some(star)) = (friendly, hit_star)
        {
            *cmd = Some(PlayerCommand::MoveFleet {
                fleet_id: f.id,
                destination: star,
            });
            self.star = Some(star);
        }
        a.bezel(&p, rect);
        if hit_star.is_some() || hit_fleet.is_some() {
            r.on_hover_cursor(CursorIcon::PointingHand);
        }
        p.text(
            rect.right_bottom() - vec2(22., 22.),
            Align2::RIGHT_BOTTOM,
            format!("{:.0}%   ·   Home to fit", self.zoom * 100.),
            FontId::monospace(12.),
            MUTED,
        );
    }
}
fn empire_color(e: &Empire) -> Color32 {
    let [r, g, b] = e.color_rgb;
    Color32::from_rgb(r, g, b)
}

// Boundary of the union of equal-radius fuel discs. Each neighboring colony
// covers one angular interval, possibly wrapping across the zero-angle seam.
fn exposed_arcs(at: Pos2, radius: f32, centers: &[Pos2]) -> Vec<(f32, f32)> {
    use std::f32::consts::TAU;
    if radius <= 0. {
        return vec![];
    }
    let mut covered = Vec::new();
    for &other in centers {
        let delta = other - at;
        let distance = delta.length();
        if distance == 0. || distance >= 2. * radius {
            continue;
        }
        let half = (distance / (2. * radius)).acos();
        let start = (delta.angle() - half).rem_euclid(TAU);
        let end = start + 2. * half;
        covered.push((start, end.min(TAU)));
        if end > TAU {
            covered.push((0., end - TAU));
        }
    }
    covered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut arcs = Vec::new();
    let mut angle = 0_f32;
    for (start, end) in covered {
        if start > angle {
            arcs.push((angle, start));
        }
        angle = angle.max(end);
    }
    if angle < TAU {
        arcs.push((angle, TAU));
    }
    arcs
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exterior_fuel_arcs_remain_after_colonization() {
        use std::f32::consts::{FRAC_PI_3, TAU};
        let base = Pos2::ZERO;
        let neighboring = pos2(10., 0.);
        assert_eq!(
            exposed_arcs(base, 10., &[base, pos2(30., 0.)]),
            vec![(0., TAU)]
        );
        let arcs = exposed_arcs(base, 10., &[base, neighboring]);
        assert_eq!(arcs.len(), 1);
        assert!((arcs[0].0 - FRAC_PI_3).abs() < 1e-5);
        assert!((arcs[0].1 - (TAU - FRAC_PI_3)).abs() < 1e-5);
        assert_eq!(
            exposed_arcs(neighboring, 10., &[base, neighboring]).len(),
            2
        );
    }
}
