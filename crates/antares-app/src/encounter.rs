mod occupation;
use crate::{art::Art, campaign::MenuAction};
use antares_sim::*;
use eframe::egui::*;
pub use occupation::OccupationView;

pub fn show(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    cmd: &mut Option<PlayerCommand>,
    action: &mut Option<MenuAction>,
    view: &mut OccupationView,
) {
    let Some(encounter) = g.encounter() else {
        return;
    };
    match encounter {
        Encounter::Orbit(o) => {
            (*cmd, *action) = view.orbit(ctx, g, c, a, o);
            return;
        }
        Encounter::Result(r) => {
            occupation::survivors(ctx, g, c, a, r, cmd, action);
            return;
        }
        _ => {}
    }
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
                    ui.heading(format!("Encounter at {}", g.battle_system(t)));
                    let Some(fleet) = g.combat_fleet(t.fleet) else {return};
                    ui.label(format!(
                        "{} · Fleet {} · {} vessels",
                        g.combatant_name(t.attacker),
                        t.fleet.0,
                        fleet.ships.len()
                    ));
                    if fleet.ships.len()>18 { ui.collapsing("Inspect attacking ships",|ui| roster(ui,g,c,a,fleet)); } else {roster(ui,g,c,a,fleet);}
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
                        ui.strong(format!("{} · {}", g.combatant_name(target.defender),if g.is_antares(target) {"Antaran homeworld"}else{&place}));
                        if let Some(f)=g.monsters().forces.get(&target.defender){
                            roster(ui,g,c,a,&f.fleet);
                            if g.is_antares(target) {ui.label("Defeat the Antaran fleet and its fortress to win the campaign.");} else {ui.label("This force guards the system. Settlement requires control of its orbit.");}
                        }
                        if target.defender==g.player_empire() && target.planet.is_some()
                            && g.monsters().forces.get(&target.attacker).is_some_and(|f|f.kind=="space_dragon" && f.roaming) {
                            ui.add_enabled_ui(g.empires()[&target.defender].treasury>=500,|ui|{
                                ui.menu_button("Divert dragon · 500 BC",|ui|{
                                   ScrollArea::vertical().max_height(240.).show(ui,|ui|{
                                        for star in g.stars().values().filter(|s|s.id!=target.star) {
                                            let name = if g.charted(target.defender,star.id) {star.name.clone()} else {format!("Unexplored system #{}",star.id.0)};
                                            if ui.button(name).clicked(){*cmd=Some(PlayerCommand::BribeDragon{target,destination:star.id});ui.close_menu();}
                                        }
                                   });
                                });
                            });
                        }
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
                            let hostile = g.at_war(target.attacker, target.defender) || g.monsters().forces.contains_key(&target.attacker) || g.monsters().forces.contains_key(&target.defender);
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
                Encounter::Orbit(_) | Encounter::Result(_) => {}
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
    let per_row = (ui.available_width() / 190.).floor().clamp(1., 3.) as usize;
    Grid::new(("encounter fleet", f.id.0))
        .spacing(vec2(5., 3.))
        .show(ui, |ui| {
            for row in f.ships.chunks(per_row) {
                for id in row {
                    let Some(ship) = g.combat_ship(*id) else {
                        continue;
                    };
                    let texture = g
                        .encounter_picture(ship)
                        .and_then(|p| a.monster_hulls.get(&p))
                        .and_then(|frames| frames.first())
                        .unwrap_or_else(|| a.ship(&c.hulls()[&ship.hull_id]));
                    ui.image((texture.id(), vec2(30., 24.)));
                    ui.label(format!("{} #{}", ship.name, id.0));
                }
                ui.end_row();
            }
        });
}
