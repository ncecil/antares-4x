use super::art::*;
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeMap;

pub fn show(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    command: &mut Option<PlayerCommand>,
) -> bool {
    let empire = &g.empires()[&g.player_empire()];
    let race = &c.races()[&empire.race_id];
    let rate = g
        .empire_summary(c, empire.id)
        .map_or(0, |s| s.research_per_turn);
    let mut groups = BTreeMap::new();
    for tech in c.techs().values().filter(|t| empire.can_research(c, t)) {
        let field = c.research_field(&tech.id);
        let heading = field.map_or(tech.field.as_str(), |f| f.name.as_str());
        let discipline = field.map_or("", |f| f.discipline.as_str());
        groups
            .entry((discipline, heading, tech.cost))
            .or_insert_with(Vec::new)
            .push(tech);
    }
    let response = Modal::new("research".into())
        .frame(Frame::window(&ctx.style()).inner_margin(16))
        .show(ctx, |ui| {
            ui.set_width(465.);
            let mut close = false;
            ui.horizontal(|ui| {
                ui.heading("Research");
                ui.label(format!(
                    "{} RP stored · {rate} RP/turn",
                    empire.research_progress
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button("Close").clicked()
                });
            });
            ui.label(if race.creative {
                "Creative · Discover every eligible application in the chosen field."
            } else if race.uncreative {
                "Uncreative · Each field offers a predetermined application."
            } else {
                "Choose one application. Completing its field closes the other domestic choices."
            });
            ui.separator();
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.66)
                .show(ui, |ui| {
                    for ((discipline, field, cost), choices) in groups {
                        ui.strong(format!("{discipline} · {field}"));
                        let chance = breakthrough_chance(cost, empire.research_progress, rate);
                        let forecast = if chance > 0 {
                            format!("{chance}% chance next turn")
                        } else if let Some(t) =
                            first_research_chance_in(cost, empire.research_progress, rate)
                        {
                            format!("first chance in {t} turns")
                        } else {
                            "awaiting research output".into()
                        };
                        ui.small(format!("{cost} RP · {forecast}"));
                        for tech in choices {
                            let active = empire.active_research.as_ref() == Some(&tech.id);
                            if ui.selectable_label(active, &tech.name).clicked() {
                                *command = Some(PlayerCommand::SelectResearch {
                                    tech_id: tech.id.clone(),
                                });
                                close = true;
                            }
                            let mut effects = tech
                                .effects
                                .unlocks
                                .iter()
                                .filter_map(|id| c.buildings().get(id))
                                .map(|b| format!("Unlocks {}", b.name))
                                .collect::<Vec<_>>();
                            if tech.effects.fuel_range_bonus > 0. {
                                effects.push(format!(
                                    "+{} pc fuel range",
                                    tech.effects.fuel_range_bonus
                                ));
                            }
                            if tech.effects.fleet_speed_bonus > 0. {
                                effects.push(format!(
                                    "+{} pc/turn fleet speed",
                                    tech.effects.fleet_speed_bonus
                                ));
                            }
                            if !effects.is_empty() {
                                ui.colored_label(MUTED, effects.join(" · "));
                            }
                        }
                        ui.separator();
                    }
                    ui.collapsing(
                        format!("Known applications ({})", empire.known_techs.len()),
                        |ui| {
                            for key in &empire.known_techs {
                                if let Some(tech) = c.techs().get(key) {
                                    ui.colored_label(ACCENT, &tech.name);
                                }
                            }
                        },
                    );
                });
            close
        });
    !response.inner && !response.should_close()
}
