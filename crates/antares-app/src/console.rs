use super::{art::*, audio::Audio, campaign::MenuAction};
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnAction {
    Research,
    Production(ColonyId),
    End,
}

impl TurnAction {
    pub fn next(g: &GameState, c: &ContentRegistry) -> Self {
        let empire = &g.empires()[&g.player_empire()];
        if empire.active_research.is_none() && c.techs().values().any(|t| empire.can_research(c, t))
        {
            return Self::Research;
        }
        g.colonies()
            .values()
            .find(|col| {
                col.owner == empire.id
                    && !col.outpost
                    && !col.auto_build
                    && col.build_queue.is_empty()
            })
            .map_or(Self::End, |col| Self::Production(col.id))
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Research => "Choose research (Space) · Shift-click to end turn",
            Self::Production(_) => "Choose production (Space) · Shift-click to end turn",
            Self::End => "End turn (Space)",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Game,
    Turn(TurnAction),
    Colonies,
    Planets,
    Fleets,
    Leaders,
    Races,
    Info,
    Treasury,
    Command,
    Food,
    Freighters,
    Research,
}
impl Control {
    pub fn help(self) -> &'static str {
        match self {
            Self::Game => "Game menu · Save, Load, New Game and settings",
            Self::Turn(action) => action.help(),
            Self::Colonies => "Colonies (C) · Visit a colony or manage its production",
            Self::Planets => "Planets (P) · Survey worlds and send civilian ships",
            Self::Fleets => "Fleets (F) · Inspect ships and manage refits",
            Self::Leaders => "Leaders · Hire and assign officers",
            Self::Races => "Races · Diplomacy and espionage",
            Self::Info => "Empire information (I)",
            Self::Treasury => "Treasury and industry tax",
            Self::Command => "Command points · Remaining (total)",
            Self::Food => "Food balance and deliveries",
            Self::Freighters => "Freighters · Available (total)",
            Self::Research => "Research (R) · Choose an application",
        }
    }
}

pub fn face(
    ui: &mut Ui,
    hit: Rect,
    painted: Rect,
    frames: &[TextureHandle; 2],
    label: &str,
) -> Response {
    face_response(ui, hit, painted, frames, label).on_hover_text(label)
}

pub fn face_response(
    ui: &mut Ui,
    hit: Rect,
    painted: Rect,
    frames: &[TextureHandle; 2],
    label: &str,
) -> Response {
    let response = ui.interact(hit, ui.id().with(label), Sense::click());
    crate::feedback::hover(&response, label);
    crate::chrome::keys::framed(ui.painter(), painted, &response, frames, label, false);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    response
}

pub fn status_rail(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    active: bool,
    animate: bool,
) -> Option<(Control, Response)> {
    SidePanel::right("command rail")
        .exact_width(crate::chrome::rail_width(ctx.screen_rect()))
        .resizable(false)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            ui.add_enabled_ui(active, |ui| rail(ui, g, c, a, animate))
                .inner
        })
        .inner
}

pub fn galaxy(
    ui: &mut Ui,
    map: &mut crate::map::StarMap,
    game: &GameState,
    content: &ContentRegistry,
    a: &Art,
    command: &mut Option<PlayerCommand>,
) -> (Option<usize>, Option<(Control, Response)>) {
    use Control::*;
    let deck = crate::chrome::DeckLayout::new(ui.max_rect());
    let cue = map.show(ui, game, content, a, command, &deck);
    let game = a.chrome.map_frame(ui, &deck, Game.help());
    let mut result =
        (crate::chrome::released(&game) || game.secondary_clicked()).then_some((Game, game));
    deck.housing(ui, &a.chrome);
    for (i, control) in [Colonies, Planets, Fleets, Leaders, Races, Info]
        .into_iter()
        .enumerate()
    {
        let response = deck.key(ui, &a.chrome, i, control.help());
        if crate::chrome::released(&response) || response.secondary_clicked() {
            result = Some((control, response));
        }
    }
    (cue, result)
}

