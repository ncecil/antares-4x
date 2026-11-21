use super::{art::*, inspector, map::StarMap, primary, research};
use antares_sim::*;
use eframe::egui::*;
use std::collections::VecDeque;

pub enum MenuAction {
    Save,
    Load,
    Setup,
    Notice(String),
}
pub struct Campaign {
    pub game: GameState,
    map: StarMap,
    research: bool,
    feed: VecDeque<Report>,
}
struct Report {
    turn: u32,
    message: String,
    star: Option<StarId>,
}

impl Campaign {
    pub fn new(game: GameState, c: &ContentRegistry) -> Self {
        let home = game
            .colonies()
            .values()
            .find(|c| c.owner == game.player_empire())
            .map(|c| c.star_id);
        let map = StarMap::new(game.galaxy_dimensions(), home);
        let mut campaign = Self {
            game,
            map,
            research: false,
            feed: VecDeque::new(),
        };
        for event in campaign.game.event_log() {
            if let Some(report) = Report::from_event(&campaign.game, c, event) {
                campaign.feed.push_back(report);
            }
        }
        campaign
    }
    pub fn show(&mut self, ctx: &Context, c: &ContentRegistry, a: &Art) -> Option<MenuAction> {
        let g = &self.game;
        let mut action = None;
        let mut command = None;
        if !self.research && !ctx.memory(|m| m.any_popup_open()) {
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::Space)
                    || i.consume_key(Modifiers::NONE, Key::Enter)
                {
                    command = Some(PlayerCommand::EndTurn);
                }
                if i.consume_key(Modifiers::NONE, Key::R) {
                    self.research = true;
                }
            });
        }
        TopBottomPanel::top("hud")
            .frame(Frame::side_top_panel(&ctx.style()).inner_margin(10))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Turn {}", g.turn()));
                    ui.monospace(format!("{:.1}", g.stardate()));
                    ui.separator();
                    match g.empire_summary(c, g.player_empire()) {
                        Ok(s) => {
                            a.hud_picture(ui, [542., 46., 618., 119.]);
                            ui.label(format!("{} BC ({:+}/turn)", s.treasury, s.net_income));
                            a.hud_picture(ui, [542., 197., 618., 270.]);
                            ui.label(format!("{:+} Food", s.food_net));
                            let e = &g.empires()[&g.player_empire()];
                            let label = e
                                .active_research
                                .as_ref()
                                .and_then(|id| c.techs().get(id))
                                .map(|t| {
                                    RichText::new(format!(
                                        "{} · {}/{} RP · {}",
                                        t.name,
                                        e.research_progress,
                                        t.cost,
                                        turns(s.active_research_turns)
                                    ))
                                })
                                .unwrap_or_else(|| RichText::new("Select Research!").color(AMBER));
                            a.hud_picture(ui, [542., 344., 618., 416.]);
                            if ui.button(label).on_hover_text("Research (R)").clicked() {
                                self.research = true;
                            }
                        }
                        Err(e) => {
                            ui.colored_label(AMBER, e.to_string());
                        }
                    }
                    // Keep turn controls against the right edge. On smaller windows
                    // the wrapped HUD gives the complete group its own row.
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_size_before_wrap().x.max(340.), 26.),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            let end_turn =
                                match a.console_picture([539., 435., 616., 471.], vec2(81., 37.)) {
                                    Some(image) => ui.add(image.sense(Sense::click())),
                                    None => ui.add(primary("End Turn")),
                                };
                            end_turn.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, "End Turn")
                            });
                            if end_turn.on_hover_text("End Turn (Space / Enter)").clicked() {
                                command = Some(PlayerCommand::EndTurn);
                            }
                            ui.colored_label(MUTED, a.source_label);
                            if ui.button("New Game").clicked() {
                                action = Some(MenuAction::Setup);
                            }
                            if ui.button("Load").clicked() {
                                action = Some(MenuAction::Load);
                            }
                            if ui.button("Save").clicked() {
                                action = Some(MenuAction::Save);
                            }
                        },
                    );
                });
            });
        if self.map.star.is_some() || self.map.fleet.is_some() {
            SidePanel::right("inspector")
                .default_width(360.)
                .width_range(290. ..=520.)
                .resizable(true)
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("detail", self.map.star))
                        .show(ui, |ui| {
                            inspector::show(ui, g, c, a, &mut self.map, &mut command);
                        });
                });
        }
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            self.map.show(ui, g, c, a, &mut command, !self.research);
            let rect = ui.max_rect();
            Area::new("feed".into())
                .movable(false)
                .pivot(Align2::LEFT_BOTTOM)
                .fixed_pos(rect.left_bottom() + vec2(22., -22.))
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(320.);
                        CollapsingHeader::new("Turn reports")
                            .default_open(true)
                            .show(ui, |ui| {
                                ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                                    if self.feed.is_empty() {
                                        ui.weak("No reports yet.");
                                    }
                                    for report in self.feed.iter().rev() {
                                        let text = format!("{}   {}", report.turn, report.message);
                                        if let Some(star) = report.star {
                                            if ui.link(text).clicked() {
                                                self.map.focus(&g.stars()[&star]);
                                            }
                                        } else {
                                            ui.label(text);
                                        }
                                    }
                                });
                            });
                    });
                });
        });
        if self.research {
            self.research = research::show(ctx, g, c, &mut command);
        }
        if let Some(cmd) = command {
            match self.game.apply_command(c, self.game.player_empire(), cmd) {
                Ok(events) => {
                    for event in &events {
                        if let Some(report) = Report::from_event(&self.game, c, event) {
                            self.feed.push_back(report);
                        }
                    }
                    while self.feed.len() > 80 {
                        self.feed.pop_front();
                    }
                    self.map.fleet = self
                        .map
                        .fleet
                        .filter(|f| self.game.fleets().contains_key(f));
                }
                Err(error) => action = Some(MenuAction::Notice(error.to_string())),
            }
        }
        action
    }
}
pub fn turns(n: Option<u32>) -> String {
    n.map_or_else(|| "stalled".into(), |n| format!("{n}t"))
}
impl Report {
    fn from_event(g: &GameState, c: &ContentRegistry, event: &TurnEvent) -> Option<Self> {
        let player = g.player_empire();
        let (message, star) = match event {
            TurnEvent::StarExplored { empire, star_id } if *empire == player => (
                format!("Explored {}", g.stars().get(star_id)?.name),
                Some(*star_id),
            ),
            TurnEvent::FleetArrived { fleet_id, star_id }
                if g.fleets().get(fleet_id)?.owner == player =>
            {
                (
                    format!(
                        "Fleet {} arrived at {}",
                        fleet_id.0,
                        g.stars().get(star_id)?.name
                    ),
                    Some(*star_id),
                )
            }
            TurnEvent::ColonyFounded {
                colony_id, star_id, ..
            } if g.colonies().get(colony_id)?.owner == player => (
                format!("Founded {}", g.colonies()[colony_id].name),
                Some(*star_id),
            ),
            TurnEvent::BuildingCompleted {
                colony_id,
                star_id,
                building_id,
            } if g.colonies().get(colony_id)?.owner == player => (
                format!("Built {}", c.buildings().get(building_id)?.name),
                Some(*star_id),
            ),
            TurnEvent::ShipBuilt {
                ship_id,
                hull_id,
                star_id,
                ..
            } if g.ships().get(ship_id)?.owner == player => (
                format!("Launched {}", c.hulls().get(hull_id)?.name),
                Some(*star_id),
            ),
            TurnEvent::TechResearched { empire, tech_id } if *empire == player => {
                (format!("Researched {}", c.techs().get(tech_id)?.name), None)
            }
            _ => return None,
        };
        Some(Self {
            turn: g.turn(),
            message,
            star: star.filter(|id| g.stars().contains_key(id)),
        })
    }
}
