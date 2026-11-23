use super::designer::tech_name;
use antares_sim::*;
use eframe::egui::*;

#[derive(Default)]
pub struct Prospects {
    pub target: Option<PlanetId>,
    ship: Option<ShipId>,
    eligible: bool,
    reachable: bool,
}
impl Prospects {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let owner = g.player_empire();
        let vessels: Vec<_> = g
            .ships()
            .values()
            .filter(|s| {
                s.owner == owner
                    && (s.hull_id == "outpost_ship" || c.hulls()[&s.hull_id].can_colonize)
            })
            .collect();
        if !vessels.iter().any(|s| Some(s.id) == self.ship) {
            self.ship = vessels.first().map(|s| s.id);
        }
        let mut close = false;
        let modal = Modal::new("planet prospects".into()).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() * 0.66).clamp(400., 850.));
            ui.heading("Planets");
            ComboBox::from_label("Expedition ship")
                .selected_text(
                    self.ship
                        .map_or("No settlement vessel", |id| &g.ships()[&id].name),
                )
                .show_ui(ui, |ui| {
                    for ship in &vessels {
                        ui.selectable_value(&mut self.ship, Some(ship.id), &ship.name);
                    }
                });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.eligible, "Eligible orbits");
                ui.checkbox(&mut self.reachable, "Within supply");
            });
            let ship = self.ship.and_then(|s| g.ships().get(&s));
            let bases = g.supply_stars(owner);
            let mut rows = Vec::new();
            for star in g.stars().keys().filter(|star| g.charted(owner, **star)) {
                let s = &g.stars()[star];
                let pc = bases
                    .iter()
                    .map(|base| {
                        let [x, y] = g.stars()[base].position;
                        ((x - s.position[0]).hypot(y - s.position[1]) / PARSECS_TO_WORLD).ceil()
                            as u32
                    })
                    .min()
                    .unwrap_or(0);
                for &id in &s.planets {
                    let Some(survey) = g.planet_survey(owner, id) else {
                        continue;
                    };
                    let p = &survey.planet;
                    let eligible =
                        survey.eligible(owner, ship.is_some_and(|s| s.hull_id == "outpost_ship"));
                    let reach = ship
                        .and_then(|s| g.ship_movement(c, s.id).ok())
                        .is_some_and(|(_, range)| pc as f32 <= range);
                    if self.eligible && !eligible || self.reachable && !reach {
                        continue;
                    }
                    rows.push((pc, s.name.as_str(), p.orbit, id, eligible));
                }
            }
            rows.sort();
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.42)
                .show(ui, |ui| {
                    for (pc, star, orbit, id, eligible) in rows {
                        let Some(survey) = g.planet_survey(owner, id) else {
                            continue;
                        };
                        let p = &survey.planet;
                        let class = if p.body == Body::Planet {
                            format!("{:?} {:?} · {:?}", p.size, p.climate, p.richness)
                        } else {
                            format!("{:?}", p.body)
                        };
                        let status = if survey.outpost {
                            "Outpost"
                        } else if survey.owner.is_some() {
                            "Colony"
                        } else if eligible {
                            "Available"
                        } else {
                            "Unsuitable"
                        };
                        let incoming = g.incoming_eta(c,owner,p.star_id).map_or_else(String::new, |eta|format!(" · Incoming {eta}t"));
                        ui.selectable_value(
                            &mut self.target,
                            Some(id),
                            format!(
                                "{star} {}    {class}    {pc} pc    {status} · observed T{}{incoming}",
                                orbit + 1,
                                survey.turn
                            ),
                        );
                    }
                });
            if let (Some(s), Some(target)) = (ship, self.target) {
                let p = &g.planets()[&target];
                ui.separator();
                let order = g.settlement_order(c, owner, s.id, target);
                if let Err(err) = &order {
                    ui.label(err.to_string());
                }
                if ui
                    .add_enabled(
                        order.is_ok(),
                        Button::new(format!(
                            "Send {} to {} {}",
                            s.name,
                            g.stars()[&p.star_id].name,
                            p.orbit + 1
                        )),
                    )
                    .clicked()
                {
                    *cmd = Some(PlayerCommand::DispatchSettler { ship: s.id, target });
                    close = true;
                }
            }
            if ui.button("Return").clicked() {
                close = true;
            }
        });
        !(close || modal.should_close())
    }
}
pub fn detail(ui: &mut Ui, c: &ContentRegistry, s: &Ship) {
    ui.heading(&s.name);
    ui.label(format!(
        "Ship {} · {} PP · Crew experience {}",
        s.id.0, s.recorded_price, s.crew_experience
    ));
    if let Some(f) = &s.fitted {
        ui.label(format!(
            "{} · {}{}",
            c.hulls()[&f.fit.hull].name,
            f.fit.name,
            f.origin
                .map_or_else(String::new, |(_, v)| format!(" · revision {v}"))
        ));
        let q = &f.quote;
        ui.label(format!(
            "{} · {} · {} · {}",
            tech_name(c, &q.drive),
            tech_name(c, &q.armor),
            tech_name(c, &q.shield),
            tech_name(c, &q.computer)
        ));
        for b in &f.fit.banks {
            ui.label(format!(
                "{} × {} · {:?}{}",
                b.count,
                tech_name(c, &b.weapon),
                b.arc,
                if b.ammunition > 0 {
                    format!(" · {} shots", b.ammunition)
                } else {
                    String::new()
                }
            ));
        }
        for k in &f.fit.specials {
            ui.label(tech_name(c, k));
        }
        ui.label(format!("{} space free · Combat speed {} · Beam attack {:+} · Defense {:+} · Missile evasion {}%",q.free_space(),q.combat_speed,q.attack,q.defense,q.missile_defense));
    }
}
