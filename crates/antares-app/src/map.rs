use super::art::*;
use antares_sim::*;
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};

pub struct StarMap {
    pub star: Option<StarId>,
    pub fleet: Option<FleetId>,
    pub ship: Option<ShipId>,
    pub course_fleet: Option<FleetId>,
    fleet_list: Option<StarId>,
    clouds: Vec<(Vec2, usize)>,
    initial_view: bool,
    center: Vec2,
    zoom: f32,
    target: Option<Vec2>,
}
impl StarMap {
    pub fn new(g: &GameState, home: Option<StarId>) -> Self {
        let [w, h] = g.galaxy_dimensions();
        let center = home.map_or(vec2(w, h) * 0.5, |id| g.stars()[&id].position.into());
        let clouds = g
            .nebulae()
            .into_iter()
            .map(|(pos, kind)| (Vec2::from(pos), kind))
            .collect();
        Self {
            star: None,
            fleet: None,
            ship: None,
            course_fleet: None,
            fleet_list: None,
            initial_view: true,
            center,
            clouds,
            zoom: (w / 800.).clamp(1.5, 4.5),
            target: None,
        }
    }
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.35, 8.);
    }
    pub fn fit(&mut self, g: &GameState) {
        self.zoom = 1.;
        self.center = Vec2::from(g.galaxy_dimensions()) * 0.5;
        self.target = None;
    }
    pub fn focus(&mut self, s: &Star) {
        self.course_fleet = None;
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
        if self.initial_view {
            let world = vec2(w, h);
            let half = (rect.size() / (2. * fit * self.zoom)).min(world * 0.5);
            self.center = self.center.clamp(half, world - half);
            self.initial_view = false;
        }
        let selected = self
            .fleet
            .or(self.course_fleet)
            .and_then(|id| g.fleets().get(&id));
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
            self.fit(g);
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
            self.zoom_by(factor);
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
        for &(position, kind) in &self.clouds {
            let image = &a.nebulae[kind];
            let area =
                Rect::from_center_size(project(position.into()), image.size_vec2() * (1.4 * scale));
            p.image(image.id(), area, UV, Color32::from_gray(220));
        }
        let human = &g.empires()[&g.player_empire()];
        if let Some(f) = friendly
            && let Ok(range) = g.fleet_fuel_range_pc(c, f.id)
            && range.is_finite()
        {
            let bases = g.supply_stars(human.id);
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
        for s in g.stars().values() {
            if let Some(exit) = g.known_wormhole(human.id, s.id)
                && (s.id < exit || g.known_wormhole(human.id, exit).is_none())
            {
                let ends = [project(s.position), project(g.stars()[&exit].position)];
                p.extend(Shape::dashed_line(
                    &ends,
                    Stroke::new(1.5_f32, Color32::from_rgb(153, 105, 210)),
                    6.,
                    4.,
                ));
            }
        }
        let mut hit_star = None;
        for s in g.stars().values() {
            let at = project(s.position);
            if !rect.expand(45.).contains(at) {
                continue;
            }
            let known = g.charted(human.id, s.id);
            let in_range =
                friendly.is_none_or(|f| g.is_star_in_fuel_range(c, human.id, f.id, s.id));
            let diameter = (31. * self.zoom.sqrt()).clamp(18., 78.);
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
                    .filter_map(|id| g.planet_survey(human.id, *id)?.owner)
                    .collect();
                for (n, owner) in owners.iter().enumerate() {
                    p.circle_stroke(
                        at,
                        diameter * 0.42 + n as f32 * 2.,
                        Stroke::new(1.5_f32, empire_color(&g.empires()[owner])),
                    );
                }
            }
            if self.star == Some(s.id) {
                p.circle_stroke(at, diameter * 0.55, Stroke::new(1_f32, ACCENT));
            } else if friendly.is_some() && in_range {
                p.circle_stroke(
                    at,
                    diameter * 0.38,
                    Stroke::new(1_f32, Color32::from_rgb(64, 118, 124)),
                );
            }
            let name = if known {
                s.name.clone()
            } else {
                format!("{} ?", s.name)
            };
            if known || self.zoom >= 1.15 || cursor.is_some_and(|pos| pos.distance(at) < 28.) {
                p.text(
                    at + vec2(0., (diameter * 0.5).max(16.)),
                    Align2::CENTER_TOP,
                    name,
                    FontId::proportional((rect.height() * 0.021).clamp(14., 23.)),
                    if !in_range {
                        Color32::GRAY
                    } else if known {
                        Color32::WHITE
                    } else {
                        MUTED
                    },
                );
            }
            if cursor.is_some_and(|pos| pos.distance(at) < (diameter * 0.55).max(15.)) {
                hit_star = Some(s.id);
            }
        }
        let mut hit_fleet = None;
        let mut stacks: BTreeMap<StarId, Vec<FleetId>> = BTreeMap::new();
        let mut hit_stack = None;
        let mut slots = BTreeMap::<StarId, u32>::new();
        for force in g
            .monsters()
            .forces
            .values()
            .filter(|f| !f.ships.is_empty() && f.kind != "antares_defense")
        {
            if g.detected_ships(c, human.id, &force.fleet).is_empty() {
                continue;
            }
            let at = project(force.fleet.position);
            let to = project(g.stars()[&force.star].position);
            let rect = Rect::from_center_size(at + vec2(-17., -17.), vec2(30., 26.));
            if let Some(image) = a.monster_hulls.get(&force.picture).and_then(|v| v.first()) {
                p.image(
                    image.id(),
                    rect,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            if force.eta > 0 {
                p.line_segment([at, to], Stroke::new(1_f32, AMBER));
                p.text(
                    rect.left_bottom(),
                    Align2::LEFT_TOP,
                    format!("{}t", force.eta),
                    FontId::monospace(12.),
                    AMBER,
                );
            }
            if cursor.is_some_and(|pos| rect.contains(pos)) {
                r.clone().on_hover_text(&force.name);
            }
        }
        for f in g.fleets().values() {
            if g.detected_ships(c, human.id, f).is_empty() {
                continue;
            }
            let mut at = project(f.position);
            let color = empire_color(&g.empires()[&f.owner]);
            match f.location {
                FleetLocation::Orbiting(id) => {
                    let slot = slots.entry(id).or_default();
                    if *slot >= 2 {
                        stacks.entry(id).or_default().push(f.id);
                        continue;
                    }
                    at += vec2(24. + *slot as f32 * 26., -16.) * self.zoom.sqrt().clamp(0.9, 1.7);
                    *slot += 1;
                }
                FleetLocation::InTransit { .. } => {
                    if let Some(destination) = g.known_route(c, human.id, f) {
                        let dest = project(g.stars()[&destination].position);
                        p.extend(Shape::dashed_line(
                            &[at, dest],
                            Stroke::new(1_f32, color),
                            5.,
                            5.,
                        ));
                        if let Some(eta) = g.observed_eta(c, human.id, f, destination) {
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
            }
            let marker =
                Rect::from_center_size(at, vec2(23., 20.) * self.zoom.sqrt().clamp(0.9, 1.7));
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
        for (&star, ids) in &stacks {
            let point = project(g.stars()[&star].position)
                + vec2(79., -16.) * self.zoom.sqrt().clamp(0.9, 1.7);
            let badge = Rect::from_center_size(point, vec2(35., 20.));
            p.rect_filled(badge, 4., Color32::from_rgb(26, 41, 57));
            p.text(
                point,
                Align2::CENTER_CENTER,
                format!("+{}", ids.len()),
                FontId::proportional(12.),
                Color32::WHITE,
            );
            if cursor.is_some_and(|pt| badge.contains(pt)) {
                hit_stack = Some(star);
            }
        }
        if let Some(star) = self.fleet_list {
            let mut open = true;
            Window::new(format!("Fleets at {}", g.stars()[&star].name))
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                        for f in g
                            .fleets()
                            .values()
                            .filter(|f| f.location == FleetLocation::Orbiting(star))
                        {
                            let n = g.detected_ships(c, human.id, f).len();
                            if n > 0
                                && ui
                                    .button(format!(
                                        "{} fleet {} · {} visible ships",
                                        g.combatant_name(f.owner),
                                        f.id.0,
                                        n
                                    ))
                                    .clicked()
                            {
                                self.fleet = Some(f.id);
                                self.star = Some(star);
                                self.ship = None;
                                self.course_fleet = None;
                                self.fleet_list = None;
                            }
                        }
                    });
                });
            if !open {
                self.fleet_list = None;
            }
        }
        if r.clicked() {
            if let Some(star) = hit_stack {
                self.fleet_list = Some(star);
            } else if let Some(id) = hit_fleet {
                self.course_fleet = None;
                self.fleet = Some(id);
                if let FleetLocation::Orbiting(star) = g.fleets()[&id].location {
                    self.star = Some(star);
                }
            } else if let Some(id) = hit_star {
                self.course_fleet = friendly
                    .filter(|f| matches!(f.location,FleetLocation::Orbiting(at) if at != id))
                    .map(|f| f.id);
                self.fleet = None;
                self.star = Some(id);
            } else {
                self.fleet = None;
                self.star = None;
                self.course_fleet = None;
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
