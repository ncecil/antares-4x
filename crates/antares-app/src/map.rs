use super::art::*;
use antares_sim::*;
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};

pub enum WorldOrder {
    Unload(FleetId, BTreeSet<ShipId>),
}
pub struct StarMap {
    pub prefs: crate::preferences::Preferences,
    pub fresh_fleet: bool,
    pub fleet_opened: Option<f64>,
    pub enter_colony: Option<ColonyId>,
    pub viewport: Rect,
    pub popup_rect: Option<Rect>,
    pub star: Option<StarId>,
    pub remembered: BTreeMap<StarId, PlanetId>,
    pub system_window: Option<(StarId, Pos2)>,
    pub star_screen: Pos2,
    pub fleet: Option<FleetId>,
    pub selected_ships: BTreeSet<ShipId>,
    pub fleet_window: Option<Pos2>,
    pub fleet_row: usize,
    pub dock_origin: Option<StarId>,
    pub world_order: Option<WorldOrder>,
    pub route_hint: Option<String>,
    pub fleet_list: Option<StarId>,
    clouds: Vec<(Vec2, usize)>,
    initial_view: bool,
    center: Vec2,
    zoom: f32,
    pub preview: Option<f32>,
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
            prefs: Default::default(),
            fresh_fleet: false,
            fleet_opened: None,
            enter_colony: None,
            viewport: Rect::NOTHING,
            popup_rect: None,
            star: None,
            remembered: Default::default(),
            system_window: None,
            star_screen: Pos2::ZERO,
            fleet: None,
            selected_ships: Default::default(),
            fleet_window: None,
            fleet_row: 0,
            dock_origin: None,
            world_order: None,
            route_hint: None,
            fleet_list: None,
            initial_view: true,
            center,
            clouds,
            zoom: (w / 800.).clamp(1.5, 4.5),
            preview: None,
            target: None,
        }
    }
    pub fn open_fleet(&mut self, id: FleetId, dock: Option<StarId>) {
        self.fresh_fleet = true;
        self.fleet_opened = None;
        self.selected_ships.clear();
        self.fleet_row = 0;
        self.dock_origin = dock;
        self.fleet = Some(id);
        self.star = dock;
        self.world_order = None;
    }
    pub fn close_fleet(&mut self) {
        self.selected_ships.clear();
        self.fleet = None;
        self.star = self.dock_origin.take();
    }
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.35, 8.);
    }
    pub fn start_zoom(&mut self, inward: bool) {
        self.preview = Some(
            (self.preview.unwrap_or(self.zoom) * if inward { 1.5 } else { 1. / 1.5 })
                .clamp(0.35, 8.),
        );
    }
    fn cycle(&mut self, g: &GameState, c: &ContentRegistry, fleets: bool, forward: bool) {
        if fleets {
            let owner = self
                .fleet
                .and_then(|id| g.fleets().get(&id))
                .map_or(g.player_empire(), |f| f.owner);
            let ids = g
                .fleets()
                .values()
                .filter(|f| {
                    f.owner == owner && !g.detected_ships(c, g.player_empire(), f).is_empty()
                })
                .map(|f| f.id)
                .collect::<Vec<_>>();
            if let Some(id) = cycle_id(&ids, self.fleet, forward) {
                let f = &g.fleets()[&id];
                self.open_fleet(id, None);
                self.star = match f.location {
                    FleetLocation::Orbiting(s) => Some(s),
                    _ => None,
                };
                self.target = Some(f.position.into());
            }
        } else {
            let ids = g
                .colonies()
                .values()
                .filter(|col| col.owner == g.player_empire())
                .map(|col| col.star_id)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            if let Some(id) = cycle_id(&ids, self.star, forward) {
                self.fleet = None;
                self.focus(&g.stars()[&id]);
                self.choose_colony(g, id);
            }
        }
    }
    fn choose_colony(&mut self, g: &GameState, id: StarId) {
        if self.prefs.select_colony {
            let remembered = self.remembered.get(&id);
            let colony = g
                .colonies()
                .values()
                .filter(|v| {
                    v.star_id == id
                        && v.owner == g.player_empire()
                        && (!v.outpost || Some(&v.planet_id) == remembered)
                })
                .min_by_key(|v| {
                    (
                        Some(&v.planet_id) != remembered,
                        g.planets()[&v.planet_id].orbit,
                    )
                });
            if let Some(colony) = colony {
                self.remembered.insert(id, colony.planet_id);
                self.enter_colony = Some(colony.id);
            }
        }
    }
    pub fn fit(&mut self, g: &GameState) {
        self.zoom = 1.;
        self.center = Vec2::from(g.galaxy_dimensions()) * 0.5;
        self.target = None;
    }
    pub fn focus(&mut self, s: &Star) {
        self.selected_ships.clear();
        self.world_order = None;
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
    ) -> Option<usize> {
        let mut cue = None;
        if keyboard && self.fleet_list.is_none() && self.preview.is_none() {
            for (key, fleets, forward) in [
                (Key::F1, true, false),
                (Key::F2, true, true),
                (Key::F5, false, true),
                (Key::F6, false, false),
            ] {
                if ui.input(|i| i.key_pressed(key)) {
                    self.cycle(g, c, fleets, forward);
                }
            }
        }
        let (r, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = r.rect;
        self.viewport = rect;
        self.popup_rect = None;
        let [w, h] = g.galaxy_dimensions();
        let fit = (rect.width() / w).min(rect.height() / h).max(0.001);
        if self.initial_view {
            let world = vec2(w, h);
            let half = (rect.size() / (2. * fit * self.zoom)).min(world * 0.5);
            self.center = self.center.clamp(half, world - half);
            self.initial_view = false;
        }
        let selected = self.fleet.and_then(|id| g.fleets().get(&id));
        let friendly =
            selected.filter(|f| f.owner == g.player_empire() && !self.selected_ships.is_empty());
        let selected_range = friendly.and_then(|f| {
            g.selected_fuel_range(c, f.owner, f.id, &self.selected_ships)
                .ok()
        });
        self.route_hint = None;
        let input = if keyboard && self.fleet_list.is_none() && self.preview.is_none() {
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
        if r.hovered() && self.preview.is_none() {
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
        let center = self.center;
        let project = |point: [f32; 2]| rect.center() + (Vec2::from(point) - center) * scale;
        a.backdrop(&p, rect, self.center * scale);
        for &(position, kind) in &self.clouds {
            let image = &a.nebulae[kind];
            let area =
                Rect::from_center_size(project(position.into()), image.size_vec2() * (1.4 * scale));
            p.image(image.id(), area, UV, Color32::from_gray(220));
        }
        let human = &g.empires()[&g.player_empire()];
        if self.prefs.relocation {
            for col in g.colonies().values().filter(|v| v.owner == human.id) {
                if let Some(to) = col.relocation {
                    p.line_segment(
                        [
                            project(g.stars()[&col.star_id].position),
                            project(g.stars()[&to].position),
                        ],
                        Stroke::new(1.5_f32, ACCENT),
                    );
                }
            }
        }
        if let Some(range) = selected_range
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
            let in_range = selected_range.is_none_or(|range| g.in_range(human.id, s.id, range));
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
            if let Some(name) = g.star_name(c, human.id, s.id) {
                let height = (rect.height() * 0.023).clamp(14., 23.);
                let area = Rect::from_center_size(
                    at + vec2(0., (diameter * 0.5).max(16.) + height * 0.5),
                    vec2(150., height),
                );
                a.fonts[0].paint(
                    &p,
                    area,
                    name,
                    height,
                    if !in_range {
                        Color32::GRAY
                    } else if known {
                        s.planets
                            .iter()
                            .find_map(|id| g.planet_survey(human.id, *id)?.owner)
                            .map_or(Color32::WHITE, |owner| empire_color(&g.empires()[&owner]))
                    } else {
                        MUTED
                    },
                );
            }
            if cursor.is_some_and(|pos| pos.distance(at) < (diameter * 0.55).max(15.)) {
                hit_star = Some(s.id);
            }
        }
        if let Some(star) = hit_star {
            r.clone().on_hover_text(
                g.star_name(c, human.id, star)
                    .unwrap_or("Unexplored system"),
            );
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
                let label = format!(
                    "{} / {} visible ships",
                    g.combatant_name(f.owner),
                    g.detected_ships(c, human.id, f).len()
                );
                let size = vec2(173., 22.);
                let card = Rect::from_min_size(
                    (marker.left_top() - vec2(size.x * 0.35, size.y + 3.))
                        .clamp(rect.min, (rect.max - size).max(rect.min)),
                    size,
                );
                p.rect_filled(card, 2., Color32::from_rgb(10, 17, 28));
                a.fonts[2].paint(&p, card, &label, 13., Color32::LIGHT_GREEN);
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
            let title = format!(
                "Fleets at {}",
                g.star_name(c, human.id, star)
                    .unwrap_or("unexplored system")
            );
            let modal = crate::management::utility_dialog(
                ui.ctx(),
                a,
                "stacked fleets",
                &title,
                vec2(435., 260.),
                |ui| {
                    ScrollArea::vertical()
                        .max_height(ui.available_height() - 40.)
                        .show(ui, |ui| {
                            for f in g
                                .fleets()
                                .values()
                                .filter(|f| f.location == FleetLocation::Orbiting(star))
                            {
                                let n = g.detected_ships(c, human.id, f).len();
                                let label = format!(
                                    "{} fleet {} / {} visible ships",
                                    g.combatant_name(f.owner),
                                    f.id.0,
                                    n
                                );
                                if n > 0
                                    && crate::management::action_key(ui, a, &label, true).clicked()
                                {
                                    self.open_fleet(f.id, None);
                                    self.fleet_list = None;
                                }
                            }
                        });
                    crate::management::action_key(ui, a, "Cancel", true).clicked()
                },
            );
            if modal.inner || modal.should_close() {
                self.fleet_list = None;
            }
            return cue;
        }
        if let Some(id) = self.star {
            self.star_screen = project(g.stars()[&id].position);
        }
        if let Some(level) = self.preview {
            if let Some(pos) = r.hover_pos() {
                let preview =
                    Rect::from_center_size(pos, rect.size() * (self.zoom / level).min(0.95));
                p.rect_stroke(preview, 0., Stroke::new(2_f32, AMBER), StrokeKind::Inside);
                p.text(
                    rect.center_bottom() - vec2(0., 23.),
                    Align2::CENTER_BOTTOM,
                    format!(
                        "Zoom {:.0}% · Click to center · Right-click or Esc to cancel",
                        level * 100.
                    ),
                    FontId::proportional(16.),
                    Color32::WHITE,
                );
                if r.clicked() {
                    self.center += (pos - rect.center()) / scale;
                    self.zoom = level;
                    self.target = None;
                    self.preview = None;
                    cue = Some(41);
                } else if r.secondary_clicked() {
                    self.preview = None;
                }
            }
            a.bezel(&p, rect);
            return cue;
        }
        if let (Some(f), Some(star)) = (friendly, hit_star) {
            let result = g.selected_course(c, human.id, f.id, &self.selected_ships, star);
            let name = g
                .star_name(c, human.id, star)
                .unwrap_or("Unexplored system");
            self.route_hint = Some(match &result {
                Ok(0) => format!("{name} / Hold here"),
                Ok(eta) => format!("{name} - {eta} turn{}", if *eta == 1 { "" } else { "s" }),
                Err(CommandError::OutOfRange) => format!("{name} / Out of range"),
                Err(CommandError::AlreadyThere) => format!("{name} / Already in orbit"),
                Err(err) => err.to_string(),
            });
            p.extend(Shape::dashed_line(
                &[project(f.position), project(g.stars()[&star].position)],
                Stroke::new(
                    2_f32,
                    if result.is_ok() {
                        Color32::LIGHT_GREEN
                    } else {
                        Color32::LIGHT_RED
                    },
                ),
                6.,
                4.,
            ));
        }
        if r.clicked() {
            if let (Some(f), Some(star)) = (friendly, hit_star) {
                *cmd = Some(PlayerCommand::MoveShips {
                    fleet: f.id,
                    ships: self.selected_ships.clone(),
                    destination: star,
                });
            } else if let Some(star) = hit_stack {
                self.fleet_list = Some(star);
            } else if let Some(id) = hit_fleet {
                self.open_fleet(id, None);
            } else if let Some(id) = hit_star {
                self.selected_ships.clear();
                self.world_order = None;
                self.fleet = None;
                self.star = Some(id);
                self.choose_colony(g, id);
                self.star_screen = project(g.stars()[&id].position);
                self.system_window = None;
            } else if self.selected_ships.is_empty() {
                self.fleet = None;
                self.star = None;
                self.world_order = None;
            } else {
                self.selected_ships.clear();
            }
            if hit_star.is_some() || hit_fleet.is_some() || hit_stack.is_some() {
                cue = Some(41);
            }
        }
        if r.secondary_clicked() && !self.selected_ships.is_empty() {
            self.selected_ships.clear();
            cue = Some(40);
        }
        a.bezel(&p, rect);
        if hit_star.is_some() || hit_fleet.is_some() {
            r.on_hover_cursor(CursorIcon::PointingHand);
        }
        p.text(
            rect.right_bottom() - vec2(22., 22.),
            Align2::RIGHT_BOTTOM,
            format!(
                "{:.0}%   ·   Fit galaxy (Home) · Homeworld (H)",
                self.zoom * 100.
            ),
            FontId::monospace(12.),
            MUTED,
        );
        cue
    }
}
fn cycle_id<T: Copy + PartialEq>(ids: &[T], current: Option<T>, forward: bool) -> Option<T> {
    if ids.is_empty() {
        return None;
    }
    let n = ids.len();
    let pos = ids.iter().position(|id| Some(*id) == current);
    Some(
        ids[if forward {
            pos.map_or(0, |i| (i + 1) % n)
        } else {
            pos.map_or(n - 1, |i| (i + n - 1) % n)
        }],
    )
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
