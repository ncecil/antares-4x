mod occupation;
use crate::{
    art::{Art, Panel, PanelArt, fitted, picture, plate},
    campaign::MenuAction,
    management::{action_key, choice_menu, session_question},
};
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
    for (key, menu) in [(Key::S, MenuAction::Save), (Key::L, MenuAction::Load)] {
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key)) {
            *action = Some(menu);
            return;
        }
    }
    match encounter {
        Encounter::Orbit(o) => {
            if g.empty_orbital_decision(c, o) {
                *cmd = Some(PlayerCommand::Orbit(OrbitOrder::Refrain));
                ctx.request_repaint();
                return;
            }
            (*cmd, *action) = view.orbit(ctx, g, c, a, o);
            return;
        }
        Encounter::Result(r) => {
            if g.empires()[&g.player_empire()].ship_rules == ShipRules::Tactical {
                *cmd = Some(PlayerCommand::AcknowledgeBattle);
                ctx.request_repaint();
            } else {
                occupation::survivors(ctx, g, c, a, r, cmd);
            }
            return;
        }
        _ => {}
    }
    let Encounter::Targets(targets) = encounter else {
        return;
    };
    let Some(&t) = targets.first() else {
        return;
    };
    let can_divert = g
        .monsters()
        .forces
        .get(&t.attacker)
        .is_some_and(|f| f.kind == "space_dragon" && f.roaming);
    if t.defender == g.player_empire() && !can_divert {
        let place = t
            .planet
            .map(|p| g.planet_name(p, false))
            .unwrap_or_else(|| g.battle_system(t).to_owned());
        if crate::news::strategic_notice(
            ctx,
            a,
            &place,
            &format!(
                "{} forces are attacking {place}.",
                g.combatant_name(t.attacker)
            ),
        ) {
            *cmd = Some(PlayerCommand::DecideBattle {
                target: t,
                engage: true,
            });
        }
        return;
    }
    let state = Id::new(("confirm combat", t.fleet, t.star));
    let pending = ctx
        .data(|d| d.get_temp::<BattleTarget>(state))
        .filter(|t| targets.contains(t));
    let own_notice = state.with("own fleet");
    let inspecting_own = ctx.data(|d| d.get_temp::<bool>(own_notice).unwrap_or(false));
    let human = &g.empires()[&g.player_empire()];
    let title = a.officer_labels[69]
        .replacen("%s", &human.race(c).name, 1)
        .replacen("%s", g.battle_system(t), 1);
    Modal::new("battle decision".into())
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let scale = (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / 347.);
            let (rect, _) = ui.allocate_exact_size(vec2(347., 273.) * scale, Sense::hover());
            let p = Panel::new(rect, vec2(347., 273.));
            if pending.is_some() || inspecting_own {
                ui.disable();
            }
            picture(ui, &a.panels[&PanelArt::System], rect);
            a.fonts[3].paint(
                ui.painter(),
                p.area(12., 14., 323., 23.),
                &title,
                18. * scale,
                Color32::LIGHT_BLUE,
            );
            let title = p.area(12., 14., 323., 23.);
            ui.interact(title, ui.id().with("battle settings"), Sense::click())
                .context_menu(|ui| {
                    if g.empires()[&g.player_empire()].ship_rules == ShipRules::Tactical {
                        let mut initiative = g.ship_initiative();
                        if crate::management::switch(ui, a, "Ship initiative", &mut initiative)
                            .changed()
                        {
                            *cmd = Some(PlayerCommand::ShipInitiative(initiative));
                        }
                    }
                    if let Some(fleet) = g.combat_fleet(t.fleet) {
                        for id in &fleet.ships {
                            if let Some(ship) = g.combat_ship(*id) {
                                ui.label(&ship.name);
                            }
                        }
                    }
                });
            let bodies = if g.is_antares(t) {
                vec![]
            } else {
                crate::inspector::orbital_view(
                    ui,
                    a,
                    g,
                    t.star,
                    p.area(29., 59., 288., 154.),
                    scale,
                )
            };
            let mut chosen = None;
            let mut hover = None;
            for (area, survey) in &bodies {
                if let Some(target) = targets.iter().find(|t| t.planet == Some(survey.planet.id)) {
                    let hit = plate(
                        ui,
                        *area,
                        ("attack world", survey.planet.id),
                        &g.planet_name(survey.planet.id, false),
                    );
                    if hit.hovered() || hit.has_focus() {
                        fitted(
                            ui,
                            &a.panels[&PanelArt::OrbitSelector],
                            area.expand(4. * scale),
                        );
                        hover = Some((*area, crate::inspector::world_lines(g, c, survey)));
                    }
                    if hit.clicked() {
                        chosen = Some(*target);
                    }
                }
            }
            if let Some((at, lines)) = hover {
                crate::inspector::survey_card(
                    ui,
                    a,
                    p.area(13., 47., 321., 181.),
                    at,
                    &lines,
                    scale,
                );
            }
            let dock = p.area(12., 237., 242., 25.);
            ui.scope_builder(UiBuilder::new().max_rect(dock), |ui| {
                ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if t.attacker == human.id
                            && g.combat_fleet(t.fleet).is_some_and(|f| !f.ships.is_empty())
                        {
                            let (rect, hit) =
                                ui.allocate_exact_size(vec2(26., 22.) * scale, Sense::click());
                            fitted(ui, a.fleet_marker(human.color_rgb, 3), rect);
                            if hit.on_hover_text(&human.name).clicked() {
                                ui.ctx().data_mut(|d| d.insert_temp(own_notice, true));
                            }
                        }
                        for target in targets {
                            let label = target
                                .planet
                                .map(|p| g.planet_name(p, false))
                                .unwrap_or_else(|| g.combatant_name(target.defender).to_owned());
                            if let Some(planet) = target.planet {
                                // A colony occupies its orbit. Its dock must never impersonate a defending fleet.
                                if !bodies.iter().any(|(_, s)| s.planet.id == planet)
                                    && action_key(ui, a, &label, true).clicked()
                                {
                                    chosen = Some(*target);
                                }
                                continue;
                            }
                            let (rect, hit) =
                                ui.allocate_exact_size(vec2(26., 22.) * scale, Sense::click());
                            if let Some(empire) = g.empires().get(&target.defender) {
                                fitted(ui, a.fleet_marker(empire.color_rgb, 3), rect);
                            } else if let Some(tex) = g
                                .monsters()
                                .forces
                                .get(&target.defender)
                                .and_then(|m| a.monster_hulls.get(&m.picture))
                                .and_then(|h| h.first())
                            {
                                fitted(ui, tex, rect);
                            } else {
                                a.fonts[1].paint(
                                    ui.painter(),
                                    rect,
                                    &label,
                                    12. * scale,
                                    Color32::WHITE,
                                );
                            }
                            if hit.on_hover_text(&label).clicked() {
                                chosen = Some(*target);
                            }
                        }
                    });
                });
            });
            let close = p.area(263., 236., 67., 23.);
            if t.attacker == g.player_empire() {
                if crate::console::face(ui, close, close, &a.system_close, "Pass target").clicked()
                    || pending.is_none()
                        && !inspecting_own
                        && crate::endgame::fresh_key(ui, Key::Escape)
                {
                    *cmd = Some(PlayerCommand::DecideBattle {
                        target: t,
                        engage: false,
                    });
                }
            } else if crate::management::metal_action(ui, a, close, "Defend", true).clicked() {
                chosen = Some(t);
            }
            let target = t;
            ui.scope_builder(
                UiBuilder::new().max_rect(p.area(20., 197., 270., 32.)),
                |ui| {
                    if target.defender == g.player_empire()
                        && target.planet.is_some()
                        && g.monsters()
                            .forces
                            .get(&target.attacker)
                            .is_some_and(|f| f.kind == "space_dragon" && f.roaming)
                    {
                        ui.add_enabled_ui(g.empires()[&target.defender].treasury >= 500, |ui| {
                            choice_menu(
                                ui,
                                a,
                                "dragon diversion",
                                "Divert dragon / 500 BC",
                                |ui| {
                                    for star in g.stars().values().filter(|s| s.id != target.star) {
                                        let name = if g.charted(target.defender, star.id) {
                                            star.name.clone()
                                        } else {
                                            format!("Unexplored system #{}", star.id.0)
                                        };
                                        if action_key(ui, a, &name, true).clicked() {
                                            *cmd = Some(PlayerCommand::BribeDragon {
                                                target,
                                                destination: star.id,
                                            });
                                        }
                                    }
                                },
                            );
                        });
                    }
                },
            );
            if let Some(target) = chosen {
                ui.ctx().data_mut(|d| d.insert_temp(state, target));
            }
        });
    if inspecting_own && crate::news::strategic_notice(ctx, a, &title, &a.officer_labels[595]) {
        ctx.data_mut(|d| d.remove::<bool>(own_notice));
    }
    if let Some(target) = pending {
        let place = target
            .planet
            .map(|p| g.planet_name(p, false))
            .unwrap_or_else(|| g.battle_system(target).to_owned());
        let name = g.combatant_name(target.defender);
        let message = if target.defender == g.player_empire() {
            format!(
                "Defend {place} against {}?",
                g.combatant_name(target.attacker)
            )
        } else if !g.at_war(target.attacker, target.defender)
            && g.empires().contains_key(&target.defender)
        {
            format!("Declare war on {name} and attack {place}?")
        } else {
            format!("Engage {name} at {place}?")
        };
        if let Some(yes) = session_question(ctx, a, "Combat", &message) {
            ctx.data_mut(|d| d.remove::<BattleTarget>(state));
            if yes {
                *cmd = Some(PlayerCommand::DecideBattle {
                    target,
                    engage: true,
                });
            }
        }
    }
}
