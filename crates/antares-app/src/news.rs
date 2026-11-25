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
    bitmap: bool,
    color: Color32,
}
impl Caption {
    fn new(ui: &Ui, s: &Stage, a: &Art, text: &str, silent: bool, raid: bool) -> Self {
        let size = if silent { 16. } else { 19. };
        let width = if silent { 332. } else { 550. };
        let color = if silent {
            Color32::from_rgb(211, 223, 235)
        } else if raid {
            Color32::from_rgb(255, 190, 117)
        } else {
            Color32::from_rgb(106, 238, 72)
        };
        let text = text.replace(" · ", " - ");
        let wrapped = a.fonts[3].wrap(&text, size, width);
        let bitmap = wrapped.is_some();
        let lines = wrapped.unwrap_or_else(|| {
            ui.painter()
                .layout(
                    text,
                    FontId::proportional(size * s.scale),
                    color,
                    width * s.scale,
                )
                .rows
                .iter()
                .map(|row| row.text())
                .collect()
        });
        Self {
            lines,
            bitmap,
            line_height: size + 1.,
            per_page: if silent {
                10
            } else if raid {
                6
            } else {
                4
            },
            color,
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
            if self.bitmap {
                a.fonts[3].paint(
                    ui.painter(),
                    bounds,
                    line,
                    line_height - s.scale,
                    self.color,
                );
            } else {
                let font = FontId::proportional(line_height - s.scale);
                let center = bounds.center();
                ui.painter().text(
                    center + vec2(1., 1.),
                    Align2::CENTER_CENTER,
                    line,
                    font.clone(),
                    Color32::BLACK,
                );
                ui.painter()
                    .text(center, Align2::CENTER_CENTER, line, font, self.color);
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
    a.fonts[3].paint(
        ui.painter(),
        s.at(140., y + 9., 360., 30.),
        title,
        19. * s.scale,
        Color32::WHITE,
    );
    let key = s.at(288., y + body + 58., 108., 19.);
    let pressed = ui.input(|i| {
        i.pointer.primary_down() && i.pointer.interact_pos().is_some_and(|p| key.contains(p))
    });
    picture(
        ui,
        if pressed {
            &a.textbox_pressed
        } else {
            &a.textbox[3]
        },
        key,
    );
    caption.paint(
        ui,
        s,
        a,
        s.at(154., y + 42. + (body - height) / 2., 332., height),
        page,
    );
    key
}

pub fn strategic_notice(
    ctx: &Context,
    a: &Art,
    title: &str,
    body: &str,
    colonies: bool,
) -> (bool, bool) {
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
            let advance = if more {
                crate::management::metal_action(ui, a, key, "Next", true).clicked()
            } else {
                ui.interact(key, ui.id().with("close"), Sense::click())
                    .clicked()
            } || crate::endgame::fresh_key(ui, Key::Enter);
            if advance {
                ui.data_mut(|d| {
                    if more {
                        d.insert_temp(id, page + 1)
                    } else {
                        d.remove::<usize>(id)
                    }
                });
            }
            let inspect = colonies
                && crate::management::metal_action(
                    ui,
                    a,
                    Rect::from_center_size(
                        key.center() - vec2(key.width() * 0.93, 0.),
                        vec2(key.width() * 0.8, key.height()),
                    ),
                    "Colonies",
                    true,
                )
                .clicked();
            (advance && !more, inspect)
        });
    (
        modal.inner.0 || modal.should_close() || modal.inner.1,
        modal.inner.1,
    )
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
    ui.interact(key, ui.id().with("acknowledge settlement"), Sense::click())
        .clicked()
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
    page: usize,
    start: Option<f64>,
    film: Option<Result<Film, String>>,
}
impl News {
    fn raid_film(
        &mut self,
        ui: &Ui,
        stage: &Stage,
        a: &Art,
        audio: &mut Audio,
        report: &Report,
    ) -> bool {
        picture(
            ui,
            &a.panels[&PanelArt::RaidFrame],
            stage.at(166., 122., 313., 237.),
        );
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
        let first = g.pending_news()?;
        let report = if first.incursion {
            first
        } else {
            g.queued_news().get(self.story)?
        };
        let silent = !report.incursion && !prefs.gnn;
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
                    a.headlines[usize::from(self.story != 0) * 4 + variant].clone()
                } else if report.incursion {
                    let index = match report.scene {
                        Some(NewsScene::RaidRoom { returning, variant }) => {
                            usize::from(returning) * 4 + usize::from(variant % 4)
                        }
                        _ => report.turn as usize % 4,
                    };
                    format!("{}\n{}", a.antaran_threats[index], report.message)
                } else if let Some(NewsScene::Rescue(id)) = report.scene
                    && let Some((name, _)) = a.officer_names.get(id.0 as usize)
                    && let Destination::System(star) = report.target
                {
                    let mut message =
                        format!("Explorers at {} rescued {name}.", g.stars()[&star].name);
                    if g.officers()
                        .get(&id)
                        .is_some_and(|o| o.owner == Some(g.player_empire()))
                    {
                        message
                            .push_str(" You can now assign this officer from the Leaders screen.");
                    }
                    message
                } else {
                    report.message.clone()
                };
                let caption = Caption::new(ui, &stage, a, &text, silent, report.incursion);
                self.page = self.page.min(caption.pages() - 1);
                if silent {
                    text_box(ui, &stage, a, &caption, self.page, &a.news_title);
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
                    caption.paint(
                        ui,
                        &stage,
                        a,
                        stage.at(45., (445. - h / 2.).min(475. - h), 550., h),
                        self.page,
                    );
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

fn story_picture(c: &ContentRegistry, report: &Report) -> Option<usize> {
    match &report.scene {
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
