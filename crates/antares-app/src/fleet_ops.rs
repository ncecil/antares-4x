use crate::{
    art::Art,
    designer::{Designer, tech_name},
    prospects::detail,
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
        let modal =
            Modal::new("fleet operations".into()).show(ctx, |ui| self.panel(ui, g, c, a, cmd));
        let mut close = modal.inner;
        if modal.should_close() {
            if self.confirm.is_some() {
                self.confirm = None;
            } else if self.designer.is_none() {
                close = true;
            }
        }
        !close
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
        if let Some(d) = &mut self.designer {
            let size = ui.ctx().screen_rect().size() * 0.90;
            if ui
                .allocate_ui(size, |ui| d.show(ui, c, e, a, self.yard.unwrap(), cmd))
                .inner
            {
                self.designer = None;
            }
            return false;
        }
        ui.set_width((ui.ctx().screen_rect().width() * 0.86).min(820.));
        if let Some(pending) = &self.confirm {
            ui.heading("Confirm fleet order");
            match pending {
                PlayerCommand::BeginRefit { quote: q } => {
                    ui.label(format!(
                        "Withdraw {} for refit at {} for {} PP?",
                        g.ships()[&q.ship].name,
                        g.colonies()[&q.colony].name,
                        q.price
                    ));
                    if let Some(head) = &q.displaced {
                        ui.label(format!(
                            "Replaces {} at the head of the queue.",
                            head.label(c)
                        ));
                    }
                }
                PlayerCommand::Buy {
                    colony_id,
                    head,
                    price,
                } => {
                    ui.label(format!(
                        "Buy {} at {} for {} BC?",
                        head.label(c),
                        g.colonies()[colony_id].name,
                        price
                    ));
                }
                PlayerCommand::ScrapShips { quote: q } => {
                    ui.label(format!(
                        "Scrap {} for {} BC and release {} command?",
                        q.ships
                            .iter()
                            .filter_map(|s| g.ships().get(s))
                            .map(|s| s.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                        q.refund,
                        q.command
                    ));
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
                    ui.label(format!(
                        "Removing this order destroys {name} and forfeits any paid work."
                    ));
                }
                _ => {}
            }
            ui.horizontal(|ui| {
                if ui.button("Confirm").clicked() {
                    *cmd = self.confirm.take();
                }
                if ui.button("Cancel").clicked() {
                    self.confirm = None;
                }
            });
            return false;
        }
        ui.set_height(ui.ctx().screen_rect().height() * 0.84);
        ui.horizontal(|ui| {
            ui.heading("Fleet operations");
            if let Ok(s) = g.empire_summary(c, owner) {
                ui.label(format!(
                    "{} BC   ·   {} / {} command",
                    e.treasury, s.command_used, s.command_capacity
                ));
            }
            if ui.button("Return").clicked() {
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
                                "Fleet {} · {} detected · {location}",
                                f.id.0,
                                g.detected_ships(c, owner, f).len()
                            ));
                        }
                    });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_label("Shipyard")
                .selected_text(
                    self.yard
                        .and_then(|id| g.colonies().get(&id))
                        .map_or("All fleets", |c| c.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.yard, None, "All fleets");
                    for col in g.colonies().values().filter(|col| col.owner == owner) {
                        ui.selectable_value(&mut self.yard, Some(col.id), &col.name);
                    }
                });
            ui.checkbox(&mut self.by_name, "Sort by name");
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
            .max_height(ui.ctx().screen_rect().height() * 0.24)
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
                        if ui.checkbox(&mut selected, "").changed() {
                            if selected {
                                self.selected.insert(s.id);
                            } else {
                                self.selected.remove(&s.id);
                            }
                        }
                        if ui
                            .selectable_label(
                                self.focus == Some(s.id),
                                format!(
                                    "{}    #{}    ·    {}    ·    {} PP",
                                    s.name, s.id.0, place, s.recorded_price
                                ),
                            )
                            .clicked()
                        {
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
                                ui.label(format!(
                                    "{} · {} · #{} · {} PP",
                                    col.name, r.name, r.ship.0, r.price
                                ));
                                if r.veteran.is_some() && ui.small_button("Remove refit…").clicked()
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
            && ui
                .button(format!(
                    "Scrap selected…   +{} BC   −{} command",
                    offer.refund, offer.command
                ))
                .clicked()
        {
            self.confirm = Some(PlayerCommand::ScrapShips { quote: offer });
        }
        ui.separator();
        ScrollArea::vertical()
            .id_salt("ship orders")
            .max_height(ui.ctx().screen_rect().height() * 0.45)
            .show(ui, |ui| {
                if let Some(s) = self.focus.and_then(|id| g.ships().get(&id)) {
                    detail(ui, c, s);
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
                            ComboBox::from_label("Refit design")
                                .selected_text(
                                    self.revision
                                        .and_then(|id| e.library.get(&id))
                                        .map_or("Choose revision", |entry| {
                                            entry.current.fit.name.as_str()
                                        }),
                                )
                                .show_ui(ui, |ui| {
                                    for d in e.library.values().filter(|d| {
                                        !d.retired
                                            && fits
                                                .is_some_and(|f| f.fit.hull == d.current.fit.hull)
                                    }) {
                                        ui.selectable_value(
                                            &mut self.revision,
                                            Some(d.current.id),
                                            format!(
                                                "{} · rev {}",
                                                d.current.fit.name, d.current.revision
                                            ),
                                        );
                                    }
                                });
                            if e.ship_rules == ShipRules::Tactical
                                && let Some(id) = self.revision
                                && ui.button("Customize…").clicked()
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
                                    if ui.button("Refit this ship…").clicked() {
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
                ComboBox::from_label("Destination")
                    .selected_text(
                        self.destination
                            .map_or("Select system".into(), |id| g.stars()[&id].name.clone()),
                    )
                    .show_ui(ui, |ui| {
                        for id in &e.explored_stars {
                            ui.selectable_value(
                                &mut self.destination,
                                Some(*id),
                                &g.stars()[id].name,
                            );
                        }
                    });
                if let Some(y) = yard {
                    ui.label(format!(
                        "{} completions go to {}",
                        y.name,
                        y.relocation
                            .map_or("local orbit", |id| g.stars()[&id].name.as_str())
                    ));
                    ui.horizontal(|ui| {
                        if self.destination.is_some() && ui.button("Set relocation").clicked() {
                            *cmd = Some(PlayerCommand::Relocate {
                                colony: y.id,
                                target: self.destination,
                            });
                        }
                        if y.relocation.is_some() && ui.button("Clear relocation").clicked() {
                            *cmd = Some(PlayerCommand::Relocate {
                                colony: y.id,
                                target: None,
                            });
                        }
                    });
                    if let Ok((head, price)) = g.buy_quote(c, y.id)
                        && ui
                            .button(format!(
                                "Buy {} at {} for {} BC…",
                                head.label(c),
                                y.name,
                                price
                            ))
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
                    && ui
                        .button(format!(
                            "Send fleet {} to {}",
                            f.id.0,
                            g.stars()[&dest].name
                        ))
                        .clicked()
                {
                    *cmd = Some(PlayerCommand::MoveFleet {
                        fleet_id: f.id,
                        destination: dest,
                    });
                }
            });
        return_to_game
    }
}