fn rail(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    animate: bool,
) -> Option<(Control, Response)> {
    use Control::*;
    let bounds = ui.max_rect();
    let foot = Rect::from_min_max(
        pos2(bounds.left(), bounds.bottom() - bounds.width() * 60. / 103.),
        bounds.max,
    );
    let tower = a
        .chrome
        .instrument_tower(ui, Rect::from_min_max(bounds.min, foot.right_top()));
    let mut result = None;
    crate::chrome::readout(ui, tower.date(), &format!("{:.1}", g.stardate()), "", false);
    ui.interact(tower.date(), ui.id().with("stardate"), Sense::hover())
        .hint(|| {
            format!(
                "Stardate {:.1}. Each turn advances the date by 0.1.",
                g.stardate()
            )
        });
    // Keep the readouts inside the glass. Rows are numbered upward from the bottom.
    let line = |monitor, row: usize, value: String, suffix: String, warning| {
        let bay = tower.monitor(monitor);
        let base = 0.915 - 0.144 * row as f32;
        let rect = Rect::from_min_max(
            bay.lerp_inside(vec2(0.085, base - 0.15)),
            bay.lerp_inside(vec2(0.915, base)),
        );
        crate::chrome::readout(ui, rect, &value, &suffix, warning);
    };
    let e = &g.empires()[&g.player_empire()];
    if let Ok(s) = g.empire_summary(c, e.id) {
        line(
            0,
            1,
            format!("{} BC", s.treasury),
            String::new(),
            s.treasury < 0,
        );
        line(
            0,
            0,
            format!("{:+} BC", s.net_income),
            String::new(),
            s.net_income < 0,
        );
        let cp = s.command_capacity - s.command_used;
        line(
            1,
            0,
            format!("{cp:+}"),
            format!(" ({})", s.command_capacity),
            cp < 0,
        );
        line(
            2,
            0,
            format!("{:+}", s.food_net),
            String::new(),
            s.food_net < 0,
        );
        let free = i64::from(e.freight) - i64::from(s.freight_reserved) - i64::from(s.freight_used);
        line(
            3,
            0,
            format!("{free:+}"),
            format!(" ({})", e.freight),
            free < 0,
        );
        let research = e.active_research.as_ref().and_then(|id| c.techs().get(id));
        let chance = research.map_or(0, |tech| {
            breakthrough_chance(
                e.research_cost(c, tech),
                e.research_progress,
                s.research_per_turn,
            )
        });
        if research.is_some() {
            let turns = s.active_research_turns;
            if chance > 0 {
                line(
                    4,
                    1 + usize::from(turns.is_some()),
                    format!("{chance}%"),
                    String::new(),
                    false,
                );
            }
            if let Some(n) = turns {
                let unit = if n == 1 { "turn" } else { "turns" };
                line(4, 1, format!("{n} {unit}"), String::new(), false);
            }
        }
        line(
            4,
            0,
            if e.active_research.is_some() {
                format!("{} RP", s.research_per_turn)
            } else {
                "None".into()
            },
            String::new(),
            false,
        );
        for (i, key) in [Treasury, Command, Food, Freighters, Research]
            .into_iter()
            .enumerate()
        {
            let hit = tower.monitor(i);
            let resp = plate(ui, hit, i, key.help()).on_hover_ui(|ui| {
                if key == Research && let Some(tech) = research {
                    let earliest = match s.active_research_turns {
                        Some(1) => "A breakthrough is possible next turn.".into(),
                        Some(n) => format!("First chance in {n} turns."),
                        None => "Assign scientists to make progress.".into(),
                    };
                    crate::research::help::card(ui, &tech.name, &crate::research::help::description(c, &a.help_topics, tech),
                        &format!("{} RP per turn. {earliest} Chance next turn {chance}%. Click to review (R).", s.research_per_turn));
                    return;
                }
                let text = match key {
                    Treasury => format!("Treasury {} BC. Net income {:+} BC per turn. Click to adjust the industry tax.", s.treasury, s.net_income),
                    Command => format!("Ships use {} of {} command points. Excess command costs {} BC per turn. Click for the breakdown.", s.command_used, s.command_capacity, s.command_cost),
                    Food => format!("Empire food balance {:+} per turn. Click to inspect production and deliveries.", s.food_net),
                    Freighters => format!("{free} available of {} freighters. {} assigned to deliveries and {} reserved. Click to scrap freighters.", e.freight, s.freight_used, s.freight_reserved),
                    _ => key.help().into(),
                };
                crate::hints::show(ui, text);
            });
            if resp.clicked() || resp.secondary_clicked() {
                result = Some((key, resp));
            }
        }
    }
    ui.painter()
        .rect_filled(foot, 0., Color32::from_rgb(20, 20, 24));
    let action = TurnAction::next(g, c);
    let resp = a.chrome.turn_key(ui, foot, action, animate);
    let clicked_action = if ui.input(|i| i.modifiers.shift) && !resp.secondary_clicked() {
        TurnAction::End
    } else {
        action
    };
    (crate::chrome::released(&resp) || resp.secondary_clicked())
        .then_some((Turn(clicked_action), resp))
        .or(result)
}

