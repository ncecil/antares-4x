//! Retained news cards. Only the last ordinary story acknowledges a GNN batch.
use super::{
    art::{Art, PanelArt, SceneFade, picture},
    audio::Audio,
    endgame::Film,
    preferences::Preferences,
    reports::acknowledge,
};
use antares_sim::*;
use eframe::egui::*;
use std::time::Duration;

struct Stage {
    rect: Rect,
    scale: f32,
}
impl Stage {
    fn new(full: Rect) -> Self {
        let scale = (full.width() / 640.).min(full.height() / 480.);
        Self {
            rect: Rect::from_center_size(full.center(), vec2(640., 480.) * scale),
            scale,
        }
    }
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(
            self.rect.min + vec2(x, y) * self.scale,
            vec2(w, h) * self.scale,
        )
    }
}

struct Caption {
    lines: Vec<String>,
    line_height: f32,
    per_page: usize,
    color: Color32,
    broadcast: bool,
}
impl Caption {
    fn new(ui: &Ui, s: &Stage, a: &Art, text: &str, silent: bool, raid: bool) -> Self {
        let broadcast = !silent && !raid;
        let font = if broadcast {
            &a.text.news
        } else {
            &a.text.large
        };
        let size = if broadcast {
            font.native_height()
        } else if silent {
            16.
        } else {
            19.
        };
        let width = if silent { 332. } else { 550. };
        let color = if silent {
            Color32::from_rgb(211, 223, 235)
        } else if raid {
            Color32::from_rgb(255, 190, 117)
        } else {
            Color32::WHITE
        };
        let lines = font.lines(ui.painter(), text, size * s.scale, width * s.scale);
        Self {
            lines,
            line_height: size + 1.,
            per_page: if silent {
                10
            } else if raid {
                6
            } else {
                4
            },
            color,
            broadcast,
        }
    }
    fn pages(&self) -> usize {
        self.lines.len().max(1).div_ceil(self.per_page)
    }
    fn visible(&self, page: usize) -> &[String] {
        let start = page * self.per_page;
        &self.lines[start..self.lines.len().min(start + self.per_page)]
    }
    fn paint(&self, ui: &Ui, s: &Stage, a: &Art, rect: Rect, page: usize) {
        for (i, line) in self.visible(page).iter().enumerate() {
            let line_height = self.line_height * s.scale;
            let bounds = Rect::from_min_size(
                rect.min + vec2(0., i as f32 * line_height),
                vec2(rect.width(), line_height),
            );
            if self.broadcast {
                a.text.news.paint_ink(
                    ui.painter(),
                    bounds,
                    line,
                    line_height - s.scale,
                    Some(Color32::BLACK),
                    Align::Center,
                );
            } else {
                a.text.large.paint_plain(
                    ui.painter(),
                    bounds,
                    line,
                    line_height - s.scale,
                    self.color,
                    Align::Center,
                );
            }
        }
    }
}

fn text_box(ui: &Ui, s: &Stage, a: &Art, caption: &Caption, page: usize, title: &str) -> Rect {
    let height = caption.visible(page).len() as f32 * caption.line_height;
    let body = (height + 14.).max(28.);
    let y = (480. - 85. - body) / 2.;
    let fill = s.at(135., y + 5., 370., body + 75.);
    ui.painter()
        .rect_filled(fill, 0., Color32::from_rgb(16, 20, 28));
    for row in (0..(body + 75.) as usize).step_by(3) {
        let band = s.at(135., y + 5. + row as f32, 370., 1.);
        ui.painter()
            .rect_filled(band, 0., Color32::from_rgb(23, 27, 36));
    }
    picture(ui, &a.textbox[0], s.at(130., y, 380., 42.));
    ui.painter().image(
        a.textbox[1].id(),
        s.at(130., y + 42., 380., body),
        Rect::from_min_max(Pos2::ZERO, pos2(1., body / 373.)),
        Color32::WHITE,
    );
    picture(ui, &a.textbox[2], s.at(130., y + 42. + body, 380., 43.));
    crate::lettering::header(
        ui.painter(),
        s.at(140., y + 9., 360., 30.),
        title,
        19. * s.scale,
    );
    caption.paint(
        ui,
        s,
        a,
        s.at(154., y + 42. + (body - height) / 2., 332., height),
        page,
    );
    s.at(288., y + body + 58., 108., 19.)
}

