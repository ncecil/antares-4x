use crate::{art::Art, campaign::MenuAction};
use antares_sim::*;
use eframe::egui::*;

pub fn show(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    cmd: &mut Option<PlayerCommand>,
    action: &mut Option<MenuAction>,
) {
    let Some(encounter) = g.encounter() else {
        return;
    };
    Modal::new("battle decision".into()).show(ctx, |ui| {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(224, 232, 240));
        ui.set_width((ctx.screen_rect().width() - 70.).clamp(240., 620.));
        ScrollArea::vertical()
            .max_height(ctx.screen_rect().height() * 0.68)
            .show(ui, |ui| match encounter {
                Encounter::Tactical(_) => {}
                Encounter::Targets(targets) => {
                    if g.empires()[&g.player_empire()].ship_rules == ShipRules::Tactical {
                        let mut on = g.ship_initiative();
                        if ui.checkbox(&mut on, "Ship initiative").changed() {
                            *cmd = Some(PlayerCommand::ShipInitiative(on));
                        }
                    }
                    let t = targets[0];
                    ui.heading(format!("Encounter at {}", g.stars()[&t.star].name));
                    let fleet = &g.fleets()[&t.fleet];
                    ui.label(format!(
                        "{} · Fleet {} · {} vessels",
                        g.empires()[&t.attacker].name,
                        t.fleet.0,
                        fleet.ships.len()
                    ));
                    roster(ui, g, c, a, fleet);
                    for &target in targets {
                        ui.separator();
                        let colony = target
                            .planet
                            .and_then(|p| g.planets()[&p].colony_id)
                            .and_then(|id| g.colonies().get(&id));
                        let place = colony
                            .map(|c| c.name.clone())
                            .or_else(|| {
                                target.planet.map(|p| {
                                    format!("Outpost · orbit {}", g.planets()[&p].orbit + 1)
                                })
                            })
                            .unwrap_or_else(|| "Open space".into());
                        ui.strong(format!("{} · {place}", g.empires()[&target.defender].name));
                        for f in g.defending_fleets(target) {
                            ui.label(format!("Defending fleet {}", f.id.0));
                            roster(ui, g, c, a, f);
                        }
                        if let Some(col) = colony {
                            let defenses: Vec<_> = col
                                .buildings
                                .iter()
                                .filter(|id| {
                                    c.equipment.orbitals.iter().any(|o| &o.building == *id)
                                        || matches!(
                                            id.as_str(),
                                            "stellar_converter"
                                                | "missile_base"
                                                | "ground_batteries"
                                                | "fighter_garrison"
                                                | "artemis_system_net"
                                                | "barrier_shield"
                                                | "flux_shield"
                                                | "radiation_shield"
                                        )
                                })
                                .map(|key| c.buildings()[key].name.as_str())
                                .collect();
                            ui.label(if defenses.is_empty() {
                                "No local defense installations".into()
                            } else {
                                defenses.join(" · ")
                            });
                        }
                        ui.horizontal(|ui| {
                            let hostile = g.at_war(target.attacker, target.defender);
                            if ui
                                .button(if hostile {
                                    "Engage"
                                } else {
                                    "Declare war and engage"
                                })
                                .clicked()
                            {
                                *cmd = Some(PlayerCommand::DecideBattle {
                                    target,
                                    engage: true,
                                })
                            }
                            if target.attacker == g.player_empire()
                                && ui.button("Pass this target").clicked()
                            {
                                *cmd = Some(PlayerCommand::DecideBattle {
                                    target,
                                    engage: false,
                                })
                            }
                        });
                    }
                }
                Encounter::Orbit(o) => {
                    ui.heading(&o.name);
                    ui.label(format!(
                        "{} fleet in orbit · defending empire {}",
                        g.empires()[&o.target.attacker].name,
                        g.empires()[&o.target.defender].name
                    ));
                    if let Some(col) = o.colony.and_then(|id| g.colonies().get(&id)) {
                        ui.strong(format!(
                            "{} governs · {} residents · {} marines · {} armor",
                            g.empires()[&col.owner].name,
                            col.population(),
                            col.occupation.marines,
                            col.occupation.armor
                        ));
                        ui.label(
                            col.buildings
                                .iter()
                                .map(|b| c.buildings()[b].name.as_str())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        );
                    }
                    let ships = g.landing_transports(c, o.target);
                    ui.label(format!(
                        "{} transports · {} troops aboard",
                        ships.len(),
                        ships
                            .iter()
                            .map(|id| u64::from(g.troops_aboard(c, *id)))
                            .sum::<u64>()
                    ));
                    if o.result.is_none() {
                        ui.label(format!(
                            "Available bombardment · {} conventional hits · {} biological hits",
                            o.hits, o.biological
                        ));
                    }
                    if !o.lost_people.is_empty()
                        || !o.lost_buildings.is_empty()
                        || o.lost_marines + o.lost_armor > 0
                    {
                        ui.separator();
                        ui.strong("Bombardment losses");
                        ui.label(format!(
                            "{} residents · {} marines · {} armor",
                            o.lost_people.len(),
                            o.lost_marines,
                            o.lost_armor
                        ));
                        for b in &o.lost_buildings {
                            ui.label(&c.buildings()[b].name);
                        }
                    }
                    if let Some(r) = &o.landing {
                        ui.separator();
                        ui.strong("Ground battle");
                        ui.label("Survivors / starting force");
                        Grid::new("ground forces").show(ui, |ui| {
                            for h in ["Force", "Armor", "Marines", "Militia", "Insurgents"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for (label, before, after) in [
                                (
                                    &g.empires()[&o.target.attacker].name,
                                    r.attackers,
                                    r.surviving_attackers,
                                ),
                                (
                                    &g.empires()[&o.target.defender].name,
                                    r.defenders,
                                    r.surviving_defenders,
                                ),
                            ] {
                                ui.label(label);
                                for i in 0..4 {
                                    ui.label(format!("{} / {}", after[i], before[i]));
                                }
                                ui.end_row();
                            }
                        });
                        for (verb, ships) in [
                            ("Expended", &r.consumed),
                            ("Returned to fleet", &r.retained),
                        ] {
                            for ship in ships {
                                ui.label(format!("Transport #{} · {verb}", ship.0));
                            }
                        }
                        for key in &r.spoils {
                            ui.label(format!("Captured technology · {}", c.techs()[key].name));
                        }
                    }
                    if o.result.is_some() {
                        ui.separator();
                        ui.strong(o.summary(g));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for order in g.orbit_options(c, o) {
                            let label = match order {
                                OrbitOrder::Refrain => "Refrain",
                                OrbitOrder::Bombard => "Bombard once",
                                OrbitOrder::DropAll => "Drop all",
                                OrbitOrder::Halt => "Halt bombardment",
                                OrbitOrder::Invade => "Land troops",
                                OrbitOrder::MindControl => "Mind control",
                                OrbitOrder::Destroy => "Destroy planet",
                                OrbitOrder::Continue => "Continue",
                            };
                            if ui.button(label).clicked() {
                                *cmd = Some(PlayerCommand::Orbit(order));
                            }
                        }
                    });
                }
                Encounter::Result(r) => {
                    ui.heading(format!("Battle of {}", g.stars()[&r.target.star].name));
                    let victor = if r.attacker_won {
                        r.target.attacker
                    } else {
                        r.target.defender
                    };
                    ui.strong(format!(
                        "{} holds orbit · {} rounds",
                        g.empires()[&victor].name,
                        r.rounds
                    ));
                    for side in [r.target.attacker, r.target.defender] {
                        ui.separator();
                        ui.strong(&g.empires()[&side].name);
                        for s in r.ships.iter().filter(|s| s.owner == side) {
                            let status = match s.fate {
                                ShipFate::Holding => {
                                    format!(
                                        "Holding · damage {} armor / {} structure",
                                        s.armor_damage, s.structure_damage
                                    )
                                }
                                ShipFate::Destroyed => "Destroyed".into(),
                                ShipFate::Stranded => {
                                    "Lost · no friendly retreat destination".into()
                                }
                                ShipFate::Retreated(star) => format!(
                                    "Retreat to {} · damage {} armor / {} structure",
                                    g.stars()[&star].name,
                                    s.armor_damage,
                                    s.structure_damage
                                ),
                            };
                            let prize = s.captured_from.map_or(String::new(), |old| {
                                format!(" · captured from {}", g.empires()[&old].name)
                            });
                            ui.label(format!("{} (#{})   {}{}", s.name, s.id.0, status, prize));
                        }
                    }
                    for b in &r.lost_buildings {
                        ui.label(format!(
                            "Installation destroyed · {}",
                            c.buildings()[b].name
                        ));
                    }
                    if let Some(col) = r.target.planet.and_then(|p| g.planets()[&p].colony_id)
                        && r.attacker_won
                    {
                        ui.label(format!(
                            "{} is exposed to the surviving fleet.",
                            g.colonies()[&col].name
                        ));
                    }
                    if ui.button("Continue").clicked() {
                        *cmd = Some(PlayerCommand::AcknowledgeBattle)
                    }
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.small_button("Save").clicked() {
                *action = Some(MenuAction::Save)
            }
            if ui.small_button("Load").clicked() {
                *action = Some(MenuAction::Load)
            }
        });
    });
}
fn roster(ui: &mut Ui, g: &GameState, c: &ContentRegistry, a: &Art, f: &Fleet) {
    ui.horizontal_wrapped(|ui| {
        for id in &f.ships {
            let ship = &g.ships()[id];
            ui.horizontal(|ui| {
                ui.image((a.ship(&c.hulls()[&ship.hull_id]).id(), vec2(30., 24.)));
                ui.label(format!("{} #{}", ship.name, id.0));
            });
        }
    });
}
