use super::{art::*, designer::tech_name, management::*};
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Prospects {
    pub target: Option<PlanetId>,
    pub sort: usize,
    pub filters: [bool; 5],
    first: usize,
    initialized: bool,
    questions: std::collections::VecDeque<Vec<String>>,
    kind: Option<bool>,
    pending: Option<(PlayerCommand, Vec<String>)>,
    message: Option<String>,
    incoming: Option<(PlanetId, bool)>,
}
impl Prospects {
    fn rows(&self, g: &GameState, c: &ContentRegistry, range: f32) -> Vec<(Survey, u32)> {
        let actor = g.player_empire();
        let empire = &g.empires()[&actor];
        let race = empire.race(c);
        let mut enemy = BTreeSet::new();
        if self.filters[0] {
            for f in g.fleets().values().filter(|f| f.owner != actor) {
                if let FleetLocation::Orbiting(s) = f.location
                    && !g.detected_ships(c, actor, f).is_empty()
                {
                    enemy.insert(s);
                }
            }
        }
        let surveys: Vec<_> = g
            .planets()
            .keys()
            .filter_map(|id| g.planet_survey(actor, *id))
            .collect();
        for s in &surveys {
            if s.owner.is_some_and(|e| e != actor) {
                enemy.insert(s.planet.star_id);
            }
        }
        let mut rows = Vec::new();
        for s in surveys {
            let p = &s.planet;
            let marker = g.missions().iter().any(|(id, target)| {
                *target == p.id && g.ships().get(id).is_some_and(|ship| ship.owner == actor)
            });
            let colony_upgrade = s.outpost && s.owner == Some(actor) && self.kind == Some(false);
            if !marker
                && ((s.outpost || s.owner == Some(actor)) && !colony_upgrade
                    || p.body != Body::Planet && self.kind != Some(true))
            {
                continue;
            }
            let bad_gravity = p.gravity != race.gravity
                && !(p.gravity == Gravity::Normal && race.gravity == Gravity::High);
            let guarded = g.charted(actor, p.star_id) && g.guarded_by(p.star_id).is_some();
            if self.filters[0] && (enemy.contains(&p.star_id) || guarded)
                || self.filters[1] && bad_gravity
                || self.filters[2] && p.climate.food_per_farmer() == 0
                || self.filters[3] && (p.richness as usize) < 2
                || self.filters[4] && !g.in_range(actor, p.star_id, range)
            {
                continue;
            }
            let cap = p.capacity(race.aquatic, race.tolerant, race.subterranean, p.climate)
                + 5 * u32::from(empire.known_techs.contains("advanced_city_planning"));
            rows.push((s, cap));
        }
        rows.sort_by_key(|(s, cap)| {
            std::cmp::Reverse(match self.sort {
                0 => s.planet.climate.for_species(race.aquatic) as u32,
                1 => s.planet.richness as u32,
                _ => *cap,
            })
        });
        rows
    }
    fn recall(&mut self, g: &GameState, c: &ContentRegistry, ship: ShipId, target: PlanetId) {
        let p = &g.planets()[&target];
        match g.settlement_recall(c, g.player_empire(), ship, target) {
            Ok((_, course)) => {
                let at = match course {
                    FleetLocation::Orbiting(s) => s,
                    FleetLocation::InTransit { destination, .. } => destination,
                };
                self.pending = Some((
                    PlayerCommand::CancelSettlementOrder { ship, target },
                    vec![
                        format!("Undo {}'s order?", g.ships()[&ship].name),
                        g.planet_name(p.id, false),
                        format!("Return to {}", g.stars()[&at].name),
                    ],
                ));
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let actor = g.player_empire();
        let held = self.pending.is_some() || self.message.is_some() || self.incoming.is_some();
        let mut close = false;
        let modal = page_modal("planet prospects")
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = page(ui, a, PanelArt::PlanetSummary);
                if held {
                    ui.disable();
                }
                let vessels: Vec<_> = g
                    .ships()
                    .values()
                    .filter(|s| {
                        s.owner == actor
                            && (s.hull_id == "outpost_ship" || c.hulls()[&s.hull_id].can_colonize)
                            && !g.missions().contains_key(&s.id)
                            && g.fleet_of(s.id).is_some_and(|f| match f.location {
                                FleetLocation::Orbiting(_) => true,
                                FleetLocation::InTransit { origin, .. } => {
                                    !f.returning && f.position == g.stars()[&origin].position
                                }
                            })
                    })
                    .collect();
                let range = c
                    .hulls()
                    .values()
                    .filter(|h| h.can_colonize || h.id == "outpost_ship")
                    .filter_map(|h| g.hull_movement(c, actor, h).ok())
                    .map(|(_, r)| r)
                    .fold(0., f32::max);
                for (i, (x, name)) in [(441., "Climate"), (501., "Minerals"), (567., "Size")]
                    .into_iter()
                    .enumerate()
                {
                    if field(
                        ui,
                        p,
                        [x, 200.],
                        &a.planet_keys[i],
                        name,
                        self.sort == i,
                        true,
                    )
                    .clicked()
                    {
                        self.sort = i;
                        self.first = 0;
                    }
                }
                for (i, (name, k)) in [
                    ("No enemy presence", Key::Num1),
                    ("Normal gravity", Key::Num2),
                    ("Non-hostile environment", Key::Num3),
                    ("Mineral abundance", Key::Num4),
                    ("Planets in range", Key::Num5),
                ]
                .into_iter()
                .enumerate()
                {
                    if field(
                        ui,
                        p,
                        [441., 266. + 23. * i as f32],
                        &a.planet_keys[i + 3],
                        name,
                        self.filters[i],
                        true,
                    )
                    .clicked()
                        || !held && ui.input(|v| v.key_pressed(k))
                    {
                        self.filters[i] = !self.filters[i];
                        self.first = 0;
                    }
                }
                for kind in [false, true] {
                    let i = usize::from(kind);
                    let available = vessels
                        .iter()
                        .any(|s| (s.hull_id == "outpost_ship") == kind);
                    if field(
                        ui,
                        p,
                        [454., 386. + 27. * i as f32],
                        &a.planet_keys[8 + i],
                        if kind {
                            "Send outpost ship"
                        } else {
                            "Send colony ship"
                        },
                        self.kind == Some(kind),
                        available,
                    )
                    .clicked()
                        || available
                            && !held
                            && ui.input(|i| i.key_pressed(if kind { Key::O } else { Key::C }))
                    {
                        self.kind = if self.kind == Some(kind) {
                            None
                        } else {
                            Some(kind)
                        };
                    }
                }
                let rows = self.rows(g, c, range);
                if rows.is_empty() {
                    let area = p.area(22., 39., 385., 42.);
                    a.text.body.paint(
                        ui.painter(),
                        area,
                        "No surveyed prospects match these restrictions",
                        area.height() * 0.34,
                        Color32::LIGHT_BLUE,
                    );
                }
                let max = rows.len().saturating_sub(8);
                if !self.initialized {
                    if let Some(id) = self.target
                        && let Some(index) = rows.iter().position(|(s, _)| s.planet.id == id)
                    {
                        self.first = index.min(max);
                    }
                    self.initialized = true;
                }
                if field(
                    ui,
                    p,
                    [422., 16.],
                    &a.planet_keys[10],
                    "Previous planet",
                    false,
                    self.first > 0,
                )
                .clicked()
                    || !held && ui.input(|i| i.key_pressed(Key::Minus))
                {
                    self.first = self.first.saturating_sub(1);
                }
                if field(
                    ui,
                    p,
                    [421., 448.],
                    &a.planet_keys[11],
                    "Next planet",
                    false,
                    self.first < max,
                )
                .clicked()
                    || !held && ui.input(|i| i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals))
                {
                    self.first = (self.first + 1).min(max);
                }
                if !held {
                    track(
                        ui,
                        p.area(423., 38., 7., 406.),
                        rows.len(),
                        8,
                        &mut self.first,
                    );
                }
                let bases = g.supply_stars(actor);
                for (row, (s, cap)) in rows.iter().skip(self.first).take(8).enumerate() {
                    let body = &s.planet;
                    let y = 35. + 55. * row as f32;
                    let name = g.planet_name(body.id, false);
                    let cell = p.area(17., y, 400., 50.);
                    let hit = plate(ui, cell, body.id, &name);
                    let rgb = if self.target == Some(body.id) {
                        AMBER
                    } else {
                        Color32::LIGHT_BLUE
                    };
                    let row_text = |x, yoff, w, s: String| {
                        label(
                            ui,
                            a,
                            p.area(x, y + yoff, w, 15.),
                            s,
                            cell.height() * 0.24,
                            rgb,
                        )
                    };
                    let texture = match body.body {
                        Body::Planet => {
                            &a.prospect_bodies[body.climate as usize * 5 + body.size as usize]
                        }
                        Body::GasGiant => &a.gas_giant,
                        Body::AsteroidBelt => &a.colony_planets[51],
                    };
                    fitted(ui, texture, p.area(26., y + 1., 65., 28.));
                    row_text(18., 31., 66., name.clone());
                    row_text(106., 8., 66., format!("{:?}", body.climate));
                    row_text(
                        106.,
                        28.,
                        66.,
                        format!("{} food", body.climate.food_per_farmer()),
                    );
                    row_text(177., 12., 84., format!("{:?} G", body.gravity));
                    row_text(
                        265.,
                        8.,
                        90.,
                        super::inspector::mineral_label(body.richness).into(),
                    );
                    row_text(
                        265.,
                        28.,
                        90.,
                        format!("{} production", body.richness.production_per_worker()),
                    );
                    row_text(359., 8., 57., format!("{:?}", body.size));
                    row_text(359., 28., 57., format!("{cap} max"));
                    let pc = bases
                        .iter()
                        .map(|id| {
                            (Vec2::from(g.stars()[id].position)
                                - Vec2::from(g.stars()[&body.star_id].position))
                            .length()
                                / PARSECS_TO_WORLD
                        })
                        .reduce(f32::min)
                        .unwrap_or(0.)
                        .ceil() as u32;
                    let incoming = g
                        .incoming_eta(c, actor, body.star_id)
                        .map_or(String::new(), |t| format!(" · incoming fleet {t}t"));
                    let hint = format!("{name} · {pc} pc · surveyed turn {}{incoming}", s.turn);
                    let nearest = self.kind.and_then(|kind| {
                        vessels
                            .iter()
                            .copied()
                            .filter(|v| {
                                (v.hull_id == "outpost_ship") == kind
                                    && g.expedition_course(c, actor, v.id, body.id, true).is_ok()
                            })
                            .min_by_key(|v| {
                                (
                                    g.settler_eta_turns(c, v.id, body.star_id)
                                        .unwrap_or(u32::MAX),
                                    v.id,
                                )
                            })
                    });
                    let mut marker_click = false;
                    let orders: Vec<_> = g
                        .missions()
                        .iter()
                        .filter(|(id, target)| {
                            **target == body.id
                                && g.ships().get(id).is_some_and(|v| v.owner == actor)
                        })
                        .collect();
                    for outpost in [false, true] {
                        let assigned = orders
                            .iter()
                            .map(|(id, _)| **id)
                            .filter(|id| (g.ships()[id].hull_id == "outpost_ship") == outpost)
                            .collect::<Vec<_>>();
                        let Some(&ship) = assigned.first() else {
                            continue;
                        };
                        let rect = p.area(if outpost { 102. } else { 83. }, y + 30., 17., 19.);
                        let tex = &a.order_markers[Art::livery(g.empires()[&actor].color_rgb)];
                        fitted(ui, tex, rect);
                        let eta = g
                            .fleet_of(ship)
                            .and_then(|f| g.fleet_eta_turns(c, f.id, body.star_id))
                            .unwrap_or(0);
                        let hint = if assigned.len() == 1 {
                            format!("Undo · {} · {eta}t", g.ships()[&ship].name)
                        } else {
                            format!("Review {} incoming ships", assigned.len())
                        };
                        if plate(ui, rect, ("mission marker", body.id, outpost), &hint)
                            .on_hover_text(hint)
                            .clicked()
                        {
                            marker_click = true;
                            if assigned.len() == 1 {
                                self.recall(g, c, ship, body.id);
                            } else {
                                self.incoming = Some((body.id, outpost));
                            }
                        }
                    }
                    let hit = hit.hint(|| {
                        let action = if let Some(ship) = nearest {
                            format!("Click to review sending {} here.", ship.name)
                        } else if let Some(outpost) = self.kind {
                            format!(
                                "No available {} ship can take this order.",
                                if outpost { "outpost" } else { "colony" }
                            )
                        } else {
                            "Click for survey details.".into()
                        };
                        format!("{hint}. {action}")
                    });
                    if hit.hovered() || hit.has_focus() {
                        self.target = Some(body.id);
                    }
                    if !marker_click && (hit.clicked() || hit.secondary_clicked()) {
                        self.target = Some(body.id);
                        if hit.secondary_clicked() || self.kind.is_none() {
                            self.message = Some(hint);
                        } else if let Some(ship) = nearest {
                            let fleet = g.fleet_of(ship.id).unwrap();
                            let eta = g.settler_eta_turns(c, ship.id, body.star_id).unwrap_or(0);
                            let mut questions = std::collections::VecDeque::new();
                            if !orders.is_empty() {
                                questions.push_back(vec![
                                    name.clone(),
                                    "Another settlement ship is assigned.".into(),
                                    "Send another ship?".into(),
                                ]);
                            }
                            if let FleetLocation::InTransit { destination, .. } = fleet.location {
                                questions.push_back(vec![
                                    format!("Redirect {}?", ship.name),
                                    format!(
                                        "Old course to {}",
                                        g.star_name(c, actor, destination).unwrap_or("unexplored")
                                    ),
                                    format!("New course to {name}"),
                                ]);
                            }
                            let guard = g.guarded_by(body.star_id);
                            let order = if let Some(m) = guard {
                                questions.push_back(vec![
                                    format!("{} guards this system", m.name),
                                    format!("Send {} to {name}?", ship.name),
                                ]);
                                PlayerCommand::DispatchGuardedSettler {
                                    ship: ship.id,
                                    target: body.id,
                                }
                            } else {
                                PlayerCommand::DispatchSettler {
                                    ship: ship.id,
                                    target: body.id,
                                }
                            };
                            if questions.is_empty() {
                                questions.push_back(vec![
                                    format!("Send {}?", ship.name),
                                    name.clone(),
                                    format!("{pc} pc from supply · arrival in {eta} turns"),
                                ]);
                            }
                            self.pending = Some((order, questions.pop_front().unwrap()));
                            self.questions = questions;
                        } else {
                            self.message = Some(
                                "No available vessel of this type can settle the selected world."
                                    .into(),
                            );
                        }
                    }
                }
                let selected = self.target.and_then(|id| g.planet_survey(actor, id));
                let inset = p.area(445., 20., 174., 108.);
                for fleet in g
                    .fleets()
                    .values()
                    .filter(|f| !g.detected_ships(c, actor, f).is_empty())
                {
                    let at = star_pos(g, inset, fleet.position);
                    if let Some(target) = g.known_route(c, actor, fleet) {
                        let to = star_pos(g, inset, g.stars()[&target].position);
                        ui.painter()
                            .line_segment([at, to], Stroke::new(1_f32, Color32::from_gray(84)));
                    }
                    let rgb = g.empires()[&fleet.owner].color_rgb;
                    ui.painter().image(
                        a.fleet_icon(rgb),
                        Rect::from_center_size(at, vec2(8., 7.)),
                        UV,
                        Color32::WHITE,
                    );
                }
                if let Some(star) = stars(
                    ui,
                    g,
                    c,
                    p.area(445., 20., 174., 108.),
                    selected.as_ref().map(|s| s.planet.star_id),
                ) {
                    if let Some(n) = rows.iter().position(|(s, _)| s.planet.star_id == star) {
                        self.first = n.min(max);
                        self.target = Some(rows[n].0.planet.id);
                    } else {
                        self.message = Some(
                            g.star_name(c, actor, star)
                                .unwrap_or("Unexplored system")
                                .into(),
                        );
                    }
                }
                if let Some(s) = selected {
                    label(
                        ui,
                        a,
                        p.area(444., 139., 180., 24.),
                        g.planet_name(s.planet.id, false),
                        p.rect.height() * 0.027,
                        AMBER,
                    );
                }
                close = field(
                    ui,
                    p,
                    [454., 440.],
                    &a.planet_keys[13],
                    "Return",
                    false,
                    true,
                )
                .clicked();
            });
        if let Some((order, lines)) = &self.pending {
            let (answer, escape) = super::accounts::quote(ctx, a, lines, true);
            if answer == Some(true) {
                if let Some(next) = self.questions.pop_front() {
                    self.pending = Some((order.clone(), next));
                    return true;
                }
                *cmd = Some(order.clone());
            }
            if escape || answer.is_some() {
                self.pending = None;
                self.questions.clear();
            }
        } else if let Some((planet, outpost)) = self.incoming {
            let modal = frame_dialog(
                ctx,
                a,
                "incoming settlement orders",
                vec2(450., 310.),
                |ui, p| {
                    let rect = p.area(38., 37., 237., 124.);
                    let mut panel = ui.new_child(UiBuilder::new().max_rect(rect));
                    panel.set_clip_rect(rect);
                    ScrollArea::vertical().show(&mut panel, |ui| {
                        for (id, target) in g.missions() {
                            let ship = &g.ships()[id];
                            if *target == planet
                                && ship.owner == actor
                                && (ship.hull_id == "outpost_ship") == outpost
                                && action_key(ui, a, &ship.name, true).clicked()
                            {
                                self.recall(g, c, *id, planet);
                                self.incoming = None;
                            }
                        }
                    });
                    metal_action(ui, a, p.area(117., 184., 78., 26.), "Return", true).clicked()
                },
            );
            if modal.inner || modal.should_close() {
                self.incoming = None;
            }
        } else if let Some(message) = &self.message {
            if notice(ctx, a, "planet survey notice", "Planet survey", message) {
                self.message = None;
            }
        } else if !held && (close || modal.should_close()) {
            return false;
        }
        true
    }
}
pub fn ship_detail(ui: &mut Ui, a: &Art, g: &GameState, c: &ContentRegistry, ship: &Ship) {
    let bright = Color32::from_rgb(172, 208, 231);
    let font = &a.text.body;
    let h = ui.text_style_height(&TextStyle::Body).max(14.);
    let hull = c.hulls().get(&ship.hull_id);
    let width = ui.available_width();
    let (header, _) = ui.allocate_exact_size(vec2(width, h * 3.6), Sense::hover());
    let portrait = Rect::from_min_size(header.min, vec2(h * 4.8, header.height()));
    ui.painter()
        .rect_filled(portrait, 0., Color32::from_rgb(11, 18, 29));
    ui.painter().rect_stroke(
        portrait,
        0.,
        Stroke::new(1_f32, Color32::from_rgb(74, 95, 108)),
        StrokeKind::Inside,
    );
    if let Some(hull) = hull {
        let owner = g
            .empires()
            .get(&ship.owner)
            .map_or(4, |e| Art::livery(e.color_rgb));
        let builder = ship
            .builder
            .and_then(|id| g.empires().get(&id))
            .map_or(owner, |e| Art::livery(e.color_rgb));
        let variant = ship.fitted.as_ref().map_or(0, |f| f.fit.picture_variant);
        fitted(
            ui,
            a.ship_variant(hull, builder, owner, variant),
            portrait.shrink(h * 0.43),
        );
    }
    let mobility = g
        .ship_movement(c, ship.id)
        .ok()
        .map(|(speed, range)| format!("{speed} pc/turn   Range {range} pc"));
    for (i, text) in [
        hull.map(|hull| hull.name.clone()),
        Some(format!("Crew experience {}", ship.crew_experience)),
        mobility,
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(text) = text {
            let row = Rect::from_min_size(
                pos2(
                    portrait.right() + h * 0.9,
                    header.top() + i as f32 * h * 1.2,
                ),
                vec2((width - portrait.width() - h * 0.9).max(1.), h * 1.2),
            );
            font.paint_plain(ui.painter(), row, &text, h, bright, Align::Min);
        }
    }
    let Some(fitted) = &ship.fitted else { return };
    let quote = &fitted.quote;
    let read = |ui: &mut Ui, text: &str, ink| {
        crate::management::read_lines(ui, font, text, h, ink, Align::Min);
    };
    ui.separator();
    ui.columns(2, |columns| {
        for (column, pair) in columns.iter_mut().zip([
            [
                ("Drive", quote.drive.as_str()),
                ("Armor", quote.armor.as_str()),
            ],
            [
                ("Shield", quote.shield.as_str()),
                ("Computer", quote.computer.as_str()),
            ],
        ]) {
            for (label, id) in pair {
                read(column, &format!("{label}  {}", tech_name(c, id)), bright);
            }
        }
    });
    read(
        ui,
        &format!(
            "Space available {}   Beam attack {:+}   Defense {:+}",
            quote.free_space(),
            quote.attack,
            quote.defense
        ),
        bright,
    );
    if !fitted.fit.banks.is_empty() {
        ui.separator();
        read(ui, "Weapons", AMBER);
        for bank in &fitted.fit.banks {
            read(ui, &super::designer::bank_summary(c, bank), bright);
        }
    }
    if !fitted.fit.specials.is_empty() {
        ui.separator();
        read(ui, "Special systems", AMBER);
        for special in &fitted.fit.specials {
            read(ui, tech_name(c, special), bright);
        }
    }
}
