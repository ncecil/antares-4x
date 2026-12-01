mod sky;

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
    sky: Option<TextureHandle>,
    clouds: Vec<(Vec2, usize)>,
    initial_view: bool,
    center: Vec2,
    zoom: f32,
    max_zoom: f32,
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
            sky: None,
            zoom: if g.has_generated_nebulae() {
                1.
            } else {
                (w / 800.).clamp(1., 3.)
            },
            max_zoom: (w / 800.).clamp(1.5, 4.),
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
        self.zoom = (self.zoom * factor).clamp(1., self.max_zoom);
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
        layout: &crate::chrome::DeckLayout,
    ) -> Option<usize> {
        let mut cue = None;
        let keyboard = ui.is_enabled();
        if keyboard && self.fleet_list.is_none() {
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
        let (r, p) = ui.allocate_painter(layout.field().size(), Sense::click_and_drag());
        let over_map = |pos: Pos2| !layout.covers(&a.chrome, pos);
        let pointer_on_map = ui.input(|i| i.pointer.interact_pos().is_some_and(over_map));
        let drag_from_map = ui.input(|i| i.pointer.press_origin().is_some_and(over_map));
        let rect = layout.camera_rect();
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
        let input = if keyboard && self.fleet_list.is_none() {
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
                    !i.modifiers.command
                        && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                    !i.modifiers.command && i.key_pressed(Key::Minus),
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
        if drag_from_map
            && (r.dragged_by(PointerButton::Middle)
                || (friendly.is_none() && r.dragged_by(PointerButton::Secondary)))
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
        if r.hovered() && pointer_on_map {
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
            let half = (rect.size() / (2. * fit * self.zoom)).min(vec2(w, h) * 0.5);
            let target = target.clamp(half, vec2(w, h) - half);
            let delta = target - self.center;
            if delta.length() * fit * self.zoom < 0.6 {
                self.center = target;
                self.target = None;
            } else {
                self.center += delta * (1. - (-12. * ui.input(|i| i.stable_dt.min(0.1))).exp());
                ui.ctx().request_repaint();
            }
        }
        let scale = fit * self.zoom;
        let world = vec2(w, h);
        let half = (rect.size() / (2. * scale)).min(world * 0.5);
        self.center = self.center.clamp(half, world - half);
        let center = self.center;
        let project = |point: [f32; 2]| rect.center() + (Vec2::from(point) - center) * scale;
        self.paint_sky(&p, r.rect, (center - world * 0.5) * scale, g.galaxy_sky());
        a.starfield(&p, r.rect, center * scale);
        // Pick the closest native scale as the widescreen map zooms continuously.
        let relative_scale = w / (1012. * self.zoom);
        let native_scales = [1., 1.5, 2., 3.];
        let zoom = native_scales
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (relative_scale - **a)
                    .abs()
                    .total_cmp(&(relative_scale - **b).abs())
            })
            .unwrap()
            .0;
        for &(position, kind) in &self.clouds {
            let image = &a.nebulae[kind][if g.has_generated_nebulae() { zoom } else { 0 }];
            let area = if g.has_generated_nebulae() {
                Rect::from_min_size(
                    project(position.into()),
                    image.size_vec2() * (2. * native_scales[zoom] * scale),
                )
            } else {
                Rect::from_center_size(project(position.into()), image.size_vec2() * (1.4 * scale))
            };
            // Local nebulae still identify regions with shield interference.
            p.image(image.id(), area, UV, Color32::from_white_alpha(72));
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
        let cursor = r
            .interact_pointer_pos()
            .or(r.hover_pos())
            .filter(|&pos| over_map(pos));
        for (a, b) in g.visible_wormholes(c, human.id) {
            p.line_segment(
                [
                    project(g.stars()[&a].position),
                    project(g.stars()[&b].position),
                ],
                Stroke::new(1.5_f32, Color32::from_rgb(119, 92, 153)),
            );
        }
        let mut hit_star = None;
        let mut star_radii = BTreeMap::new();
        for s in g.stars().values() {
            let at = project(s.position);
            if !r.rect.expand(45.).contains(at) {
                continue;
            }
            let known = g.charted(human.id, s.id);
            let in_range = selected_range.is_none_or(|range| g.in_range(human.id, s.id, range));
            let unit = rect.height() / 420.;
            let art = &a.stars[s.class as usize];
            let diameter = if let Some([offset, _]) = s.appearance {
                let index = if s.class == StarClass::BlackHole {
                    zoom
                } else {
                    zoom + usize::from(offset)
                };
                art.map_diameters[index.min(art.map_diameters.len() - 1)] * unit
            } else {
                13. * unit * self.zoom.sqrt()
            };
            star_radii.insert(s.id, diameter / 2.);
            let tint = if !in_range {
                Color32::from_gray(80)
            } else if known {
                Color32::WHITE
            } else {
                Color32::from_gray(168)
            };
            p.image(
                art.map.id(),
                Rect::from_center_size(at, Vec2::splat(diameter)),
                UV,
                tint,
            );
            if s.class != StarClass::BlackHole
                && let Some(name) = g.star_name(c, human.id, s.id)
            {
                let height = (rect.height() * 0.023).max(10.);
                let mut owners = BTreeMap::<EmpireId, usize>::new();
                let mut outposts_only = true;
                for (owner, outpost) in g.visible_star_banners(c, human.id, s) {
                    *owners.entry(owner).or_default() += 1;
                    outposts_only &= outpost;
                }
                let mut name = if outposts_only && !owners.is_empty() {
                    name.to_lowercase()
                } else {
                    name.to_owned()
                };
                if !human.explored_stars.contains(&s.id)
                    && !owners.contains_key(&human.id)
                    && g.lore(c, human.id)
                {
                    name = format!("({name})");
                }
                let width = a
                    .text
                    .small
                    .width(ui.painter(), &name, height)
                    .min(12. * height)
                    + 2.;
                let area = Rect::from_center_size(
                    at + vec2(0., diameter * 0.5 + height * 0.5),
                    vec2(width, height),
                );
                let focused = self.star == Some(s.id)
                    || cursor.is_some_and(|pos| pos.distance(at) < diameter * 0.55);
                let pulse = if focused && self.prefs.animations {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                    ((ui.input(|i| i.time) * 5.).sin() * 0.12 + 1.08) as f32
                } else {
                    1.
                };
                let total: usize = owners.values().sum();
                if total == 0 || !in_range {
                    a.text.small.paint(
                        &p,
                        area,
                        &name,
                        height,
                        Color32::from_gray(if in_range { 155 } else { 90 }).gamma_multiply(pulse),
                    );
                } else {
                    let mut start = area.left();
                    let mut count = 0;
                    for (owner, n) in owners {
                        count += n;
                        let end = area.left() + area.width() * count as f32 / total as f32;
                        let slice =
                            Rect::from_min_max(pos2(start, area.top()), pos2(end, area.bottom()));
                        let color = empire_color(&g.empires()[&owner])
                            .gamma_multiply(if outposts_only { 0.65 * pulse } else { pulse });
                        a.text.small.paint(
                            &p.with_clip_rect(slice.intersect(p.clip_rect())),
                            area,
                            &name,
                            height,
                            color,
                        );
                        start = end;
                    }
                }
            }
            if cursor.is_some_and(|pos| pos.distance(at) < (diameter * 0.55).max(15.)) {
                hit_star = Some(s.id);
            }
        }
        let mut hit_fleets = Vec::new();
        let mut stacks: BTreeMap<StarId, Vec<FleetId>> = BTreeMap::new();
        let mut hit_stack = None;
        let glyph_scale = (rect.height() / 820.).max(0.8) * self.zoom.sqrt().min(1.7);
        let draw_eta = |at: Pos2, to: Pos2, eta: u32, color| {
            let height = (10. * glyph_scale).max(10.);
            let area = Rect::from_center_size(at.lerp(to, 0.5), vec2(4. * height, height));
            a.text.body.paint(&p, area, &eta.to_string(), height, color);
        };
        let mut slots = BTreeMap::<StarId, u32>::new();
        for f in g.fleets().values() {
            if g.detected_ships(c, human.id, f).is_empty() {
                continue;
            }
            let mut at = project(f.position);
            let color = empire_color(&g.empires()[&f.owner]);
            match f.location {
                FleetLocation::Orbiting(id) => {
                    let slot = slots.entry(id).or_default();
                    if *slot >= 5 {
                        stacks.entry(id).or_default().push(f.id);
                        continue;
                    }
                    at += if *slot == 0 {
                        vec2(20., -12.)
                    } else {
                        vec2(-20., -12. + 22. * (*slot - 1) as f32)
                    } * glyph_scale;
                    *slot += 1;
                }
                FleetLocation::InTransit { destination, .. } => {
                    // Clear the star at departure; keep the marker tied to the fleet in deep space.
                    if let Some(star) = g
                        .stars()
                        .values()
                        .find(|s| project(s.position).distance(at) < 20. * glyph_scale)
                    {
                        let delta = at - project(star.position);
                        let side = if delta.length() > 1. {
                            delta.normalized()
                        } else {
                            (project(g.stars()[&destination].position) - at).normalized()
                        };
                        at = project(star.position) + side * 24. * glyph_scale;
                    }
                    if self.fleet == Some(f.id) || g.known_route(c, human.id, f).is_some() {
                        let dest = project(g.stars()[&destination].position);
                        p.extend(Shape::dashed_line(
                            &[at, dest],
                            Stroke::new(1_f32, color),
                            5.,
                            5.,
                        ));
                        if let Some(eta) = g.observed_eta(c, human.id, f, destination) {
                            draw_eta(at, dest, eta, color);
                        }
                    }
                }
            }
            let zoom = self.zoom.log(1.5).round().clamp(0., 3.) as usize;
            let icon = a.fleet_marker(g.empires()[&f.owner].color_rgb, zoom);
            let unit = rect.height() / 420.;
            let marker = Rect::from_center_size(at, icon.size_vec2() * unit);
            p.image(icon.id(), marker, UV, Color32::WHITE);
            if f.owner == human.id && g.fleet_ready_for_course(c, f) {
                let light = Rect::from_center_size(
                    marker.center_bottom() - vec2(0., unit * 0.5),
                    vec2(4. * unit, unit),
                );
                p.rect_filled(light, 0., Color32::from_rgb(217, 234, 239));
            }
            if cursor.is_some_and(|pos| marker.contains(pos)) {
                hit_fleets.push(f.id);
            }
        }
        let mut monster_hint = None;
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
            let Some(image) = a
                .monster_marker(&force.kind, zoom)
                .or_else(|| a.monster_hulls.get(&force.picture).and_then(|v| v.first()))
            else {
                continue;
            };
            let unit = rect.height() / 420.;
            let size = image.size_vec2() * unit;
            let marker = if force.eta == 0 {
                let Some(radius) = star_radii.get(&force.star) else {
                    continue;
                };
                let slot = slots.entry(force.star).or_default();
                let adjust = 1. - zoom as f32;
                let offset = if *slot == 0 {
                    vec2(*radius + adjust * unit, -*radius + (adjust - 1.) * unit)
                } else {
                    vec2(
                        -*radius + (1. - adjust) * unit,
                        -*radius + (adjust - 2. + (11. - zoom as f32) * (*slot as f32)) * unit,
                    )
                };
                *slot += 1;
                Rect::from_min_size(to + offset - vec2(size.x / 2., 0.), size)
            } else {
                Rect::from_center_size(at, size)
            };
            p.image(image.id(), marker, UV, Color32::WHITE);
            if force.eta > 0 {
                p.line_segment([at, to], Stroke::new(1_f32, AMBER));
                draw_eta(at, to, force.eta, AMBER);
            }
            if cursor.is_some_and(|pos| marker.contains(pos)) {
                monster_hint = Some(&force.name);
            }
        }
        for (&star, ids) in &stacks {
            let point = project(g.stars()[&star].position) + vec2(79., -16.) * glyph_scale;
            let badge = Rect::from_center_size(point, vec2(35., 20.));
            p.rect_filled(badge, 0., Color32::from_rgb(20, 29, 38));
            a.text.small.paint_plain(
                &p,
                badge,
                &format!("+{}", ids.len()),
                12.,
                Color32::WHITE,
                Align::Center,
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
                                    "{} fleet / {} visible ships",
                                    g.combatant_name(f.owner),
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
        let fleet_target = cycle_id(&hit_fleets, self.fleet, true);
        let mut course = None;
        if let (Some(f), Some(star)) = (friendly, hit_star)
            && fleet_target.is_none()
        {
            let result = g.selected_course(c, human.id, f.id, &self.selected_ships, star);
            self.route_hint = result.as_ref().err().map(ToString::to_string);
            if let Ok(eta) = result.as_ref()
                && *eta > 0
            {
                draw_eta(
                    project(f.position),
                    project(g.stars()[&star].position),
                    *eta,
                    Color32::LIGHT_GREEN,
                );
            }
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
            course = Some(result);
        }
        // The canvas owns map clicks. Reuse its hit result so a tooltip cannot
        // intercept a course order or describe the star underneath a fleet.
        let hint = if let Some(id) = fleet_target {
            let fleet = &g.fleets()[&id];
            let action = if fleet.owner == human.id && g.fleet_ready_for_course(c, fleet) {
                "The light marks ships ready for orders. Click to choose ships, then click a destination star."
            } else {
                "Click to inspect the visible ships."
            };
            Some((
                Id::new(("fleet", id)),
                format!("{} fleet. {action}", g.combatant_name(fleet.owner)),
            ))
        } else if let (Some(star), Some(result)) = (hit_star, course) {
            let name = g
                .star_name(c, human.id, star)
                .unwrap_or("Unexplored system");
            let action = match (result, selected_range) {
                (Ok(0), _) => "Click to keep the selected ships in orbit here.".into(),
                (Ok(eta), _) => format!(
                    "Click to set course for the selected ships. Arrival in {eta} {}.",
                    if eta == 1 { "turn" } else { "turns" }
                ),
                (Err(CommandError::OutOfRange), Some(range)) if range.is_finite() => {
                    format!(
                        "Beyond supply range. Selected ships have a fuel range of {range} parsecs."
                    )
                }
                (Err(e), _) => e.to_string(),
            };
            Some((Id::new(("course", star)), format!("{name}. {action}")))
        } else if let Some(star) = hit_stack {
            Some((
                Id::new(("stack", star)),
                "Click to list fleets in this system.".into(),
            ))
        } else if let Some(name) = monster_hint {
            Some((Id::new(("monster", name)), name.clone()))
        } else {
            hit_star.map(|star| {
                let name = g
                    .star_name(c, human.id, star)
                    .unwrap_or("Unexplored system");
                let action = if g.stars()[&star].class == StarClass::BlackHole {
                    "Black hole. Ships cannot enter this system."
                } else if g.charted(human.id, star) {
                    "Click to inspect the system and its worlds."
                } else {
                    "Select a scout in your fleet and click this star to explore it."
                };
                (Id::new(("system", star)), format!("{name}. {action}"))
            })
        };
        if let Some((id, text)) = hint
            && r.hovered()
        {
            let mut target = r.clone();
            target.id = r.id.with(id);
            target.on_hover_ui_at_pointer(|ui| crate::hints::show(ui, text));
        }
        if r.clicked() && pointer_on_map {
            if let Some(id) = fleet_target {
                self.open_fleet(id, None);
            } else if let (Some(f), Some(star)) = (friendly, hit_star) {
                *cmd = Some(PlayerCommand::MoveShips {
                    fleet: f.id,
                    ships: self.selected_ships.clone(),
                    destination: star,
                });
            } else if let Some(star) = hit_stack {
                self.fleet_list = Some(star);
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
            if hit_star.is_some() || !hit_fleets.is_empty() || hit_stack.is_some() {
                cue = Some(41);
            }
        }
        if r.secondary_clicked() && pointer_on_map && !self.selected_ships.is_empty() {
            self.selected_ships.clear();
            cue = Some(40);
        }

        if hit_star.is_some() || !hit_fleets.is_empty() {
            r.on_hover_cursor(CursorIcon::PointingHand);
        }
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