pub fn strategic_notice(ctx: &Context, a: &Art, title: &str, body: &str) -> bool {
    let modal = Modal::new("strategic help".into())
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(ctx.screen_rect().size(), Sense::hover());
            let stage = Stage::new(rect);
            let mut caption = Caption::new(ui, &stage, a, body, true, false);
            caption.per_page = 18;
            let id = ui.id().with(("notice page", title, body));
            let page = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
            let key = text_box(ui, &stage, a, &caption, page, title);
            let more = page + 1 < caption.pages();
            let label = if more { "Next" } else { "Continue" };
            let advance = crate::management::metal_action(ui, a, key, label, true).clicked()
                || crate::endgame::fresh_key(ui, Key::Enter);
            if advance {
                ui.data_mut(|d| {
                    if more {
                        d.insert_temp(id, page + 1)
                    } else {
                        d.remove::<usize>(id)
                    }
                });
            }
            advance && !more
        });
    modal.inner || modal.should_close()
}
pub fn established(ui: &mut Ui, a: &Art, name: &str) -> bool {
    let stage = Stage::new(ui.max_rect());
    let mut caption = Caption::new(
        ui,
        &stage,
        a,
        &format!("{name} is ready for production orders."),
        true,
        false,
    );
    caption.color = Color32::LIGHT_GREEN;
    let key = text_box(ui, &stage, a, &caption, 0, "Colony established");
    crate::management::metal_action(ui, a, key, "Continue", true).clicked()
        || super::endgame::fresh_key(ui, Key::Enter)
        || super::endgame::fresh_key(ui, Key::Escape)
}

fn studio(ui: &Ui, s: &Stage, frames: &[TextureHandle], raid: bool, tick: usize) {
    let repeat = if raid { 25.min(frames.len() - 1) } else { 0 };
    let frame = if tick < frames.len() {
        tick
    } else {
        repeat + (tick - repeat) % (frames.len() - repeat)
    };
    picture(ui, &frames[frame], s.rect);
}

