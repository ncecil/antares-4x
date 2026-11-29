use crate::{
    art::Art,
    designer::{Designer, tech_name},
    management::{action_key, choice_menu, switch, utility_dialog},
    prospects::ship_detail,
};
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct FleetOps {
    pub roster: crate::roster::Roster,
    pub yard: Option<ColonyId>,
    bay: Option<crate::refit::Bay>,
    selected: BTreeSet<ShipId>,
    focus: Option<ShipId>,
    revision: Option<DesignId>,
    confirm: Option<PlayerCommand>,
    removal_from_queue: bool,
    designer: Option<Designer>,
    by_name: bool,
    filter: String,
    destination: Option<StarId>,
}

impl FleetOps {
    pub fn at(yard: ColonyId, remove: Option<ShipId>) -> Self {
        Self {
            yard: Some(yard),
            bay: remove.is_none().then(crate::refit::Bay::default),
            removal_from_queue: remove.is_some(),
            confirm: remove.map(|ship| PlayerCommand::RemoveRefit { colony: yard, ship }),
            ..Default::default()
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
        if self.yard.is_none() {
            return self.roster.show(ctx, g, c, a, cmd);
        }
        if let (Some(bay), Some(yard)) = (&mut self.bay, self.yard) {
            let open = bay.show(ctx, g, c, a, yard, cmd);
            if bay.orders {
                self.bay = None;
            }
            return open;
        }
        if let Some(d) = &mut self.designer {
            let done = crate::management::page_modal("yard designer")
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    ui.set_min_size(ctx.screen_rect().size());
                    d.show(
                        ui,
                        c,
                        &g.empires()[&g.player_empire()],
                        a,
                        self.yard.unwrap(),
                        cmd,
                    )
                })
                .inner;
            if done {
                self.designer = None;
            }
            return true;
        }
        if let Some(pending) = &self.confirm {
            let message = match pending {
                PlayerCommand::BeginRefit { quote: q } => {
                    let mut text = format!(
                        "Withdraw {} for refit at {} for {} PP?",
                        g.ships()[&q.ship].name,
                        g.colonies()[&q.colony].name,
                        q.price
                    );
                    if let Some(head) = &q.displaced {
                        text.push_str(&format!(
                            " Replaces {} at the head of the queue.",
                            head.label(c)
                        ));
                    }
                    text
                }
                PlayerCommand::Buy {
                    colony_id,
                    head,
                    price,
                } => format!(
                    "Buy {} at {} for {} BC?",
                    head.label(c),
                    g.colonies()[colony_id].name,
                    price
                ),
                PlayerCommand::ScrapShips { quote: q } => format!(
                    "Scrap {} for {} BC and release {} command?",
                    q.ships
                        .iter()
                        .filter_map(|s| g.ships().get(s))
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    q.refund,
                    q.command
                ),
                PlayerCommand::Relocate {
                    target: Some(star), ..
                } => {
                    format!(
                        "Relocate future construction to {}? Guarded by {}.",
                        g.stars()[star].name,
                        g.guarded_by(*star)
                            .map_or("a guardian", |guard| guard.name.as_str())
                    )
                }
                PlayerCommand::RemoveRefit { colony, ship } => {
                    let name = g.colonies()[colony]
                        .build_queue
                        .iter()
                        .find_map(|i| match i {
                            BuildItem::Reserved(r) if r.ship == *ship => {
                                r.veteran.as_ref().map(|s| s.name.as_str())
                            }
                            _ => None,
                        })
                        .unwrap_or("ship");
                    format!("Removing this order destroys {name} and forfeits any paid work.")
                }
                _ => return false,
            };
            if let Some(yes) =
                crate::management::session_question(ctx, a, "Confirm fleet order", &message)
            {
                let pending = self.confirm.take();
                if yes {
                    *cmd = pending;
                }
            }
            return true;
        }
        if self.removal_from_queue {
            return false;
        }
        let modal = utility_dialog(
            ctx,
            a,
            "fleet operations",
            "Shipyard fleet orders",
            vec2(745., 490.),
            |ui| self.panel(ui, g, c, a, cmd),
        );
        !(modal.inner || modal.should_close())
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let mut return_to_game = false;
        let owner = g.player_empire();
        let e = &g.empires()[&owner];
        ui.horizontal(|ui| {
            if let Ok(s) = g.empire_summary(c, owner) {
                ui.label(format!(
                    "{} BC   ·   {} / {} command",
                    e.treasury, s.command_used, s.command_capacity
                ));
            }
            if action_key(ui, a, "Return to yard", true).clicked() {
                return_to_game = true;
            }
        });
        let contacts: Vec<_> = g
            .fleets()
            .values()
            .filter(|f| f.owner != owner && !g.detected_ships(c, owner, f).is_empty())
            .collect();
        if !contacts.is_empty() {
            ui.collapsing(format!("Sensor contacts ({})", contacts.len()), |ui| {
                ScrollArea::vertical()
                    .id_salt("sensor fleet list")
                    .max_height(105.)
                    .show(ui, |ui| {
                        for f in contacts {
                            let location = match f.location {
                                FleetLocation::Orbiting(s) => {
                                    format!(
                                        "Orbiting {}",
                                        g.star_name(c, owner, s).unwrap_or("unexplored system")
                                    )
                                }
                                FleetLocation::InTransit { .. } => {
                                    g.known_route(c, owner, f).map_or_else(
                                        || "In flight · destination unknown".into(),
                                        |s| {
                                            format!(
                                                "To {} · ETA {}t",
                                                g.star_name(c, owner, s)
                                                    .unwrap_or("unexplored system"),
                                                g.observed_eta(c, owner, f, s).unwrap_or(0)
                                            )
                                        },
                                    )
                                }
                            };
                            ui.label(format!(
                                "{} ships detected · {location}",
                                g.detected_ships(c, owner, f).len()
                            ));
                        }
                    });
            });
        }
        ui.horizontal_wrapped(|ui| {
            let yard = self
                .yard
                .and_then(|id| g.colonies().get(&id))
                .map_or("All fleets", |col| col.name.as_str());
            choice_menu(ui, a, "yard picker", &format!("Shipyard / {yard}"), |ui| {
                if action_key(ui, a, "All fleets", true).clicked() {
                    self.yard = None;
                }
                for col in g.colonies().values().filter(|col| col.owner == owner) {
                    if action_key(ui, a, &col.name, true).clicked() {
                        self.yard = Some(col.id);
                    }
                }
            });
            switch(ui, a, "Sort by name", &mut self.by_name);
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text("Find ship")
                    .desired_width(110.),
            );
        });
        let yard = self.yard.and_then(|id| g.colonies().get(&id));
        let mut ships: Vec<_> = g
            .ships()
            .values()
            .filter(|s| {
                s.owner == owner && s.name.to_lowercase().contains(&self.filter.to_lowercase())
            })
            .collect();
        if self.by_name {
            ships.sort_by_key(|s| (&s.name, s.id));
        }
        ScrollArea::vertical()
            .id_salt("ship roster")
            .max_height(ui.available_height() * 0.40)
            .show(ui, |ui| {
                for s in ships {
                    let f = g.fleet_of(s.id).unwrap();
                    let place = match f.location {
                        FleetLocation::Orbiting(at) => g
                            .star_name(c, owner, at)
                            .unwrap_or("Unexplored system")
                            .into(),
                        FleetLocation::InTransit { destination, .. } => {
                            format!(
                                "To {}",
                                g.star_name(c, owner, destination)
                                    .unwrap_or("unexplored system")
                            )
                        }
                    };
                    ui.horizontal(|ui| {
                        let mut selected = self.selected.contains(&s.id);
                        if switch(ui, a, "", &mut selected)
                            .on_hover_text(format!("Select {}", s.name))
                            .changed()
                        {
                            if selected {
                                self.selected.insert(s.id);
                            } else {
                                self.selected.remove(&s.id);
                            }
                        }
                        let label = format!("{} · {}", s.name, place);
                        let (_, rect) = ui.allocate_space(vec2(ui.available_width(), 25.));
                        let hit = crate::art::plate(ui, rect, s.id, &label);
                        a.text.body.paint_aligned(
                            ui.painter(),
                            rect,
                            &label,
                            18.,
                            if self.focus == Some(s.id) {
                                crate::art::AMBER
                            } else {
                                Color32::WHITE
                            },
                            Align::Min,
                        );
                        if hit.clicked() {
                            self.focus = Some(s.id);
                            self.revision = s
                                .fitted
                                .as_ref()
                                .and_then(|fit| fit.origin.map(|(id, _)| id))
                                .filter(|id| e.library.get(id).is_some_and(|d| !d.retired));
                            if self.yard.is_none()
                                && let FleetLocation::Orbiting(star) = f.location
                            {
                                self.yard = g
                                    .colonies()
                                    .values()
                                    .find(|col| col.owner == owner && col.star_id == star)
                                    .map(|col| col.id);
                            }
                        }
                    });
                }
                for col in g.colonies().values().filter(|w| w.owner == owner) {
                    for i in &col.build_queue {
                        if let BuildItem::Reserved(r) = i {
                            ui.horizontal(|ui| {
                                let width = (ui.available_width() - 120.).max(55.);
                                let (_, cell) = ui.allocate_space(vec2(width, 25.));
                                a.text.body.paint_plain(
                                    ui.painter(),
                                    cell,
                                    &format!("{} · {}", col.name, r.name),
                                    17.,
                                    Color32::WHITE,
                                    Align::Min,
                                );
                                if r.veteran.is_some()
                                    && action_key(ui, a, "Remove refit", true).clicked()
                                {
                                    self.confirm = Some(PlayerCommand::RemoveRefit {
                                        colony: col.id,
                                        ship: r.ship,
                                    });
                                }
                            });
                        }
                    }
                }
            });
        self.selected.retain(|id| g.ships().contains_key(id));
        if let Ok(offer) = g.scrap_offer(c, owner, &self.selected)
            && action_key(
                ui,
                a,
                &format!(
                    "Scrap selected…   +{} BC   −{} command",
                    offer.refund, offer.command
                ),
                true,
            )
            .clicked()
        {
            self.confirm = Some(PlayerCommand::ScrapShips { quote: offer });
        }
        ui.separator();
        ScrollArea::vertical()
            .id_salt("ship orders")
            .max_height(ui.available_height())
            .show(ui, |ui| {
                if let Some(s) = self.focus.and_then(|id| g.ships().get(&id)) {
                    ship_detail(ui, a, g, c, s);
                    let (attack, defense) = g.ship_officer_bonus(c, s.id);
                    if attack != 0 || defense != 0 {
                        ui.label(format!(
                            "Captain   +{attack} beam attack   +{defense} defense"
                        ));
                    }
                    let troops = g.troops_aboard(c, s.id);
                    if troops > 0 {
                        ui.label(format!("Landing force · {troops} marines aboard"));
                    }
                    if let Some(builder) = s.builder.filter(|builder| *builder != s.owner) {
                        ui.label(format!(
                            "Captured · built by {} · {} crew",
                            g.empires()[&builder].name,
                            s.battle_wear.crew.unwrap_or(0)
                        ));
                    }
                    if let Some(y) = yard {
                        let fits = s.fitted.as_ref();
                        ui.horizontal_wrapped(|ui| {
                            let name = self
                                .revision
                                .and_then(|id| e.library.get(&id))
                                .map_or("Choose revision", |d| d.current.fit.name.as_str());
                            choice_menu(
                                ui,
                                a,
                                "yard refit design",
                                &format!("Refit / {name}"),
                                |ui| {
                                    for d in e.library.values().filter(|d| {
                                        !d.retired
                                            && fits
                                                .is_some_and(|f| f.fit.hull == d.current.fit.hull)
                                    }) {
                                        if action_key(
                                            ui,
                                            a,
                                            &format!(
                                                "{} / rev {}",
                                                d.current.fit.name, d.current.revision
                                            ),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            self.revision = Some(d.current.id);
                                        }
                                    }
                                },
                            );
                            if e.ship_rules == ShipRules::Tactical
                                && let Some(id) = self.revision
                                && action_key(ui, a, "Customize", true).clicked()
                            {
                                self.designer = Some(Designer::new(c, e, Some(id)));
                            }
                        });
                        if let Some(id) = self.revision {
                            match g.refit_offer(c, owner, y.id, s.id, id) {
                                Ok(q) => {
                                    let fit = &e.library[&id].current.fit;
                                    let mut parts: Vec<_> = fit
                                        .banks
                                        .iter()
                                        .map(|b| {
                                            format!("{} × {}", b.count, tech_name(c, &b.weapon))
                                        })
                                        .collect();
                                    parts.extend(
                                        fit.specials.iter().map(|id| tech_name(c, id).to_string()),
                                    );
                                    ui.label(format!(
                                        "Proposed {} · {}",
                                        q.design.name,
                                        parts.join(", ")
                                    ));
                                    let rate = g.colony_yields(c, y.id).map_or(0, |p| p.production);
                                    let eta =
                                        construction_turns([q.price], y.production_stored, rate)
                                            .map_or("stalled".into(), |n| format!("{n} turns"));
                                    ui.label(format!(
                                        "Replacement {} PP   ·   Refit {} PP   ·   Offline {eta}",
                                        q.design.price, q.price
                                    ));
                                    if action_key(ui, a, "Refit this ship", true).clicked() {
                                        self.confirm =
                                            Some(PlayerCommand::BeginRefit { quote: Box::new(q) });
                                    }
                                }
                                Err(err) => {
                                    ui.label(err.to_string());
                                }
                            }
                        }
                    }
                }
                ui.separator();
                let dest = self
                    .destination
                    .map_or("Select system", |id| g.stars()[&id].name.as_str());
                choice_menu(
                    ui,
                    a,
                    "yard destination",
                    &format!("Destination / {dest}"),
                    |ui| {
                        for id in &e.explored_stars {
                            if action_key(ui, a, &g.stars()[id].name, true).clicked() {
                                self.destination = Some(*id);
                            }
                        }
                    },
                );
                if let Some(y) = yard {
                    ui.label(format!(
                        "{} completions go to {}",
                        y.name,
                        y.relocation
                            .map_or("local orbit", |id| g.stars()[&id].name.as_str())
                    ));
                    ui.horizontal(|ui| {
                        if let Some(dest) = self.destination
                            && action_key(ui, a, "Set relocation", true).clicked()
                        {
                            let order = PlayerCommand::Relocate {
                                colony: y.id,
                                target: Some(dest),
                            };
                            if dest != y.star_id && g.guarded_by(dest).is_some() {
                                self.confirm = Some(order);
                            } else {
                                *cmd = Some(order);
                            }
                        }
                        if y.relocation.is_some()
                            && action_key(ui, a, "Clear relocation", true).clicked()
                        {
                            *cmd = Some(PlayerCommand::Relocate {
                                colony: y.id,
                                target: None,
                            });
                        }
                    });
                    if let Ok((head, price)) = g.buy_quote(c, y.id)
                        && action_key(
                            ui,
                            a,
                            &format!("Buy {} at {} for {} BC…", head.label(c), y.name, price),
                            true,
                        )
                        .clicked()
                    {
                        self.confirm = Some(PlayerCommand::Buy {
                            colony_id: y.id,
                            head,
                            price,
                        });
                    }
                }
                if let (Some(dest), Some(f)) =
                    (self.destination, self.focus.and_then(|id| g.fleet_of(id)))
                {
                    let ships = f.ships.iter().copied().collect();
                    let quote = g.selected_course(c, e.id, f.id, &ships, dest);
                    let label = match &quote {
                        Ok(0) => format!("Hold fleet at {}", g.stars()[&dest].name),
                        Ok(eta) => format!("Send fleet to {} · {eta}t", g.stars()[&dest].name),
                        Err(err) => err.to_string(),
                    };
                    if action_key(ui, a, &label, quote.is_ok()).clicked() {
                        *cmd = Some(PlayerCommand::MoveFleet {
                            fleet_id: f.id,
                            destination: dest,
                        });
                    }
                }
            });
        return_to_game
    }
}
