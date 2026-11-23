use antares_sim::*;
use eframe::egui::*;
use std::collections::VecDeque;

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Statistics,
    History,
    Summary,
}
#[derive(Default)]
pub struct Info {
    pub open: bool,
    tab: Tab,
    mask: u8,
    table: bool,
}
const METRICS: [&str; 4] = ["Population", "Buildings", "Fleet", "Technology"];
fn date(turn: u32) -> String {
    let n = turn.saturating_sub(1);
    format!("{}.{:01}", 3500 + n / 10, n % 10)
}
impl Info {
    pub fn enter(&mut self) {
        self.open = true;
        if self.mask == 0 {
            self.mask = 15;
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        reports: &VecDeque<Report>,
    ) -> Option<Destination> {
        let mut jump = None;
        let mut close = false;
        let modal = Modal::new("empire information".into()).show(ctx, |ui| {
            let available = ctx.screen_rect().size();
            ui.set_width((available.x * 0.84).min(850.));
            let height = (available.y * 0.70).min(590.);
            ui.set_min_height(height);
            ui.horizontal(|ui| {
                ui.heading("Empire information");
                ui.label(date(g.turn()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button("Return").clicked();
                });
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Statistics, "Race Statistics");
                if ui
                    .selectable_value(&mut self.tab, Tab::History, "History")
                    .changed()
                    && self.mask == 0
                {
                    self.mask = 15;
                }
                ui.selectable_value(&mut self.tab, Tab::Summary, "Turn Summary");
            });
            ui.separator();
            let actor = g.player_empire();
            ScrollArea::vertical()
                .id_salt(("info pages", self.tab as u8))
                .max_height(height - 56.)
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Statistics => statistics(ui, g, c, actor),
                    Tab::History => self.history(ui, g, c),
                    Tab::Summary => {
                        for crisis in g.galactic_events().active.values().filter(|e| {
                            e.owner == Some(actor)
                                || e.star.is_some_and(|s| {
                                    g.colonies()
                                        .values()
                                        .any(|col| col.owner == actor && col.star_id == s)
                                })
                                || e.star.is_none() && e.owner.is_none()
                        }) {
                            if let Some(rule) = c.events.iter().find(|r| r.id == crisis.id)
                                && let Ok(terms) = g.crisis_forecast(c, crisis)
                            {
                                ui.strong(format!(
                                    "{} · {}",
                                    rule.name,
                                    crisis.star.map_or("Galaxy", |s| &g.stars()[&s].name)
                                ));
                                ui.label(terms);
                            }
                        }
                        if reports.is_empty() {
                            ui.weak("No reports yet.");
                        }
                        for report in reports.iter().rev() {
                            let text = format!("{}    {}", date(report.turn), report.message);
                            if g.actionable(c, actor, report.target) {
                                if ui.add(Button::new(text).wrap()).clicked() {
                                    jump = Some(report.target);
                                }
                            } else {
                                ui.label(text);
                            }
                        }
                    }
                });
        });
        if close || jump.is_some() || modal.should_close() {
            self.open = false;
        }
        jump
    }
    fn history(&mut self, ui: &mut Ui, g: &GameState, c: &ContentRegistry) {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in METRICS.iter().enumerate() {
                let mut on = self.mask & (1 << i) != 0;
                if ui.checkbox(&mut on, *label).changed() {
                    self.mask ^= 1 << i;
                }
            }
            ui.checkbox(&mut self.table, "Data table");
        });
        let actor = g.player_empire();
        let roster = g.history_roster(c, actor);
        let samples = &g.empires()[&actor].intel.history;
        if samples.is_empty() {
            ui.label("History begins at the next completed turn.");
            return;
        }
        let first = samples.front().unwrap().turn;
        let last = samples.back().unwrap().turn;
        ui.label(format!(
            "{} – {}   ·   {} recorded turns",
            date(first),
            date(last),
            samples.len()
        ));
        let (rect, _) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.ctx().screen_rect().height() * 0.28).clamp(120., 235.),
            ),
            Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(rect, 4., Color32::from_rgb(14, 24, 39));
        let plot = rect.shrink2(vec2(18., 13.));
        for n in 0..=4 {
            let y = lerp(plot.bottom()..=plot.top(), n as f32 / 4.);
            p.hline(
                plot.x_range(),
                y,
                Stroke::new(1_f32, Color32::from_gray(53)),
            );
        }
        let mut curves = Vec::new();
        let mut peak = 1u64;
        for &id in &roster {
            let e = &g.empires()[&id];
            let mut values: Vec<_> = e
                .intel
                .history
                .iter()
                .map(|s| {
                    s.values
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.mask & (1 << i) != 0)
                        .map(|(_, v)| v)
                        .sum::<u64>()
                })
                .collect();
            for _ in 0..10 {
                for i in 0..values.len().saturating_sub(1) {
                    values[i + 1] = (values[i]
                        + values[i + 1]
                        + values.get(i + 2).copied().unwrap_or(values[i]))
                        / 3;
                }
            }
            peak = peak.max(values.iter().copied().max().unwrap_or(0));
            curves.push((id, values));
        }
        ui.painter().text(
            plot.left_top(),
            Align2::LEFT_TOP,
            peak.to_string(),
            FontId::monospace(11.),
            Color32::LIGHT_GRAY,
        );
        ui.painter().text(
            plot.left_bottom(),
            Align2::LEFT_BOTTOM,
            "0",
            FontId::monospace(11.),
            Color32::GRAY,
        );
        for (id, values) in curves {
            let e = &g.empires()[&id];
            let rgb = e.color_rgb;
            let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            if self.mask != 0 {
                let points: Vec<_> = values
                    .iter()
                    .zip(&e.intel.history)
                    .map(|(v, s)| {
                        pos2(
                            lerp(
                                plot.x_range(),
                                s.turn.saturating_sub(first) as f32
                                    / last.saturating_sub(first).max(1) as f32,
                            ),
                            lerp(plot.bottom()..=plot.top(), *v as f32 / peak as f32),
                        )
                    })
                    .collect();
                if let Some(point) = points.last() {
                    painter_marker(ui.painter(), *point, color, id.0);
                }
                ui.painter()
                    .add(Shape::line(points, Stroke::new(2_f32, color)));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for &id in &roster {
                let e = &g.empires()[&id];
                let [r, g, b] = e.color_rgb;
                ui.colored_label(
                    Color32::from_rgb(r, g, b),
                    format!("{} {} · #{}", marker(id.0), e.name, id.0),
                );
            }
        });
        if self.table {
            ui.separator();
            ScrollArea::horizontal().show(ui, |ui| {
                history_row(
                    ui,
                    [
                        "Date",
                        "Empire",
                        "Population",
                        "Building PP",
                        "Fleet",
                        "Tech RP",
                    ],
                );
                let row_height = ui.text_style_height(&TextStyle::Body);
                ScrollArea::vertical()
                    .id_salt("history data")
                    .max_height(190.)
                    .show_rows(ui, row_height, samples.len() * roster.len(), |ui, rows| {
                        for row in rows {
                            let turn = samples[samples.len() - 1 - row / roster.len()].turn;
                            let empire = &g.empires()[&roster[row % roster.len()]];
                            let values = empire
                                .intel
                                .history
                                .binary_search_by_key(&turn, |s| s.turn)
                                .ok()
                                .map(|index| empire.intel.history[index].values);
                            let [pop, buildings, fleet, tech] = values
                                .map(|v| v.map(|n| n.to_string()))
                                .unwrap_or_else(|| std::array::from_fn(|_| "—".into()));
                            history_row(
                                ui,
                                [&date(turn), &empire.name, &pop, &buildings, &fleet, &tech],
                            );
                        }
                    });
            });
        }
    }
}
fn history_row(ui: &mut Ui, labels: [&str; 6]) {
    ui.horizontal(|ui| {
        for (label, width) in labels.into_iter().zip([63., 100., 72., 80., 56., 72.]) {
            ui.add_sized(
                [width, ui.text_style_height(&TextStyle::Body)],
                Label::new(label).halign(Align::LEFT).truncate(),
            );
        }
    });
}
fn statistics(ui: &mut Ui, g: &GameState, c: &ContentRegistry, actor: EmpireId) {
    let roster = g.statistics_roster(c, actor);
    for id in &roster {
        let empire = &g.empires()[id];
        let race = empire.race(c);
        let [r, green, b] = empire.color_rgb;
        let status = if *id == actor {
            "Your empire"
        } else if empire.eliminated {
            "Eliminated"
        } else if g.empires()[&actor].visible_empires.contains(id) {
            "Contact"
        } else {
            "Known empire"
        };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                Color32::from_rgb(r, green, b),
                RichText::new(&empire.name).strong().size(17.),
            );
            ui.strong(format!("{:?}", race.government));
            ui.weak(status);
        });
        ui.label(format!("{:?} diet   ·   {:?} gravity   ·   Growth {:+}%   ·   Research {:+}   ·   Industry {:+}",
            race.diet, race.gravity, race.growth_bonus_pct, race.research_bonus, race.production_bonus));
        ui.separator();
    }
    for _ in roster.len()..g.empires().len() {
        ui.weak("No contact");
    }
}
fn marker(id: u32) -> &'static str {
    ["●", "■", "▲", "◆"][(id % 4) as usize]
}
fn painter_marker(p: &Painter, at: Pos2, color: Color32, id: u32) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        marker(id),
        FontId::proportional(13.),
        color,
    );
}