#[derive(Default)]
pub struct News {
    fade: SceneFade,
    story: usize,
    showing_story: bool,
    prior_headline: bool,
    page: usize,
    start: Option<f64>,
    film: Option<Result<Film, String>>,
}
impl News {
    pub fn current<'a>(&self, g: &'a GameState) -> Option<&'a Report> {
        let first = g.pending_news()?;
        if first.incursion {
            Some(first)
        } else {
            g.queued_news().get(self.story)
        }
    }
    fn raid_film(
        &mut self,
        ui: &Ui,
        stage: &Stage,
        a: &Art,
        audio: &mut Audio,
        report: &Report,
    ) -> bool {
        a.panel(ui, PanelArt::RaidFrame, stage.at(166., 122., 313., 237.));
        let film = self.film.get_or_insert_with(|| {
            Film::open(&a.data_dir, "ANATKFIN.LBX", audio).map_err(|e| e.to_string())
        });
        if let Ok(f) = film {
            match f.draw_in(ui, stage.at(176., 136., 288., 208.)) {
                Ok(true) => return true,
                Ok(false) => (),
                Err(e) => {
                    audio.stop_movie();
                    *film = Err(e.to_string());
                }
            }
        }
        if let Err(reason) = film {
            let diagnostic = Caption::new(
                ui,
                stage,
                a,
                &format!("ANATKFIN.LBX: {reason}"),
                false,
                true,
            );
            diagnostic.paint(ui, stage, a, stage.at(176., 180., 288., 180.), 0);
        }
        let warning = Caption::new(ui, stage, a, &report.message, false, true);
        let height = warning.visible(0).len() as f32 * warning.line_height;
        let bounds = stage.at(45., 365., 550., height);
        ui.painter().rect_filled(
            bounds.expand(4. * stage.scale),
            0.,
            Color32::from_black_alpha(205),
        );
        warning.paint(ui, stage, a, bounds, 0);
        ui.input(|i| {
            i.pointer.any_released()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
        })
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut Audio,
        prefs: &Preferences,
    ) -> Option<PlayerCommand> {
        let report = self.current(g)?;
        let script = installed_story(a, g, report);
        let silent = !report.incursion && (!prefs.gnn || !is_bulletin(report) || script.is_none());
        let headline = !silent && !report.incursion && !self.showing_story;
        let full = ctx.screen_rect();
        let stage = Stage::new(full);
        let now = ctx.input(|i| i.time);
        let elapsed = now - *self.start.get_or_insert(now);
        let (done, pages) = Area::new(Id::new("turn news"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                ui.set_min_size(full.size());
                if report.scene == Some(NewsScene::RaidMovie) {
                    return (self.raid_film(ui, &stage, a, audio, report), 1);
                }
                let text = if headline {
                    let variant = (report.turn as usize + self.story) % 4;
                    a.news_scripts[usize::from(self.prior_headline) * 4 + variant].clone()
                } else if report.incursion {
                    let index = match report.scene {
                        Some(NewsScene::RaidRoom { returning, variant }) => {
                            usize::from(returning) * 4 + usize::from(variant % 4)
                        }
                        _ => report.turn as usize % 4,
                    };
                    a.antaran_threats[index].clone()
                } else {
                    script.clone().unwrap_or_else(|| report.message.clone())
                };
                let caption = Caption::new(ui, &stage, a, &text, silent, report.incursion);
                self.page = self.page.min(caption.pages() - 1);
                if silent {
                    let title = match report.target {
                        Destination::System(id) if !is_bulletin(report) => g
                            .stars()
                            .get(&id)
                            .map(|s| s.name.as_str())
                            .unwrap_or(&a.news_title),
                        _ => &a.news_title,
                    };
                    let key = text_box(ui, &stage, a, &caption, self.page, title);
                    // The whole card owns acknowledgement. Light only the visible key.
                    let inside = ui.rect_contains_pointer(key);
                    let down = inside && ui.input(|i| i.pointer.primary_down());
                    let hover = crate::chrome::keys::hover_strength(
                        ui.ctx(),
                        ui.id().with("news continue"),
                        inside && !down && ui.is_enabled(),
                    );
                    crate::chrome::keys::paint(
                        ui.painter(),
                        key,
                        "Continue",
                        if down { 3 } else { 0 },
                        ui.is_enabled(),
                        hover,
                    );
                } else {
                    ui.painter().rect_filled(full, 0., Color32::BLACK);
                    let frames = if report.incursion {
                        &a.antaran_room
                    } else {
                        &a.newsroom
                    };
                    let mut tick = 0;
                    if prefs.animations {
                        tick = (elapsed * 12.) as usize + usize::from(report.incursion);
                        ctx.request_repaint_after(Duration::from_millis(80));
                    }
                    studio(ui, &stage, frames, report.incursion, tick);
                    if !headline
                        && !report.incursion
                        && let Some(pic) =
                            story_picture(c, report).and_then(|n| a.news_pictures.get(n))
                    {
                        picture(ui, pic, stage.at(320., 14., 157., 125.));
                    }
                    let h = caption.visible(self.page).len() as f32 * caption.line_height;
                    let bounds = if caption.broadcast {
                        let centered = if h > 60. {
                            h + 14.
                        } else if h > 18. {
                            h - 4.
                        } else {
                            h
                        };
                        stage.at(55., 445. - centered / 2., 550., h)
                    } else {
                        stage.at(45., (445. - h / 2.).min(475. - h), 550., h)
                    };
                    caption.paint(ui, &stage, a, bounds, self.page);
                }
                let id = (
                    "news card",
                    report.turn,
                    self.story,
                    headline,
                    self.page,
                    report.incursion,
                );
                let done = acknowledge(
                    ui,
                    full,
                    id,
                    if silent {
                        "Close news report"
                    } else {
                        "Acknowledge broadcast"
                    },
                ) || silent
                    && (super::endgame::fresh_key(ui, Key::Escape)
                        || ui.input(|i| i.pointer.secondary_released()));
                if silent && done {
                    audio.cue(41);
                }
                let last_card = !headline
                    && self.page + 1 == caption.pages()
                    && (report.incursion || self.story + 1 == g.queued_news().len());
                let done = if silent {
                    done
                } else {
                    let finished = self
                        .fade
                        .paint(ui, full, last_card && done, prefs.animations);
                    if last_card { finished } else { done }
                };
                (done, caption.pages())
            })
            .inner;
        if !done {
            return None;
        }
        ctx.request_repaint();
        if self.page + 1 < pages {
            self.page += 1;
            return None;
        }
        self.page = 0;
        if headline {
            self.prior_headline = true;
            self.showing_story = true;
            return None;
        }
        if !report.incursion && self.story + 1 < g.queued_news().len() {
            self.story += 1;
            self.showing_story = false;
            return None;
        }
        if report.scene == Some(NewsScene::RaidMovie) {
            audio.stop_movie();
        }
        *self = Self::default();
        Some(if report.incursion {
            PlayerCommand::AcknowledgeNews
        } else {
            PlayerCommand::AcknowledgeBroadcast
        })
    }
}

