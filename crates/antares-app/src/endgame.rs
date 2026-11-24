use super::{
    art::{AMBER, Art, Panel, PanelArt},
    audio::Audio,
    campaign::MenuAction,
    hall::Hall,
    management::{PointerEnter, metal_action},
};
use antares_sim::*;
use eframe::egui::*;
use std::{io, path::Path, time::Instant};

/// Keep the original scene intact and attach the remaster controls to its lower edge.
pub(super) fn stage(ui: &Ui, a: &Art) -> (Panel, Panel) {
    let full = ui.max_rect();
    let native = vec2(640., 512.);
    let size = native * (full.size() / native).min_elem();
    let page = Panel::new(Rect::from_center_size(full.center(), size), native);
    let rail = page.area(0., 480., 640., 32.);
    ui.painter().image(
        a.panels[&PanelArt::Score].id(),
        rail,
        Rect::from_min_max(pos2(0.008, 0.925), pos2(0.992, 0.993)),
        Color32::WHITE,
    );
    let controls = Panel::new(rail, vec2(640., 32.));
    ui.painter().rect_filled(
        controls.area(5., 3., 630., 26.),
        1.,
        Color32::from_rgb(21, 22, 20),
    );
    (
        Panel::new(page.area(0., 0., 640., 480.), vec2(640., 480.)),
        controls,
    )
}

pub(super) fn rail_text(ui: &Ui, a: &Art, rail: Panel, x: f32, width: f32, caption: &str) {
    a.fonts[2].paint(
        ui.painter(),
        rail.area(x, 4., width, 24.),
        caption,
        rail.rect.height() * 0.49,
        Color32::from_rgb(241, 201, 140),
    );
}

pub(super) fn saved(ctx: &Context) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|data| data.insert_temp(Id::new("endgame save feedback"), now));
    ctx.request_repaint();
}
pub(super) fn save_key(ui: &mut Ui, a: &Art, rail: Panel) -> bool {
    let now = ui.input(|i| i.time);
    let recent = ui
        .data(|d| d.get_temp::<f64>(Id::new("endgame save feedback")))
        .is_some_and(|time| now - time < 2.);
    if recent {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
    let key = metal_action(
        ui,
        a,
        rail.area(9., 4., 106., 24.),
        if recent { "Saved" } else { "Save campaign" },
        true,
    );
    activate(ui, &key) || ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S))
}

fn activate(ui: &Ui, hit: &Response) -> bool {
    hit.activated()
        && !ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
        })
}

pub(super) fn dialog_text(ui: &mut Ui, p: Panel, a: &Art, title: &str, body: &str) {
    let header = p.area(32., 27., 249., 37.);
    a.fonts[3].paint(ui.painter(), header, title, header.height() * 0.59, AMBER);
    let rect = p.area(36., 70., 241., 86.);
    let height = rect.height() / 4.6;
    if let Some(lines) = a.fonts[2].wrap(body, height, rect.width())
        && lines.len() <= 4
    {
        let top = rect.center().y - lines.len() as f32 * height * 0.58;
        for (i, line) in lines.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(rect.left(), top + i as f32 * height * 1.16),
                vec2(rect.width(), height),
            );
            a.fonts[2].paint(ui.painter(), r, line, height, Color32::WHITE);
        }
    } else {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
        inner.set_clip_rect(rect);
        ScrollArea::vertical().show(&mut inner, |ui| {
            ui.centered_and_justified(|ui| {
                ui.add(Label::new(RichText::new(body).size(height).color(Color32::WHITE)).wrap())
            });
        });
    }
    // The confirmation frame has open cutouts for its two original keys.
    ui.painter().rect_filled(
        p.area(69., 182., 176., 29.),
        1.,
        Color32::from_rgb(19, 20, 24),
    );
}

pub(super) fn fresh_key(ui: &Ui, key: Key) -> bool {
    ui.input(|i| !i.pointer.any_down() && i.events.iter().any(|e| matches!(e,
        Event::Key {key: k, pressed: true, repeat: false, modifiers: Modifiers::NONE, ..} if *k == key)))
}

