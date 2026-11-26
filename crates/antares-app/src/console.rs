use super::{art::*, audio::Audio, campaign::MenuAction};
use antares_sim::*;
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Game,
    Turn,
    Colonies,
    Planets,
    Fleets,
    ZoomIn,
    ZoomOut,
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
            Self::Turn => "Advance one turn (Space)",
            Self::Colonies => "Colonies (C) · Visit a colony or manage its production",
            Self::Planets => "Planets (P) · Survey worlds and send civilian ships",
            Self::Fleets => "Fleets (F) · Inspect ships and manage refits",
            Self::ZoomIn => "Zoom in · Click the map to center the preview, right-click to cancel",
            Self::ZoomOut => {
                "Zoom out · Click the map to center the preview, right-click to cancel"
            }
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
    let response = ui.interact(hit, ui.id().with(label), Sense::click());
    crate::feedback::hover(&response, label);
    let held = response.is_pointer_button_down_on() && response.contains_pointer();
    let tint = if ui.is_enabled() {
        Color32::WHITE
    } else {
        Color32::from_gray(120)
    };
    ui.painter()
        .image(frames[usize::from(held)].id(), painted, UV, tint);
    if response.has_focus() {
        ui.painter()
            .rect_stroke(hit, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    response.on_hover_text(label)
}

pub fn panels(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    active: bool,
) -> Option<(Control, Response)> {
    let w = ctx.screen_rect().width();
    let h = ctx.screen_rect().height();
    let mut control = None;
    SidePanel::right("command rail")
        .exact_width((h * 103. / 480.).clamp(110., w * 0.19))
        .resizable(false)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            control = ui.add_enabled_ui(active, |ui| rail(ui, g, c, a)).inner;
        });
    TopBottomPanel::bottom("command deck")
        .exact_height(h / 8.)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            if let Some(key) = ui.add_enabled_ui(active, |ui| deck(ui, a)).inner {
                control = Some(key);
            }
        });
    control
}

pub fn deck(ui: &mut Ui, a: &Art) -> Option<(Control, Response)> {
    use Control::*;
    let r = ui.max_rect();
    let p = Panel::new(r, vec2(537., 60.));
    ui.painter().image(
        a.console.id(),
        p.rect,
        console_uv([0., 420., 537., 480.]),
        Color32::WHITE,
    );
    let mut result = None;
    for (ctrl, entry, x, y, w, h, anchor) in [
        (Colonies, 3, 17., 14., 63., 38., 0.),
        (Planets, 4, 91., 14., 64., 38., 0.),
        (Fleets, 5, 167., 14., 64., 38., 0.),
        (ZoomIn, 6, 244., 8., 55., 16., 244.),
        (ZoomOut, 7, 244., 35., 55., 19., 244.),
        (Leaders, 8, 312., 15., 68., 37., 306.),
        (Races, 9, 386., 15., 68., 37., 306.),
        (Info, 10, 462., 15., 65., 37., 306.),
    ] {
        let hit = p.area(x, y, w, h);
        let frames = &a.console_keys[entry - 1];
        let size = frames[0].size_vec2();
        // Each irregular key's held picture spans its complete three-key group.
        let resp = ui
            .interact(hit, ui.id().with(entry), Sense::click())
            .on_hover_text(ctrl.help());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), ctrl.help()));
        let held = resp.is_pointer_button_down_on() && resp.contains_pointer();
        if held || matches!(ctrl, ZoomIn | ZoomOut) {
            picture(
                ui,
                &frames[usize::from(held)],
                p.area(
                    anchor,
                    if matches!(ctrl, ZoomIn | ZoomOut) {
                        y
                    } else {
                        5.
                    },
                    size.x,
                    size.y,
                ),
            );
        }
        if resp.has_focus() {
            ui.painter()
                .rect_stroke(hit, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
        }
        if resp.clicked() || resp.secondary_clicked() {
            result = Some((ctrl, resp));
        }
    }
    if !ui.is_enabled() {
        ui.painter()
            .rect_filled(p.rect, 0., Color32::from_black_alpha(115));
    }
    result
}

pub fn game_key(ui: &mut Ui, a: &Art, r: Rect) -> Response {
    // Stretch only the plain top rail on either side of the installed Game key.
    let unit = (r.height() / 420.).min(r.width() / 200.);
    let size = a.console_keys[0][0].size_vec2() * unit;
    let face_rect = Rect::from_center_size(r.center_top() + vec2(0., size.y * 0.5), size);
    for (area, uv) in [
        (
            Rect::from_min_max(r.min, pos2(face_rect.left(), r.top() + 20. * unit)),
            [0., 0., 244., 20.],
        ),
        (
            Rect::from_min_max(
                pos2(face_rect.right(), r.top()),
                pos2(r.right(), r.top() + 20. * unit),
            ),
            [310., 0., 537., 20.],
        ),
        (
            Rect::from_min_max(
                r.min + vec2(0., 20. * unit),
                pos2(r.left() + 18. * unit, r.bottom()),
            ),
            [0., 20., 18., 420.],
        ),
        (
            Rect::from_min_max(pos2(r.right() - 9. * unit, r.top() + 20. * unit), r.max),
            [528., 20., 537., 420.],
        ),
    ] {
        ui.painter()
            .image(a.console.id(), area, console_uv(uv), Color32::WHITE);
    }
    face(
        ui,
        face_rect,
        face_rect,
        &a.console_keys[0],
        Control::Game.help(),
    )
}