pub fn is_bulletin(report: &Report) -> bool {
    matches!(
        report.scene,
        Some(
            NewsScene::Bulletin { .. }
                | NewsScene::Expansion
                | NewsScene::AntaranVictory
                | NewsScene::Orion
                | NewsScene::Event(_)
        )
    ) || legacy_supernova(report).is_some()
}

fn legacy_supernova(report: &Report) -> Option<(usize, std::collections::BTreeMap<u8, String>)> {
    if !matches!(report.target, Destination::System(_)) {
        return None;
    }
    match &report.scene {
        None => {}
        Some(NewsScene::Event(id)) if id == "supernova" => {}
        _ => return None,
    }
    // The legacy warning stores all three installed operands in its frozen summary.
    let (star, forecast) = report
        .message
        .strip_prefix("Supernova · ")?
        .split_once(" · ")?;
    let (rp, forecast) = forecast.split_once(" RP still needed · ")?;
    let (_, forecast) = forecast.split_once(" RP/turn from local scientists · ")?;
    let (turns, _) = forecast.split_once(" turns until detonation.")?;
    let fields = [
        (0x8b, star.to_owned()),
        (0x81, turns.parse::<u32>().ok()?.to_string()),
        (0x82, rp.parse::<u32>().ok()?.to_string()),
    ];
    Some((104 + report.turn as usize % 2, fields.into()))
}
fn expand_script(script: &str, fields: &std::collections::BTreeMap<u8, String>) -> Option<String> {
    if script.is_empty() {
        return None;
    }
    let mut body = String::new();
    for ch in script.chars() {
        match ch as u32 {
            0x83 | 0x84 => {
                if fields.get(&(ch as u8 - 2))? != "1" {
                    body.push('s');
                }
            }
            0x8f | 0x91 => body.push_str("the "),
            0x80..=0x92 => body.push_str(fields.get(&(ch as u8))?),
            _ => body.push(ch),
        }
    }
    if let Some(first) = body.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    Some(body)
}
pub fn installed_story(a: &Art, g: &GameState, r: &Report) -> Option<String> {
    if let Some((entry, fields)) = legacy_supernova(r) {
        return expand_script(a.news_scripts.get(entry)?, &fields);
    }
    let site = match &r.scene {
        Some(NewsScene::Bulletin { entry, fields }) => {
            return expand_script(a.news_scripts.get(*entry)?, fields);
        }
        Some(NewsScene::Cache(50)) => 0,
        Some(NewsScene::Cache(100)) => 1,
        Some(NewsScene::Splinter) => 2,
        Some(NewsScene::Rescue(id)) => {
            let name = &a.officer_names.get(id.0 as usize)?.0;
            let room = g
                .officers()
                .get(id)
                .is_some_and(|o| o.owner == Some(g.player_empire()));
            return Some(a.officer_labels[if room { 584 } else { 585 }].replace("%s", name));
        }
        // Early saves store only the award and its system. Require the complete original payload.
        None => {
            let Destination::System(star) = r.target else {
                return None;
            };
            let detail = r
                .message
                .strip_prefix(&g.stars().get(&star)?.name)?
                .strip_prefix(" · ")?;
            match detail {
                "Recovered 50 BC" => 0,
                "Recovered 100 BC" => 1,
                s if s.starts_with("Splinter colony joined with ") => 2,
                _ => return None,
            }
        }
        Some(NewsScene::Expansion) => {
            let (name, n) = r.message.split_once(" now controls ")?;
            let n = n.strip_suffix(" settled systems")?.parse::<u32>().ok()?;
            return expand_script(
                &a.news_scripts[128],
                &[(0x90, name.into()), (0x81, n.to_string())].into(),
            );
        }
        Some(NewsScene::AntaranVictory) => {
            return expand_script(
                &a.news_scripts[140],
                &[(0x90, g.empires().get(&g.antarans().victor?)?.name.clone())].into(),
            );
        }
        _ => return None,
    };
    a.site_labels.get(site).cloned()
}
fn story_picture(c: &ContentRegistry, report: &Report) -> Option<usize> {
    if let Some((entry, _)) = legacy_supernova(report) {
        return Some((entry - 8) / 4);
    }
    match &report.scene {
        Some(NewsScene::Bulletin { entry, .. }) => entry.checked_sub(8).map(|n| n / 4),
        Some(NewsScene::Event(id)) => c
            .events
            .iter()
            .find(|r| &r.id == id && r.slot < 30)
            .map(|r| r.slot),
        Some(NewsScene::Expansion) => Some(30),
        Some(NewsScene::Orion) => Some(32),
        Some(NewsScene::AntaranVictory) => Some(33),
        // Old saves predate typed illustrations. Match a complete catalog label.
        None => report.message.split_once(" · ").and_then(|(label, _)| {
            c.events
                .iter()
                .find(|r| r.name == label && r.slot < 30)
                .map(|r| r.slot)
        }),
        _ => None,
    }
}