pub(crate) fn volume_bar(
    ui: &mut Ui,
    a: &Art,
    area: Rect,
    label: &str,
    mut value: u8,
    enabled: bool,
) -> (u8, bool) {
    let response = ui.interact(area, ui.id().with(label), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, enabled, label));
    if enabled {
        if response.has_focus() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
                value = if value == 0 {
                    6
                } else {
                    value.saturating_add(1).min(100)
                };
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
                value = value.saturating_sub(1);
            }
        }
        if (response.is_pointer_button_down_on() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            value = (100. * (pos.x - area.left()) / area.width())
                .round()
                .clamp(0., 100.) as u8;
        }
    }
    let fraction = f32::from(value) / 100.;
    let fill = Rect::from_min_size(area.min, vec2(area.width() * fraction, area.height()));
    ui.painter().image(
        a.volume_bar.id(),
        fill,
        Rect::from_min_max(Pos2::ZERO, pos2(fraction, 1.)),
        Color32::WHITE,
    );
    (
        value,
        enabled && (response.drag_stopped() || response.clicked()),
    )
}

#[derive(Default)]
pub struct GameMenu {
    pub open: bool,
    confirm_new: Option<bool>,
    settings: bool,
    draft: Option<super::preferences::Preferences>,
    initiative: bool,
}
impl GameMenu {
    pub fn show(
        &mut self,
        ctx: &Context,
        a: &Art,
        audio: &mut Audio,
        g: &mut GameState,
        c: &ContentRegistry,
        prefs: &mut super::preferences::Preferences,
    ) -> Option<MenuAction> {
        use super::management::PointerEnter;
        let mut chosen = None;
        if self.draft.is_none() {
            self.draft = Some(*prefs);
            self.initiative = g.ship_initiative();
        }
        let mut close = false;
        if self.settings {
            let (accept, exit, audio) = self.draft.as_mut().unwrap().screen(
                ctx,
                a,
                &mut self.initiative,
                g.empires()[&g.player_empire()].ship_rules == ShipRules::Tactical,
            );
            if accept || exit {
                self.settings = false;
            }
            close = exit;
            if audio {
                return Some(MenuAction::Audio);
            }
        } else {
            let pending = self.confirm_new;
            let modal = Modal::new("strategic game menu".into())
                .frame(Frame::NONE)
                .backdrop_color(Color32::TRANSPARENT)
                .show(ctx, |ui| {
                    let size = a.game_menu.size_vec2();
                    let scale = (ctx.screen_rect().height() / 480.).clamp(1., 1.8);
                    let (rect, _) = ui.allocate_exact_size(size * scale, Sense::hover());
                    let p = Panel::new(rect, size);
                    picture(ui, &a.game_menu, rect);
                    for (i, (x, y, label)) in [
                        (40., 43., "Save"),
                        (147., 43., "Load"),
                        (40., 88., "New Game"),
                        (147., 88., "Quit"),
                        (40., 307., "Settings"),
                        (151., 307., "Return"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let size = a.game_keys[i][0].size_vec2();
                        let rect = p.area(x, y, size.x, size.y);
                        if pending.is_some() {
                            crate::chrome::keys::paint(ui.painter(), rect, label, 0, false, 0.);
                        } else if face(ui, rect, rect, &a.game_keys[i], label).activated()
                            || ui.input_mut(|v| {
                                v.consume_key(
                                    Modifiers::NONE,
                                    [Key::S, Key::L, Key::N, Key::Q, Key::O, Key::R][i],
                                )
                            })
                        {
                            audio.cue(40);
                            match i {
                                0 => chosen = Some(MenuAction::Slots(true)),
                                1 => chosen = Some(MenuAction::Slots(false)),
                                2 => self.confirm_new = Some(true),
                                3 => self.confirm_new = Some(false),
                                4 => self.settings = true,
                                _ => close = true,
                            }
                        }
                    }
                    for (label, y) in [("Music", 168.), ("Sound FX", 233.)] {
                        let rect = p.area(61., y, 154., 22.);
                        crate::chrome::inscriptions::glass(
                            ui.painter(),
                            rect,
                            label,
                            rect.height() * 0.88,
                        );
                    }
                    for (music, y) in [(true, 194.), (false, 216.)] {
                        let area = p.area(62., y, 155., 12.);
                        let label = if music {
                            "Music volume"
                        } else {
                            "Sound volume"
                        };
                        let value = audio.volume(music);
                        let (volume, adjusted) =
                            volume_bar(ui, a, area, label, value, pending.is_none());
                        if value != volume {
                            audio.set_volume(music, if volume <= 5 { 0 } else { volume });
                        }
                        if !music && adjusted {
                            audio.cue(40);
                        }
                    }
                });
            close |= pending.is_none() && modal.should_close();
        }
        if let Some(new) = self.confirm_new {
            let (title, detail) = if new {
                (
                    "Start a new game?",
                    "Your current map stays available until launch.",
                )
            } else {
                ("Save the current game and quit?", "")
            };
            let answer = super::management::game_question(ctx, a, title, detail);
            if answer == Some(true) {
                if new {
                    chosen = Some(MenuAction::Setup);
                } else {
                    chosen = Some(MenuAction::Quit);
                }
                close = true;
            }
            if answer.is_some() {
                self.confirm_new = None;
            }
        }
        if close && let Err(e) = self.finish(g, c, prefs) {
            return Some(MenuAction::Notice(e));
        }
        chosen
    }

    pub fn staged_game(
        &self,
        game: &GameState,
        content: &ContentRegistry,
    ) -> Result<Option<GameState>, String> {
        if self.draft.is_none() || self.initiative == game.ship_initiative() {
            return Ok(None);
        }
        let mut next = game.clone();
        next.apply_command(
            content,
            game.player_empire(),
            PlayerCommand::ShipInitiative(self.initiative),
        )
        .map_err(|e| e.to_string())?;
        Ok(Some(next))
    }

    pub fn finish(
        &mut self,
        g: &mut GameState,
        c: &ContentRegistry,
        prefs: &mut super::preferences::Preferences,
    ) -> Result<(), String> {
        if let Some(draft) = self.draft {
            let staged = self.staged_game(g, c)?;
            if draft != *prefs
                && let Err(e) = draft.write()
            {
                return Err(format!("Save settings: {e}"));
            }
            *prefs = draft;
            if let Some(next) = staged {
                *g = next;
            }
            self.draft = None;
            self.open = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_action_follows_the_committed_project_after_reload() {
        let c = ContentRegistry::load(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"),
        )
        .unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 42,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let player = g.player_empire();
        let home = g
            .colonies()
            .values()
            .find(|col| col.owner == player)
            .unwrap()
            .id;
        let start = g.turn();
        assert_eq!(TurnAction::next(&g, &c), TurnAction::Research);
        let tech_id = c
            .techs()
            .values()
            .find(|tech| g.empires()[&player].can_research(&c, tech))
            .unwrap()
            .id
            .clone();
        g.apply_command(&c, player, PlayerCommand::SelectResearch { tech_id })
            .unwrap();
        g.apply_command(
            &c,
            player,
            PlayerCommand::SetBuildQueue {
                colony_id: home,
                queue: vec![],
            },
        )
        .unwrap();
        assert_eq!(TurnAction::next(&g, &c), TurnAction::Production(home));
        for project in ["housing", "trade_goods"] {
            g.apply_command(
                &c,
                player,
                PlayerCommand::SetBuildQueue {
                    colony_id: home,
                    queue: vec![BuildItem::Project(project.into())],
                },
            )
            .unwrap();
            g = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            assert_eq!(TurnAction::next(&g, &c), TurnAction::End);
            assert_eq!(g.turn(), start);
        }
    }
}
