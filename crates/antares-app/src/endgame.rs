use super::{
    art::{ACCENT, AMBER, Art, PanelArt, fitted},
    audio::Audio,
    campaign::MenuAction,
    hall::Hall,
};
use antares_sim::*;
use eframe::egui::*;
use std::{io, path::Path, time::Instant};

pub fn council(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
) -> (Option<PlayerCommand>, Option<MenuAction>) {
    let m = g.council().meeting.as_ref().unwrap();
    let name = |id| &g.empires()[&id].name;
    let mut command = None;
    let mut menu = None;
    CentralPanel::default().show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading("Galactic Council");
            ui.label(format!("Stardate {:.1}", g.stardate()));
            if ui.button("Save campaign").clicked() {
                menu = Some(MenuAction::Save);
            }
        });
        ui.separator();
        ui.columns(2, |cols| {
            let left = &mut cols[0];
            let width = left.available_width();
            let (rect, _) = left.allocate_exact_size(
                vec2(width, (width * 0.75).min(left.available_height() - 72.)),
                Sense::hover(),
            );
            let scale = (rect.width() / 640.).min(rect.height() / 480.);
            let room = Rect::from_center_size(rect.center(), vec2(640., 480.) * scale);
            super::art::picture(left, &a.panels[&PanelArt::Council], room);
            let delegate = |id: EmpireId,
                            base: usize,
                            stride: usize,
                            seat: usize,
                            position: Vec2| {
                let race = g.empires()[&id].race(c);
                if let Some(tex) = a.mod_portraits.get(&race.id) {
                    let size = if base == 0 { 45. } else { 100. };
                    fitted(
                        left,
                        tex,
                        Rect::from_min_size(room.min + position * scale, Vec2::splat(size * scale)),
                    );
                } else if let Some(race) = race.original_index
                    && race < 13
                {
                    let tex = &a.council_delegates[base + stride * race + seat];
                    super::art::picture(
                        left,
                        tex,
                        Rect::from_min_size(room.min + position * scale, tex.size_vec2() * scale),
                    );
                }
            };
            let seats = [
                vec2(44., 96.),
                vec2(520., 100.),
                vec2(143., 148.),
                vec2(444., 149.),
                vec2(215., 169.),
                vec2(377., 168.),
            ];
            let mut members: Vec<_> = m
                .ballots
                .iter()
                .filter(|b| !m.nominees.contains(&b.voter))
                .map(|b| (b.voter, b.votes))
                .collect();
            if !m.voted && !m.nominees.contains(&g.player_empire()) {
                members.push((g.player_empire(), m.human_votes));
            }
            members.sort_by_key(|(id, votes)| (std::cmp::Reverse(*votes), *id));
            for (i, ((id, _), pos)) in members.into_iter().zip(seats).enumerate() {
                delegate(id, 0, 6, i, pos);
            }
            for (i, id) in m.nominees.into_iter().enumerate() {
                delegate(id, 78, 2, i, vec2(115. + 205. * i as f32, 225.));
            }
            left.horizontal_wrapped(|ui| {
                for (id, total) in m.nominees.into_iter().zip(m.tally) {
                    ui.colored_label(ACCENT, format!("{}   {total} votes", name(id)));
                }
            });
            let ui = &mut cols[1];
            ScrollArea::vertical().show(ui, |ui| {
                ui.heading(if m.voted {
                    "Council ruling"
                } else {
                    "Cast your ballot"
                });
                ui.label(format!(
                    "Election requires {} of {} votes.",
                    m.threshold(),
                    m.total
                ));
                ui.separator();
                Grid::new("ballots").striped(true).show(ui, |ui| {
                    for s in ["Delegate", "Votes", "Ballot"] {
                        ui.strong(s);
                    }
                    ui.end_row();
                    for b in &m.ballots {
                        ui.label(name(b.voter));
                        ui.label(b.votes.to_string());
                        ui.label(b.choice.map_or("Abstain", |i| name(i)));
                        ui.end_row();
                    }
                    if !m.voted {
                        ui.label(name(g.player_empire()));
                        ui.label(m.human_votes.to_string());
                        ui.colored_label(AMBER, "Your decision");
                        ui.end_row();
                    }
                });
                ui.separator();
                if !m.voted {
                    for nominee in m.nominees {
                        if ui.button(format!("Vote for {}", name(nominee))).clicked() {
                            command = Some(PlayerCommand::CastBallot(Some(nominee)));
                        }
                    }
                    if ui
                        .button("Abstain (Esc)")
                        .on_hover_text("Cast your votes for neither nominee.")
                        .clicked()
                        || ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
                    {
                        command = Some(PlayerCommand::CastBallot(None));
                    }
                } else {
                    if let Some(w) = m.winner() {
                        ui.colored_label(ACCENT, format!("{} is elected.", name(w)));
                        if ui
                            .button("Accept ruling")
                            .on_hover_text("Finish the campaign and calculate the score.")
                            .clicked()
                        {
                            command = Some(PlayerCommand::CouncilRuling(CouncilDecision::Accept));
                        }
                        if ui
                            .button("Refuse and fight")
                            .on_hover_text("The other governments consolidate against you.")
                            .clicked()
                        {
                            command = Some(PlayerCommand::CouncilRuling(CouncilDecision::Refuse));
                        }
                    } else {
                        ui.label("No nominee reached the threshold.");
                    }
                    if ui.button("Return to galaxy").clicked()
                        || ctx.input(|i| i.key_pressed(Key::Escape))
                    {
                        command = Some(PlayerCommand::CouncilRuling(CouncilDecision::Return));
                    }
                }
            });
        });
    });
    (command, menu)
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
        CentralPanel::default().show(ctx, |ui| {
            ui.heading(title(g, ending));
            ui.separator();
            if let Some(&file) = movies.get(self.index) {
                if self.film.is_none() && self.diagnostic.is_none() {
                    match Film::open(&a.data_dir, file, audio) {
                        Ok(f) => self.film = Some(f),
                        Err(e) => self.diagnostic = Some(format!("{file}: {e}")),
                    }
                }
                let mut next = false;
                ui.vertical_centered(|ui| {
                    if let Some(f) = &mut self.film {
                        match f.draw(ui) {
                            Ok(done) => next = done,
                            Err(e) => {
                                self.film = None;
                                self.diagnostic = Some(format!("Decode {file}: {e}"));
                            }
                        }
                    }
                    if let Some(err) = &self.diagnostic {
                        ui.colored_label(AMBER, err);
                        if ui.button("Retry film").clicked() {
                            self.diagnostic = None;
                        }
                    }
                    next |= ui.button("Skip film").clicked()
                        || ctx.input(|i| {
                            i.key_pressed(Key::Escape)
                                || i.key_pressed(Key::Space)
                                || i.key_pressed(Key::Enter)
                        });
                });
                if next {
                    self.index += 1;
                    self.film = None;
                    self.diagnostic = None;
                    audio.movie_audio(vec![]);
                    ctx.request_repaint();
                }
                return;
            }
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