#[cfg(test)]
mod script_tests {
    use super::*;
    #[test]
    fn installed_script_uses_frozen_fields_and_requires_every_operand() {
        let mut fields = [(0x81, "1".into()), (0x90, "Meklar".into())].into();
        let script = "\u{8f}\u{90} recovered \u{81} unit\u{83}.";
        assert_eq!(
            expand_script(script, &fields).as_deref(),
            Some("The Meklar recovered 1 unit.")
        );
        fields.insert(0x81, "2".into());
        assert_eq!(
            expand_script(script, &fields).as_deref(),
            Some("The Meklar recovered 2 units.")
        );
        fields.remove(&0x90);
        assert!(expand_script(script, &fields).is_none());
    }

    #[test]
    fn legacy_supernova_uses_the_frozen_forecast_and_rejects_missing_operands() {
        let mut report = Report {
            incursion: false,
            scene: None,
            turn: 5,
            target: Destination::System(StarId(1)),
            message: "Supernova · Vega · 50 RP still needed · 5 RP/turn from local scientists · 10 turns until detonation.".into(),
        };
        let (entry, fields) = legacy_supernova(&report).unwrap();
        assert_eq!(entry, 105);
        assert_eq!(fields[&0x8b], "Vega");
        assert_eq!(fields[&0x81], "10");
        assert_eq!(fields[&0x82], "50");
        assert!(is_bulletin(&report));
        report.message = "Supernova · Vega".into();
        assert!(!is_bulletin(&report));
    }
}
