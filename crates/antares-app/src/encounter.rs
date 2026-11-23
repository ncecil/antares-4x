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
