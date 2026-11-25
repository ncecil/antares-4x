//! Empire Fleet Operations. Its grid selection is independent of the galaxy popup.
use crate::{art::*, management::*, prospects};
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeSet;

pub struct Roster {
    pub group: Option<FleetId>,
    pub leaders: bool,
    pub filters: [bool; 2],
    selected: BTreeSet<ShipId>,
    scanned: Option<ShipId>,
    first: usize,
    drag: Option<bool>,
    relocation: bool,
    source: Option<ColonyId>,
    pending: Option<(PlayerCommand, Vec<String>)>,
    message: Option<String>,
    inspect: Option<(ShipId, String)>,
}
impl Default for Roster {
    fn default() -> Self {
        Self {
            group: None,
            leaders: false,
            filters: [true, true],
            selected: BTreeSet::new(),
            scanned: None,
            first: 0,
            drag: None,
            relocation: false,
            source: None,
            pending: None,
            message: None,
            inspect: None,
        }
    }
}
impl Roster {
    pub fn completed(&mut self, order: &PlayerCommand, error: Option<String>) {
        if let Some(error) = error {
            self.message = Some(error);
            return;
        }
        match order {
            PlayerCommand::Relocate { target, .. } => {
                self.relocation = false;
                self.source = None;
                if target.is_none() {
                    self.message = Some("Standing relocation order cleared.".into());
                }
            }
            PlayerCommand::ScrapShips { .. } | PlayerCommand::MoveShips { .. } => {
                self.selected.clear()
            }
            _ => {}
        }
    }
    fn select(&mut self, fleet: FleetId) {
        if self.group != Some(fleet) {
            self.selected.clear();
            self.scanned = None;
            self.first = 0;
        }
        self.group = Some(fleet);
    }
    fn route(
        &mut self,
        star: StarId,
        g: &GameState,
        c: &ContentRegistry,
        cmd: &mut Option<PlayerCommand>,
    ) {
        let owner = g.player_empire();
        if self.relocation {
            if let Some(source) = self.source {
                let home = g.colonies()[&source].star_id;
                if !g.charted(owner, star) {
                    self.message = Some("Select a surveyed destination.".into());
                    return;
                }
                let target = (home != star).then_some(star);
                let order = PlayerCommand::Relocate {
                    colony: source,
                    target,
                };
                if target.is_some()
                    && let Some(m) = g.guarded_by(star)
                    && g.charted(owner, star)
                {
                    self.pending = Some((
                        order,
                        vec![
                            format!("Relocate future construction to {}?", g.stars()[&star].name),
                            format!("Guarded by {}", m.name),
                        ],
                    ));
                } else {
                    *cmd = Some(order);
                }
            } else if let Some(col) = g
                .colonies()
                .values()
                .find(|col| col.owner == owner && !col.outpost && col.star_id == star)
            {
                self.source = Some(col.id);
            } else {
                self.message = Some("Choose an owned colony system as the source.".into());
            }
        } else if let Some(id) = self.group
            && !self.selected.is_empty()
        {
            match g.selected_course(c, owner, id, &self.selected, star) {
                Ok(eta) => {
                    self.pending = Some((
                        PlayerCommand::MoveShips {
                            fleet: id,
                            ships: self.selected.clone(),
                            destination: star,
                        },
                        vec![
                            format!(
                                "Issue orders to {} {}?",
                                self.selected.len(),
                                if self.selected.len() == 1 {
                                    "ship"
                                } else {
                                    "ships"
                                }
                            ),
                            g.star_name(c, owner, star)
                                .unwrap_or("Unexplored system")
                                .to_owned(),
                            match eta {
                                0 => "Hold here".into(),
                                1 => "Arrival in 1 turn".into(),
                                n => format!("Arrival in {n} turns"),
                            },
                        ],
                    ))
                }
                Err(e) => self.message = Some(e.to_string()),
            }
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
        let owner = g.player_empire();
        let child = self.pending.is_some() || self.message.is_some() || self.inspect.is_some();
        let mut close = false;
        let mut cancel_mode = false;
        let modal = page_modal("empire fleet operations")
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = page(ui, a, PanelArt::FleetOperations);
                if child {
                    ui.disable();
                }
                let controls = |ui: &mut Ui, idx: usize, x, y, title, selected, enabled| {
                    let hit = field(
                        ui,
                        p,
                        [x, y],
                        &a.roster_keys[idx - 2],
                        title,
                        selected,
                        enabled,
                    );
                    if !enabled
                        && let Some(dim) = match idx {
                            6 => Some(0),
                            7 => Some(1),
                            8 => Some(2),
                            11 => Some(3),
                            _ => None,
                        }
                    {
                        picture(ui, &a.roster_marks[dim], hit.rect);
                    }
                    hit.clicked()
                };
                let groups: Vec<_> = g
                    .fleets()
                    .values()
                    .filter(|f| !g.detected_ships(c, owner, f).is_empty())
                    .collect();
                if !groups.iter().any(|f| Some(f.id) == self.group) {
                    self.group = None;
                    if let Some(f) = groups.iter().find(|f| f.owner == owner).or(groups.first()) {
                        self.select(f.id);
                    }
                }
                let group = self.group.and_then(|id| g.fleets().get(&id));
                let own = group.is_some_and(|f| f.owner == owner);
                let peers: Vec<_> = groups
                    .iter()
                    .filter(|f| (f.owner == owner) == own)
                    .collect();
                let previous =
                    controls(ui, 3, 19., 249., "Previous fleet", false, !peers.is_empty())
                        || !child && ui.input(|i| i.key_pressed(Key::F1));
                let next = controls(ui, 4, 283., 249., "Next fleet", false, !peers.is_empty())
                    || !child && ui.input(|i| i.key_pressed(Key::F2));
                if (next || previous) && !peers.is_empty() {
                    let i = peers
                        .iter()
                        .position(|f| Some(f.id) == self.group)
                        .unwrap_or(0);
                    let n = if next {
                        (i + 1) % peers.len()
                    } else {
                        (i + peers.len() - 1) % peers.len()
                    };
                    self.select(peers[n].id);
                    self.relocation = false;
                    self.source = None;
                }
                let group = self.group.and_then(|id| g.fleets().get(&id));
                for (i, (x, title)) in [(425., "Support"), (487., "Combat")]
                    .into_iter()
                    .enumerate()
                {
                    if controls(ui, 9 + i, x, 435., title, self.filters[i], group.is_some()) {
                        self.filters[i] = !self.filters[i];
                        self.first = 0;
                    }
                }
                let shown = |f: &Fleet| -> Vec<ShipId> {
                    g.detected_ships(c, owner, f)
                        .into_iter()
                        .filter(|id| {
                            let ship = &g.ships()[id];
                            let h = &c.hulls()[&ship.hull_id];
                            let support =
                                h.can_colonize || h.landing_troops > 0 || h.hull_class == "Outpost";
                            self.filters[usize::from(!support)]
                        })
                        .collect()
                };
                let mut members = group.map(shown).unwrap_or_default();
                if members.is_empty()
                    && self.filters.iter().any(|on| *on)
                    && let Some(f) = peers.iter().find(|f| !shown(f).is_empty())
                {
                    members = shown(f);
                    self.select(f.id);
                }
                self.selected.retain(|id| members.contains(id));
                let group = self.group.and_then(|id| g.fleets().get(&id));
                let own = group.is_some_and(|f| f.owner == owner);
                let rows = members.len().div_ceil(4);
                if controls(ui, 2, 606., 59., "Scroll up", false, self.first > 0) {
                    self.first = self.first.saturating_sub(1);
                }
                if controls(
                    ui,
                    5,
                    605.,
                    325.,
                    "Scroll down",
                    false,
                    self.first + 5 < rows,
                ) {
                    self.first += 1;
                }
                if !child {
                    track(ui, p.area(607., 86., 10., 234.), rows, 5, &mut self.first);
                }
                let map = p.area(17., 53., 303., 179.);
                let active = group.and_then(|f| match f.location {
                    FleetLocation::Orbiting(at) => Some(at),
                    _ => None,
                });
                let target = stars(
                    ui,
                    g,
                    c,
                    map,
                    self.source.map(|id| g.colonies()[&id].star_id).or(active),
                );
                let ordering = self.relocation || !self.selected.is_empty();
                for f in &groups {
                    let pos = star_pos(g, map, f.position);
                    let rect = Rect::from_center_size(pos + vec2(3., -4.), vec2(15., 13.));
                    let rgb = g.empires()[&f.owner].color_rgb;
                    ui.painter()
                        .image(a.fleet_icon(rgb), rect, UV, Color32::WHITE);
                    if !ordering && plate(ui, rect, ("fleet", f.id), "Select fleet").clicked() {
                        self.select(f.id);
                    }
                }
                if let Some(star) = target {
                    if ordering {
                        self.route(star, g, c, cmd);
                    } else if let Some(f) = groups
                        .iter()
                        .find(|f| f.location == FleetLocation::Orbiting(star))
                    {
                        self.select(f.id);
                    }
                }
                let head = if self.relocation {
                    self.source.map_or_else(
                        || "Choose a source colony".to_string(),
                        |id| format!("{} · choose destination", g.colonies()[&id].name),
                    )
                } else if let Some(f) = group {
                    let where_at = match f.location {
                        FleetLocation::Orbiting(star) => g
                            .star_name(c, owner, star)
                            .unwrap_or("Unexplored orbit")
                            .to_owned(),
                        _ => g.known_route(c, owner, f).map_or_else(
                            || "In transit".into(),
                            |at| {
                                format!(
                                    "To {} · {}t",
                                    g.star_name(c, owner, at).unwrap_or("unexplored"),
                                    g.observed_eta(c, owner, f, at).unwrap_or(0)
                                )
                            },
                        ),
                    };
                    let government =
                        if own || g.empires()[&owner].visible_empires.contains(&f.owner) {
                            g.empires()[&f.owner].name.as_str()
                        } else {
                            "Unknown fleet"
                        };
                    format!("{government} · {where_at}")
                } else {
                    "No fleets visible".into()
                };
                label(
                    ui,
                    a,
                    p.area(57., 246., 224., 22.),
                    head,
                    p.rect.height() * 0.032,
                    AMBER,
                );
                if !ui.input(|i| i.pointer.primary_down()) {
                    self.drag = None;
                }
                for (i, id) in members.iter().skip(self.first * 4).take(20).enumerate() {
                    let ship = &g.ships()[id];
                    let hull = &c.hulls()[&ship.hull_id];
                    let x = 347. + 62. * (i % 4) as f32;
                    let y = 53. + 60. * (i / 4) as f32;
                    let cell = p.area(x, y, 57., 57.);
                    let hit = ui.interact(
                        cell,
                        ui.id().with(("roster ship", id)),
                        Sense::click_and_drag(),
                    );
                    let owner_color = Art::livery(g.empires()[&ship.owner].color_rgb);
                    let builder = ship
                        .builder
                        .and_then(|e| g.empires().get(&e))
                        .map_or(owner_color, |e| Art::livery(e.color_rgb));
                    let tex = a.ship_variant(
                        hull,
                        builder,
                        owner_color,
                        ship.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
                    );
                    if hit.hovered() || hit.has_focus() {
                        self.scanned = Some(*id);
                        picture(ui, &a.roster_marks[5], cell);
                    }
                    if self.selected.contains(id) {
                        picture(ui, &a.roster_marks[4], cell);
                    }
                    fitted(ui, tex, cell.shrink(cell.height() * 0.12));
                    if own && (ship.structure_damage > 0 || ship.armor_damage > 0) {
                        if let Some(fit) = &ship.fitted {
                            for (j, (damage, max, color)) in [
                                (ship.armor_damage, fit.quote.plating, AMBER),
                                (
                                    ship.structure_damage,
                                    fit.quote.structure,
                                    Color32::LIGHT_RED,
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let remaining =
                                    1. - (damage as f32 / max.max(1) as f32).clamp(0., 1.);
                                ui.painter().rect_filled(
                                    p.area(x + 2., y + 51. + 3. * j as f32, 53., 2.),
                                    0.,
                                    Color32::DARK_GRAY,
                                );
                                ui.painter().rect_filled(
                                    p.area(x + 2., y + 51. + 3. * j as f32, 53. * remaining, 2.),
                                    0.,
                                    color,
                                );
                            }
                        } else {
                            label(
                                ui,
                                a,
                                p.area(x, y + 44., 57., 11.),
                                "Damaged",
                                cell.height() * 0.16,
                                AMBER,
                            );
                        }
                    }
                    let accessible = if own {
                        ship.name.as_str()
                    } else {
                        hull.name.as_str()
                    };
                    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, own, accessible));
                    if own && !self.relocation {
                        if hit.secondary_clicked() {
                            self.inspect = Some((*id, ship.name.clone()));
                        }
                        if hit.clicked() || hit.drag_started() {
                            let on = !self.selected.contains(id);
                            if on {
                                self.selected.insert(*id);
                            } else {
                                self.selected.remove(id);
                            }
                            self.drag = hit.drag_started().then_some(on);
                        }
                        if hit.contains_pointer()
                            && let Some(on) = self.drag
                        {
                            if on {
                                self.selected.insert(*id);
                            } else {
                                self.selected.remove(id);
                            }
                        }
                    }
                    hit.on_hover_text(accessible);
                }
                let scanned = self.scanned.filter(|id| members.contains(id));
                if let Some(id) = scanned {
                    let ship = &g.ships()[&id];
                    let hull = &c.hulls()[&ship.hull_id];
                    let ink = Color32::from_rgb(180, 199, 214);
                    let line = |x, y, width, h, text: &str| {
                        let rect = p.area(x, y, width, h);
                        a.fonts[2].paint_aligned(
                            ui.painter(),
                            rect,
                            text,
                            rect.height() * 0.9,
                            ink,
                            Align::Min,
                        );
                    };
                    if !own {
                        line(18., 287., 285., 18., &hull.name);
                    } else if let Some(fit) = &ship.fitted {
                        let rules = &c.equipment.strength;
                        let rank = (rules
                            .crew_thresholds
                            .partition_point(|n| ship.crew_experience >= *n)
                            + usize::from(g.empires()[&ship.owner].race(c).warlord))
                        .min(4);
                        let bonus = rules.crew_attack[rank];
                        let (attack, defense) = g.ship_officer_bonus(c, ship.id);
                        let labels = &a.system_labels;
                        let tech = |id: &str| crate::designer::tech_name(c, id).replace('_', " ");
                        line(18., 287., 285., 18., &ship.name);
                        line(
                            18.,
                            307.,
                            285.,
                            14.,
                            &format!("{} ({} EP)", labels[138 + rank], ship.crew_experience),
                        );
                        line(18., 324., 285., 14., &tech(&fit.quote.shield));
                        line(
                            18.,
                            341.,
                            145.,
                            14.,
                            &format!(
                                "{} {:+}",
                                labels[153],
                                fit.quote.attack + bonus + ship.captain_attack + attack
                            ),
                        );
                        line(
                            173.,
                            341.,
                            135.,
                            14.,
                            &format!("{} {:+}", labels[154], fit.quote.defense + bonus + defense),
                        );
                        if let Some(f) = group
                            && let FleetLocation::InTransit { destination, .. } = f.location
                        {
                            let text = g.star_name(c, owner, destination).map_or_else(
                                || labels[156].clone(),
                                |s| labels[155].replace("%s", s),
                            );
                            line(18., 358., 293., 14., &text);
                        }
                        line(18., 378., 145., 14., &labels[157]);
                        line(173., 378., 140., 14., &labels[158]);
                        let mut weapons = Vec::new();
                        for bank in &fit.fit.banks {
                            let arc = match bank.arc {
                                FiringArc::Forward | FiringArc::ForwardExtended => &labels[149],
                                FiringArc::Right => &labels[150],
                                FiringArc::Aft | FiringArc::AftExtended => &labels[151],
                                FiringArc::Left => &labels[152],
                                FiringArc::All => "360°",
                            };
                            weapons.push(format!("{} {} ({arc})", bank.count, tech(&bank.weapon)));
                        }
                        let specials = fit.fit.specials.iter().map(|id| tech(id)).collect();
                        for (x, items) in [(23., weapons), (178., specials)] {
                            if items.is_empty() {
                                line(x, 394., 139., 12., &labels[159]);
                            }
                            let step = (70. / items.len().max(1) as f32).min(13.);
                            for (i, text) in items.iter().enumerate() {
                                line(x, 394. + step * i as f32, 139., step, text);
                            }
                        }
                    } else {
                        let entry = if hull.can_colonize {
                            Some(41)
                        } else if hull.landing_troops > 0 {
                            Some(189)
                        } else if hull.hull_class == "Outpost" {
                            Some(109)
                        } else {
                            None
                        };
                        let body = entry
                            .and_then(|i| a.help_topics.get(i))
                            .unwrap_or(&hull.name);
                        let lines = a.fonts[2]
                            .wrap(body, 15., 293.)
                            .unwrap_or_else(|| vec![body.clone()]);
                        for (i, text) in lines.iter().take(10).enumerate() {
                            line(18., 292. + 16. * i as f32, 293., 16., text);
                        }
                    }
                }
                if let Some(star) = active
                    && let Some(col) = g
                        .colonies()
                        .values()
                        .find(|col| col.owner == owner && col.star_id == star)
                    && let Some(at) = col.relocation
                {
                    label(
                        ui,
                        a,
                        p.area(19., 402., 300., 22.),
                        format!("Shipyard route to {}", g.stars()[&at].name),
                        p.rect.height() * 0.03,
                        AMBER,
                    );
                }
                let reservations = g
                    .colonies()
                    .values()
                    .filter(|col| col.owner == owner)
                    .flat_map(|col| {
                        col.build_queue.iter().filter_map(move |item| match item {
                            BuildItem::Reserved(r) => Some(format!(
                                "{} · {} #{} · {} PP",
                                col.name, r.name, r.ship.0, r.price
                            )),
                            _ => None,
                        })
                    })
                    .collect::<Vec<_>>();
                if !reservations.is_empty() {
                    let r = p.area(19., 432., 300., 27.);
                    label(
                        ui,
                        a,
                        r,
                        format!("{} shipyard reservations", reservations.len()),
                        r.height() * 0.55,
                        AMBER,
                    );
                    if plate(ui, r, "shipyard reservations", "Inspect reservations").clicked() {
                        self.message = Some(reservations.join("\n"));
                    }
                }
                if controls(
                    ui,
                    6,
                    348.,
                    380.,
                    "All",
                    false,
                    own && !members.is_empty() && !self.relocation,
                ) {
                    if self.selected.len() == members.len() {
                        self.selected.clear();
                    } else {
                        self.selected = members.iter().copied().collect();
                    }
                }
                if controls(ui, 7, 441., 380., "Relocate", self.relocation, true) {
                    self.relocation = !self.relocation;
                    self.source = None;
                    self.selected.clear();
                }
                if controls(
                    ui,
                    8,
                    549.,
                    380.,
                    "Scrap",
                    false,
                    own && !self.selected.is_empty() && !self.relocation,
                ) {
                    match g.scrap_offer(c, owner, &self.selected) {
                        Ok(offer) => {
                            let names = offer
                                .ships
                                .iter()
                                .map(|id| g.ships()[id].name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ");
                            let lines = vec![
                                format!(
                                    "Scrap {} {}?",
                                    offer.ships.len(),
                                    if offer.ships.len() == 1 {
                                        "ship"
                                    } else {
                                        "ships"
                                    }
                                ),
                                names,
                                format!(
                                    "Refund {} BC · release {} command",
                                    offer.refund, offer.command
                                ),
                            ];
                            self.pending =
                                Some((PlayerCommand::ScrapShips { quote: offer }, lines));
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
                if controls(ui, 11, 342., 430., "Leaders", false, own) {
                    self.leaders = true;
                }
                close = controls(ui, 12, 556., 430., "Return", false, true);
                if !child
                    && self.relocation
                    && (close
                        || ui
                            .input(|i| i.key_pressed(Key::Escape) || i.pointer.secondary_clicked()))
                {
                    self.relocation = false;
                    self.source = None;
                    cancel_mode = true;
                    close = false;
                }
            });
        if let Some((id, name)) = &mut self.inspect {
            let ship = &g.ships()[id];
            let m = frame_dialog(ctx, a, "roster detail", vec2(540., 375.), |ui, p| {
                let rect = p.area(38., 31., 237., 110.);
                let mut content = ui.new_child(UiBuilder::new().max_rect(rect));
                content.set_clip_rect(rect);
                ScrollArea::vertical().show(&mut content, |ui| prospects::detail(ui, c, ship));
                let edit = p.area(39., 148., 235., 20.);
                ui.scope_builder(UiBuilder::new().max_rect(edit), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Ship name");
                        ui.text_edit_singleline(name);
                    })
                });
                let save = metal_action(
                    ui,
                    a,
                    p.area(65., 184., 71., 26.),
                    "Accept",
                    !name.trim().is_empty(),
                )
                .clicked();
                let cancel =
                    metal_action(ui, a, p.area(177., 184., 71., 26.), "Cancel", true).clicked();
                if save && name.trim() != ship.name {
                    *cmd = Some(PlayerCommand::RenameShip {
                        ship: *id,
                        name: name.clone(),
                    });
                }
                save || cancel
            });
            if m.inner || m.should_close() {
                self.inspect = None;
            }
        } else if let Some((order, lines)) = &self.pending {
            let (answer, dismiss) = crate::accounts::quote(ctx, a, lines, true);
            if answer == Some(true) {
                *cmd = Some(order.clone());
            } else if answer == Some(false) && matches!(order, PlayerCommand::ScrapShips { .. }) {
                self.message = Some("Scrap canceled. The selected ships remain in service.".into());
            }
            if answer.is_some() || dismiss {
                self.pending = None;
            }
        } else if let Some(message) = &self.message {
            if notice(ctx, a, "fleet notice", "Fleet Operations", message) {
                self.message = None;
            }
        } else if !child && !cancel_mode && (close || modal.should_close()) {
            return false;
        }
        true
    }
}
