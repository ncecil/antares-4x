use super::{art::*, campaign::turns};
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
                ui.label(format!("{rate} RP/turn"));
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
                            ui.colored_label(ACCENT, format!("✓  {}", t.name));
                            continue;
                        }
                        if !t.requires.iter().all(|id| e.known_techs.contains(id)) {
                            continue;
                        }
                        let remaining = (t.cost - e.research_progress).max(0) as u32;
                        let eta = if remaining == 0 {
                            Some(1)
                        } else {
                            (rate > 0).then(|| remaining.div_ceil(rate as u32))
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
                            t.field,
                            t.cost,
                            turns(eta)
                        ));
                        let mut effects: Vec<_> = t
                            .effects
                            .unlocks
                            .iter()
                            .filter_map(|id| c.buildings().get(id))
                            .map(|b| format!("Unlocks {}", b.name))
                            .collect();
                        if t.effects.fuel_range_bonus > 0. {
                            effects.push(format!("+{} pc fuel range", t.effects.fuel_range_bonus));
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