pub fn defense(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    star: StarId,
    cmd: &mut Option<PlayerCommand>,
) -> bool {
    let owner = g.player_empire();
    if !g
        .fleets()
        .values()
        .any(|f| f.owner != owner && g.known_route(c, owner, f) == Some(star))
    {
        return true;
    }
    let mut done = false;
    Window::new(format!("Defend {}", g.stars()[&star].name))
        .id("response fleets".into())
        .anchor(
            Align2::RIGHT_BOTTOM,
            vec2(-ctx.screen_rect().width() * 0.18, -100.),
        )
        .default_width(350.)
        .show(ctx, |ui| {
            ui.label("Available reinforcements");
            ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                for f in g.fleets().values().filter(|f| {
                    f.owner == owner
                        && matches!(f.location,FleetLocation::Orbiting(s) if s!=star)
                        && !f.ships.iter().any(|s| g.missions().contains_key(s))
                        && g.is_star_in_fuel_range(c, owner, f.id, star)
                }) {
                    if let FleetLocation::Orbiting(from) = f.location {
                        let eta = g.fleet_eta_turns(c, f.id, star).unwrap_or(0);
                        if ui
                            .button(format!(
                                "Send fleet {} from {} · {} ships · ETA {}t",
                                f.id.0,
                                g.stars()[&from].name,
                                f.ships.len(),
                                eta
                            ))
                            .clicked()
                        {
                            *cmd = Some(PlayerCommand::MoveFleet {
                                fleet_id: f.id,
                                destination: star,
                            });
                            done = true;
                        }
                    }
                }
            });
            if ui.button("Return to map").clicked() {
                done = true;
            }
        });
    done
}
