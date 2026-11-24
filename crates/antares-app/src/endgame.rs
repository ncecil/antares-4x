use super::{
    art::{ACCENT, AMBER, Art, Panel, PanelArt, fitted},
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
    index: usize,
    film: Option<Film>,
    diagnostic: Option<String>,
    hall: Option<Hall>,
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
                        match f.draw_in(
                            ui,
                            Rect::from_center_size(
                                stage.rect.center(),
                                size * stage.rect.height() / 480.,
                            ),
                        ) {
                            Ok(done) => next = done,
                            Err(e) => {
                                audio.movie_audio(vec![]);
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
                    if next {
                        self.index += 1;
                        self.film = None;
                        self.diagnostic = None;
                        audio.movie_audio(vec![]);
                        ctx.request_repaint();
                    }
                });
            return None;
        }
        CentralPanel::default().show(ctx, |ui| {
            ui.heading(title(g, ending));
            ui.separator();
            if let Some(h) = &self.hall {
                ui.vertical_centered(|ui| {
                    h.show(ui);
                    if let Some(rank) = h.placement(g.campaign_id()) {
                        ui.colored_label(ACCENT, format!("Your campaign ranks {rank}."));
                    } else {
                        ui.label("Your campaign finished outside the current top ten.");
                    }
                    ui.add_space(12.);
                    if ui.button("Main menu").clicked() {
                        audio.cue(41);
                        action = Some(MenuAction::Setup);
                    }
                });
                return;
            }
            let s = g.game_score(c, g.player_empire());
            ui.columns(2, |cols| {
                let left = &mut cols[0];
                let width = left.available_width();
                let (rect, _) = left.allocate_exact_size(
                    vec2(width, (width * 0.75).min(left.available_height())),
                    Sense::hover(),
                );
                fitted(left, &a.panels[&PanelArt::Score], rect);
                let scale = (rect.width() / 640.).min(rect.height() / 480.);
                let center = rect.center() + vec2(0., 20.) * scale;
                let empire = &g.empires()[&g.player_empire()];
                if let Some(race) = a.ambassador(&empire.race(c)) {
                    fitted(
                        left,
                        race,
                        Rect::from_center_size(center, vec2(260., 175.) * scale),
                    );
                }
                left.painter().text(
                    center + vec2(0., 100.) * scale,
                    Align2::CENTER_CENTER,
                    &empire.name,
                    FontId::proportional(20. * scale),
                    Color32::WHITE,
                );
                left.painter().text(
                    center + vec2(0., 130.) * scale,
                    Align2::CENTER_CENTER,
                    s.total.to_string(),
                    FontId::proportional(25. * scale),
                    ACCENT,
                );
                let ui = &mut cols[1];
                ScrollArea::vertical().show(ui, |ui| {
                    ui.heading(format!("Campaign score   {}", s.total));
                    ui.label(format!(
                        "{}  ·  Stardate {:.1}",
                        g.empires()[&g.player_empire()].name,
                        g.stardate()
                    ));
                    Grid::new("score").striped(true).show(ui, |ui| {
                        for (item, n) in [
                            ("Surviving population".into(), s.population),
                            ("Time".into(), s.time),
                            (format!("Research fields ({})", s.fields), 3 * s.fields),
                            (format!("Hyper disciplines ({})", s.hyper), 5 * s.hyper),
                            (
                                format!("Eliminated empires ({})", s.eliminated),
                                50 * s.eliminated,
                            ),
                            (
                                format!("Captured population ({})", s.captives),
                                s.captive_points,
                            ),
                            ("Orion".into(), s.orion),
                            ("Council".into(), s.council),
                            ("Antares".into(), s.antares),
                            ("Subtotal".into(), s.subtotal),
                        ] {
                            ui.label(item);
                            ui.label(n.to_string());
                            ui.end_row();
                        }
                        ui.label("Race modifier");
                        ui.label(format!("{}%", s.modifier));
                        ui.end_row();
                    });
                    ui.separator();
                    if ui.button("Continue to Hall of Fame").clicked() {
                        audio.cue(41);
                        match Hall::submit(g, c) {
                            Ok(h) => self.hall = Some(h),
                            Err(e) => {
                                self.diagnostic = Some(format!(
                                    "Save Hall in {}: {e}",
                                    super::audio::profile_dir().display()
                                ))
                            }
                        };
                    }
                    if ui.button("Save ended campaign").clicked() {
                        action = Some(MenuAction::Save);
                    }
                    if let Some(err) = &self.diagnostic {
                        ui.colored_label(AMBER, err);
                        if ui.button("Return to main menu").clicked() {
                            action = Some(MenuAction::Setup);
                        }
                    }
                });
            });
        });
        action
    }
}