fn films(ending: Ending, human: EmpireId) -> &'static [&'static str] {
    match ending {
        Ending::Antares(w) if w == human => &["ANWINFIN.LBX", "GENWINFN.LBX"],
        Ending::Council(w) if w == human => &["WININFIN.LBX", "GENWINFN.LBX"],
        Ending::Conquest(w) if w == human => &["GENWINFN.LBX"],
        _ => &["LOSERFIN.LBX"],
    }
}
fn title(g: &GameState, e: Ending) -> String {
    match e {
        Ending::Council(w) => format!("{} elected to rule the galaxy", g.empires()[&w].name),
        Ending::Conquest(w) => format!("{} wins by conquest", g.empires()[&w].name),
        Ending::Antares(_) => "Victory at Antares".into(),
        Ending::Surrender(to) => format!("Your empire surrendered to {}", g.empires()[&to].name),
        Ending::Defeat => "Your empire lost its last colony".into(),
    }
}
pub(super) struct Film {
    decoder: antares_assets::cinema::Movie,
    texture: Option<TextureHandle>,
    start: Instant,
}
impl Film {
    pub(super) fn open(dir: &Path, file: &str, audio: &mut Audio) -> io::Result<Self> {
        let (decoder, soundtrack) = antares_assets::cinema::Movie::open(dir, file)?;
        audio.movie_audio(soundtrack);
        Ok(Self {
            decoder,
            texture: None,
            start: Instant::now(),
        })
    }
    pub(super) fn draw(&mut self, ui: &mut Ui) -> io::Result<bool> {
        let width = ui
            .available_width()
            .min((ui.available_height() - 55.).max(1.) * 3.);
        let (rect, _) = ui.allocate_exact_size(vec2(width, width / 3.), Sense::hover());
        self.draw_in(ui, rect)
    }
    pub(super) fn draw_in(&mut self, ui: &Ui, rect: Rect) -> io::Result<bool> {
        let elapsed = self.start.elapsed();
        if self.decoder.finished(elapsed) {
            return Ok(true);
        }
        if self.decoder.advance(elapsed)? {
            let image = ColorImage::from_rgba_unmultiplied(self.decoder.size, &self.decoder.pixels);
            if let Some(t) = &mut self.texture {
                t.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(
                    ui.ctx()
                        .load_texture("ending", image, TextureOptions::LINEAR),
                );
            }
        }
        if let Some(t) = &self.texture {
            super::art::picture(ui, t, rect);
        }
        ui.ctx().request_repaint_after(self.decoder.period);
        Ok(false)
    }
}
#[derive(Default)]
pub struct Presentation {
    fade: super::art::SceneFade,
    index: usize,
    film: Option<Film>,
    diagnostic: Option<String>,
    hall: Option<Hall>,
    score: Option<crate::score::ScoreCard>,
}
impl Presentation {
    pub fn playing(&self, g: &GameState) -> bool {
        g.ending()
            .is_some_and(|e| self.index < films(e, g.player_empire()).len())
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut Audio,
        animations: bool,
    ) -> Option<MenuAction> {
        let ending = g.ending()?;
        let movies = films(ending, g.player_empire());
        let mut action = None;
        if let Some(&file) = movies.get(self.index) {
            CentralPanel::default()
                .frame(Frame::NONE.fill(Color32::BLACK))
                .show(ctx, |ui| {
                    if self.film.is_none() && self.diagnostic.is_none() {
                        match Film::open(&a.data_dir, file, audio) {
                            Ok(f) => self.film = Some(f),
                            Err(e) => self.diagnostic = Some(format!("{file}: {e}")),
                        }
                    }
                    let (stage, rail) = stage(ui, a);
                    let mut next = false;
                    if let Some(f) = &mut self.film {
                        let size = vec2(f.decoder.size[0] as f32, f.decoder.size[1] as f32);
                        let rect = Rect::from_center_size(
                            stage.rect.center(),
                            size * stage.rect.height() / 480.,
                        );
                        let draw = if self.fade.leaving() {
                            if let Some(t) = &f.texture {
                                super::art::picture(ui, t, rect);
                            }
                            Ok(false)
                        } else {
                            f.draw_in(ui, rect)
                        };
                        match draw {
                            Ok(done) => next = done,
                            Err(e) => {
                                audio.stop_movie();
                                self.film = None;
                                self.diagnostic = Some(format!("Decode {file}: {e}"));
                            }
                        }
                    }
                    if let Some(err) = &self.diagnostic {
                        a.fonts[3].paint(
                            ui.painter(),
                            stage.area(16., 185., 608., 44.),
                            err,
                            stage.rect.height() * 0.035,
                            AMBER,
                        );
                        if metal_action(
                            ui,
                            a,
                            stage.area(261., 235., 118., 26.),
                            "Retry film",
                            true,
                        )
                        .activated()
                        {
                            self.diagnostic = None;
                        }
                    } else {
                        // A press belongs to this film. Its release or keyboard auto-repeat
                        // cannot also skip the next film or acknowledge Score.
                        next |= ui.input(|i| {
                            i.pointer.any_pressed()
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
                        });
                    }
                    next |= ui
                        .push_id(("film control", self.index), |ui| {
                            metal_action(ui, a, rail.area(9., 4., 103., 24.), "Skip film", true)
                                .clicked()
                        })
                        .inner
                        || fresh_key(ui, Key::Escape);
                    rail_text(
                        ui,
                        a,
                        rail,
                        121.,
                        507.,
                        &format!(
                            "{}   /   Film {} of {}",
                            title(g, ending),
                            self.index + 1,
                            movies.len()
                        ),
                    );
                    if next && !self.fade.leaving() {
                        audio.stop_movie();
                    }
                    if self.fade.paint(ui, ui.max_rect(), next, animations) {
                        self.fade = Default::default();
                        self.index += 1;
                        self.film = None;
                        self.diagnostic = None;
                        ctx.request_repaint();
                    }
                });
            return None;
        }
        if let Some(hall) = &mut self.hall {
            if hall.show(ctx, a, c, Some(g.campaign_id()), animations) {
                audio.cue(41);
                return Some(MenuAction::Setup);
            }
            return None;
        }
        let card = self
            .score
            .get_or_insert_with(|| crate::score::ScoreCard::new(g, c, a));
        let mut submit = false;
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let (page, rail) = stage(ui, a);
                let hit = ui.interact(page.rect, ui.id().with("acknowledge score"), Sense::click());
                hit.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, "Continue to the Hall of Fame")
                });
                card.paint(ui, page, a, g);
                let save = save_key(ui, a, rail);
                let confirming =
                    metal_action(ui, a, rail.area(516., 4., 115., 24.), "Hall of Fame", true);
                if save {
                    action = Some(MenuAction::Save);
                }
                rail_text(ui, a, rail, 120., 388., &title(g, ending));
                if self.diagnostic.is_none() && !save {
                    submit = activate(ui, &confirming)
                        || fresh_key(ui, Key::Escape)
                        || fresh_key(ui, Key::Enter)
                            && (hit.hovered() || ui.input(|i| i.pointer.hover_pos().is_none()))
                        || hit.clicked_by(PointerButton::Primary)
                            && ui.input(|i| i.pointer.primary_released());
                }
            });
        if let Some(err) = &self.diagnostic {
            let answer = super::management::frame_dialog(
                ctx,
                a,
                "score profile write",
                vec2(460., 260.),
                |ui, p| {
                    dialog_text(ui, p, a, "Could not save the Hall", err);
                    if metal_action(ui, a, p.area(46., 178., 92., 28.), "Main menu", true)
                        .activated()
                    {
                        Some(false)
                    } else if metal_action(ui, a, p.area(170., 178., 92., 28.), "Retry", true)
                        .activated()
                    {
                        Some(true)
                    } else {
                        None
                    }
                },
            );
            if let Some(retry) = answer.inner {
                self.diagnostic = None;
                if retry {
                    submit = true;
                } else {
                    action = Some(MenuAction::Setup);
                }
            } else if answer.should_close() {
                self.diagnostic = None;
            }
        }
        if submit {
            match Hall::submit(g, c, card.score.total) {
                Ok(h) => {
                    self.hall = Some(h);
                    audio.cue(41);
                }
                Err(e) => {
                    self.diagnostic = Some(format!(
                        "{}: {e}",
                        super::audio::profile_dir().join("hall.json").display()
                    ))
                }
            }
        }
        action
    }
}
