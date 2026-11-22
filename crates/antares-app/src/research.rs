use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub fn show(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    command: &mut Option<PlayerCommand>,
) -> bool {
    let e = &g.empires()[&g.player_empire()];
    let rate = g.empire_summary(c, e.id).map_or(0, |s| s.research_per_turn);
    let response = Modal::new("research".into())
        .frame(Frame::window(&ctx.style()).inner_margin(20))
        .show(ctx, |ui| {
            ui.set_width(420.);
            let mut close = false;
            ui.horizontal(|ui| {
                ui.heading("Research");
                ui.label(format!(
                    "{} RP stored · {rate} RP/turn",
                    e.research_progress
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button("Close").clicked();
                });
            });
            ui.separator();
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.7)
                .show(ui, |ui| {
                    for t in c.techs().values() {
                        if e.known_techs.contains(&t.id) {
                            ui.colored_label(ACCENT, format!("{} · Researched", t.name));
                            continue;
                        }
                        if !t.requires.iter().all(|id| e.known_techs.contains(id)) {
                            continue;
                        }
                        let chance = breakthrough_chance(t.cost, e.research_progress, rate);
                        let forecast = if chance > 0 {
                            format!("{chance}% chance next turn")
                        } else if let Some(n) =
                            first_research_chance_in(t.cost, e.research_progress, rate)
                        {
                            format!("First chance in {n} turns")
                        } else {
                            "Awaiting research output".into()
                        };
                        let active = e.active_research.as_ref() == Some(&t.id);
                        if ui
                            .selectable_label(active, RichText::new(&t.name).strong())
                            .clicked()
                        {
                            *command = Some(PlayerCommand::SelectResearch {
                                tech_id: t.id.clone(),
                            });
                            close = true;
                        }
                        ui.small(format!(
                            "{}   ·   {} RP   ·   {}",
                            t.field, t.cost, forecast
                        ));
                        let mut effects: Vec<_> = t
                            .effects
                            .unlocks
                            .iter()
                            .filter_map(|id| c.buildings().get(id))
                            .map(|b| format!("Unlocks {}", b.name))
                            .collect();
                        if t.effects.fuel_range_bonus > 0. {
                            effects.push(format!(
                                "+{} pc base fuel range",
                                t.effects.fuel_range_bonus
                            ));
                        }
                        if t.effects.fleet_speed_bonus > 0. {
                            effects.push(format!(
                                "+{} pc/turn fleet speed",
                                t.effects.fleet_speed_bonus
                            ));
                        }
                        ui.colored_label(MUTED, effects.join(" · "));
                        ui.separator();
                    }
                });
            close
        });
    !response.inner && !response.should_close()
}