pub fn rail(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
) -> Option<(Control, Response)> {
    use Control::*;
    let p = Panel::new(ui.max_rect(), vec2(103., 480.));
    ui.painter().image(
        a.console.id(),
        p.rect,
        console_uv([537., 0., 640., 480.]),
        Color32::WHITE,
    );
    let fonts = &a.stock_fonts;
    let pulse = (ui.input(|i| i.time) * 12.) as usize % 9;
    let ink = |warn| {
        if warn {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(84));
            (&fonts.hud_warning[4 * pulse / 7], fonts.warning_outline)
        } else {
            (&fonts.hud, fonts.hud_outline)
        }
    };
    let line = |y, value: String, warn| {
        let rect = p.area(9., y, 67., 13.);
        let (font, outline) = ink(warn);
        font.paint_stock(
            ui.painter(),
            rect,
            &value,
            rect.height(),
            Some(outline),
            Align::Center,
        );
    };
    let split_count = |y, remaining: i64, total, outlined: bool| {
        let (font, outline) = ink(remaining < 0);
        let free = format!("{remaining:+}");
        let total = format!("({total})");
        let rect = p.area(9., y, 67., 13.);
        let width = font.width(&free, 1.).unwrap_or(1.);
        let rest = fonts.hud.width(&total, 1.).unwrap_or(1.);
        let gap = rect.height() * 4. / font.native_height();
        let height = rect.height().min((rect.width() - gap) / (width + rest));
        let x = rect.center().x - ((width + rest) * height + gap) / 2.;
        let free_rect =
            Rect::from_min_size(pos2(x, rect.top()), vec2(width * height, rect.height()));
        let total_rect = Rect::from_min_max(
            pos2(free_rect.right() + gap, rect.top()),
            rect.right_bottom(),
        );
        font.paint_stock(
            ui.painter(),
            free_rect,
            &free,
            height,
            outlined.then_some(outline),
            Align::Min,
        );
        fonts.hud.paint_stock(
            ui.painter(),
            total_rect,
            &total,
            height,
            outlined.then_some(fonts.hud_outline),
            Align::Min,
        );
    };
    line(27., format!("{:.1}", g.stardate()), false);
    let e = &g.empires()[&g.player_empire()];
    if let Ok(s) = g.empire_summary(c, e.id) {
        line(94., format!("{} BC", s.treasury), s.treasury < 0);
        line(106., format!("{:+} BC", s.net_income), s.net_income < 0);
        let cp = s.command_capacity - s.command_used;
        split_count(179., i64::from(cp), i64::from(s.command_capacity), false);
        line(253., format!("{:+}", s.food_net), s.food_net < 0);
        let free = i64::from(e.freight) - i64::from(s.freight_reserved) - i64::from(s.freight_used);
        split_count(328., free, i64::from(e.freight), true);
        if let Some(tech) = e.active_research.as_ref().and_then(|id| c.techs().get(id)) {
            let chance = breakthrough_chance(
                e.research_cost(c, tech),
                e.research_progress,
                s.research_per_turn,
            );
            if chance > 0 {
                line(374., format!("{chance}%"), false);
            }
            if let Some(turns) = s.active_research_turns {
                line(
                    388.,
                    a.system_labels[if turns == 1 { 225 } else { 226 }]
                        .replace("%d", &turns.to_string()),
                    false,
                );
            }
        }
        line(
            401.,
            if e.active_research.is_some() {
                format!("{} RP", s.research_per_turn)
            } else {
                "None".into()
            },
            false,
        );
        for (i, key) in [Treasury, Command, Food, Freighters, Research]
            .into_iter()
            .enumerate()
        {
            let hit = p.area(6., 47. + 74. * i as f32, 72., 72.);
            let help = if key == Research {
                e.active_research
                    .as_ref()
                    .and_then(|id| c.techs().get(id))
                    .map_or_else(|| key.help().into(), |t| format!("Research: {}", t.name))
            } else {
                key.help().into()
            };
            let resp = plate(ui, hit, i, &help).on_hover_text(help);
            if resp.clicked() || resp.secondary_clicked() {
                return Some((key, resp));
            }
        }
    }
    let rect = p.area(7., 441., 65., 26.);
    let resp = face(ui, rect, rect, &a.console_keys[1], Turn.help());
    (resp.clicked() || resp.secondary_clicked()).then_some((Turn, resp))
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
                            picture(ui, &a.game_keys[i][0], rect);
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
