//! The chamber presents recorded ballots. Only a choice or a completed ruling issues an order.
use super::{
    art::{Art, Panel, fitted, picture, plate},
    campaign::MenuAction,
    endgame::{fresh_key, paint_stage_rail, rail_text, stage_layout},
    management::PointerEnter,
    reports::acknowledge,
};
use antares_sim::*;
use eframe::egui::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Phase {
    Introduction,
    Nomination,
    Vote(usize),
    Choose,
    Result,
    Ruling,
    Refusal,
    Tribute(usize),
}

#[derive(Default)]
pub struct Chamber {
    fade: crate::art::SceneFade,
    decision: Option<PlayerCommand>,
    start: Option<f64>,
    phase: Option<Phase>,
    speaker: Option<(usize, Result<Vec<TextureHandle>, String>)>,
}

struct Session<'a> {
    g: &'a GameState,
    c: &'a ContentRegistry,
    a: &'a Art,
    m: &'a Meeting,
    panel: Panel,
}
impl Session<'_> {
    fn name(&self, id: EmpireId) -> &str {
        self.g.empires()[&id].ruler()
    }
    fn message(&self, entry: usize, first: EmpireId, second: EmpireId, votes: u64) -> String {
        let mut line = String::new();
        for ch in self.a.council_messages[entry - 15].chars() {
            match ch {
                '\u{80}' => line.push_str(self.name(first)),
                '\u{84}' => line.push_str(self.name(second)),
                '\u{86}' | '\u{87}' => {
                    let id = if ch == '\u{86}' { first } else { second };
                    line.push_str(&self.g.empires()[&id].race(self.c).name);
                }
                '\u{82}' => line.push_str(&votes.to_string()),
                '\u{88}' => line.push_str(&format!("{:.1}", self.g.stardate())),
                _ => line.push(ch),
            }
        }
        line
    }
    fn text(&self, ui: &Ui, rect: Rect, label: &str, height: f32, color: Color32) {
        self.a.text.large.paint(
            ui.painter(),
            rect,
            label,
            height * self.panel.rect.height() / 480.,
            color,
        );
    }
    fn row(&self, ui: &mut Ui, phase: Phase, row: usize, label: &str, hint: &str) -> bool {
        let rect = self.panel.area(214., 408. + row as f32 * 21., 180., 21.);
        let hit = plate(ui, rect, (phase, row), label);
        hit.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, true, format!("{label}. {hint}"))
        });
        let color = if hit.hovered() || hit.has_focus() {
            Color32::WHITE
        } else {
            GOLD
        };
        self.a.text.large.paint_aligned(
            ui.painter(),
            rect.shrink2(vec2(3., 0.)),
            label.trim(),
            17. * self.panel.rect.height() / 480.,
            color,
            Align::Min,
        );
        hit.activated() && (!ui.input(|i| i.key_pressed(Key::Enter)) || fresh_key(ui, Key::Enter))
    }
    fn speaker(&self, phase: Phase, members: &[EmpireId]) -> Option<EmpireId> {
        match phase {
            Phase::Vote(i) => Some(self.m.ballots[i].voter),
            Phase::Choose => Some(self.g.player_empire()),
            Phase::Tribute(0) => self
                .m
                .nominees
                .into_iter()
                .find(|id| *id != self.g.player_empire()),
            Phase::Tribute(i) => members.get(i - 1).copied(),
            _ => None,
        }
    }
    fn tally(&self, ui: &Ui, phase: Phase) {
        let count = match phase {
            Phase::Introduction | Phase::Nomination => 0,
            Phase::Vote(i) => i + 1,
            _ => self.m.ballots.len(),
        };
        for (seat, id) in self.m.nominees.into_iter().enumerate() {
            let tally: u64 = self
                .m
                .ballots
                .iter()
                .take(count)
                .filter(|b| b.choice == Some(id))
                .map(|b| b.votes)
                .sum();
            self.text(
                ui,
                self.panel.area(8. + seat as f32 * 422., 22., 202., 23.),
                &format!("{tally} votes  {}", self.name(id)),
                15.,
                GOLD,
            );
        }
        self.text(
            ui,
            self.panel.area(214., 22., 212., 23.),
            &format!("{} of {} needed", self.m.threshold(), self.m.total),
            15.,
            GOLD,
        );
    }
    fn members(&self) -> Vec<EmpireId> {
        let mut members: Vec<_> = self
            .m
            .ballots
            .iter()
            .filter(|b| !self.m.nominees.contains(&b.voter))
            .map(|b| (b.voter, b.votes))
            .collect();
        if !self.m.voted && !self.m.nominees.contains(&self.g.player_empire()) {
            members.push((self.g.player_empire(), self.m.human_votes));
        }
        members.sort_by_key(|(id, votes)| (std::cmp::Reverse(*votes), *id));
        members.into_iter().map(|(id, _)| id).collect()
    }
}
const GOLD: Color32 = Color32::from_rgb(255, 181, 47);
// The original list maps the function-key family to Cancel. Plain F10 belongs
// to the shared audio settings and is consumed by the client before this view.
fn list_cancel(ui: &Ui) -> bool {
    fresh_key(ui, Key::Escape) || ui.input(|i| !i.pointer.any_down() && i.events.iter().any(|event| {
        matches!(event, Event::Key {key, modifiers, pressed: true, repeat: false, ..}
            if matches!(key, Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F6 |
                Key::F7 | Key::F8 | Key::F9 | Key::F10) && !modifiers.ctrl && !modifiers.shift && !modifiers.command)
    }))
}
impl Chamber {
    fn animated(&mut self, ui: &Ui, a: &Art, entry: usize, tick: usize, rect: Rect) {
        if self.speaker.as_ref().is_none_or(|(old, _)| *old != entry) {
            let frames = antares_assets::AssetAtlas::council_speaker(&a.data_dir, entry)
                .map(|frames| {
                    frames
                        .into_iter()
                        .enumerate()
                        .map(|(i, f)| {
                            ui.ctx().load_texture(
                                format!("Council speaker {entry}/{i}"),
                                ColorImage::from_rgba_unmultiplied(
                                    [f.width as usize, f.height as usize],
                                    &f.pixels,
                                ),
                                TextureOptions::NEAREST,
                            )
                        })
                        .collect()
                })
                .map_err(|e| e.to_string());
            self.speaker = Some((entry, frames));
        }
        if let Some((_, Ok(frames))) = &self.speaker {
            picture(ui, &frames[tick % frames.len()], rect);
        }
    }
    fn delegates(&mut self, ui: &Ui, s: &Session<'_>, phase: Phase, tick: usize) {
        let members = s.members();
        let tribute = if let Phase::Tribute(i) = phase {
            Some(i)
        } else {
            None
        };
        let speaker = s.speaker(phase, &members);
        if let Some(id) = speaker
            && tribute.is_some()
        {
            let race = s.g.empires()[&id].race(s.c);
            if let Some(tex) = s.a.mod_portraits.get(&race.id) {
                fitted(ui, tex, s.panel.area(155., 157., 330., 240.));
            } else if let Some(r) = race.original_index.filter(|r| *r < 13) {
                self.animated(ui, s.a, 184 + r, tick, s.panel.rect);
            }
        }
        let seats = [
            (44., 96.),
            (520., 100.),
            (143., 148.),
            (444., 149.),
            (215., 169.),
            (377., 168.),
        ];
        // Larger galaxies reuse the six physical screens in banks as their delegates speak.
        let bank = speaker
            .and_then(|id| members.iter().position(|m| *m == id))
            .unwrap_or(0)
            / seats.len();
        for (slot, (&id, (x, y))) in members
            .iter()
            .skip(bank * seats.len())
            .zip(seats)
            .enumerate()
        {
            if tribute.is_some_and(|i| bank * seats.len() + slot < i) {
                continue;
            }
            let race = s.g.empires()[&id].race(s.c);
            if let Some(tex) = s.a.mod_portraits.get(&race.id) {
                fitted(ui, tex, s.panel.area(x, y, 54., 56.));
            } else if let Some(r) = race.original_index.filter(|r| *r < 13) {
                let i = 6 * r + slot;
                let dark = &s.a.council_delegates[i];
                let rect = s.panel.area(x, y, dark.size_vec2().x, dark.size_vec2().y);
                if tribute.is_none() && speaker == Some(id) {
                    self.animated(ui, s.a, 2 + i, tick, rect);
                } else {
                    picture(ui, dark, rect);
                }
            }
        }
        if tribute.is_some() {
            return;
        }
        for (seat, id) in s.m.nominees.into_iter().enumerate() {
            let x = 115. + seat as f32 * 205.;
            let race = s.g.empires()[&id].race(s.c);
            if let Some(tex) = s.a.mod_portraits.get(&race.id) {
                fitted(ui, tex, s.panel.area(x, 225., 185., 160.));
            } else if let Some(r) = race.original_index.filter(|r| *r < 13) {
                let i = 2 * r + seat;
                let still = &s.a.council_delegates[78 + i];
                let rect = s
                    .panel
                    .area(x, 225., still.size_vec2().x, still.size_vec2().y);
                if speaker == Some(id) {
                    self.animated(ui, s.a, 158 + i, tick, rect);
                } else {
                    picture(ui, still, rect);
                }
            }
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        animations: bool,
    ) -> (Option<PlayerCommand>, Option<MenuAction>) {
        let Some(m) = &g.council().meeting else {
            return (None, None);
        };
        if self.phase == Some(Phase::Choose) && m.voted {
            self.phase = m.ballots.len().checked_sub(1).map(Phase::Vote);
        }
        let phase = *self.phase.get_or_insert(if m.voted {
            Phase::Result
        } else {
            Phase::Introduction
        });
        let mut command = None;
        let mut menu = None;
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let (panel, rail) = stage_layout(ui);
                let s = Session { g, c, a, m, panel };
                let now = ui.input(|i| i.time);
                let elapsed = now - *self.start.get_or_insert(now);
                if self.fade.leaving() {
                    ui.disable();
                }
                let tick = if animations {
                    ctx.request_repaint_after(Duration::from_millis(110));
                    (elapsed / 0.11) as usize
                } else {
                    0
                };
                picture(ui, &a.council_room[tick % a.council_room.len()], panel.rect);
                self.delegates(ui, &s, phase, tick);
                if !matches!(phase, Phase::Tribute(_)) {
                    s.tally(ui, phase);
                }
                let [first, second] = m.nominees;
                let winner = m.winner();
                let ruling = |d| Some(PlayerCommand::CouncilRuling(d));
                let mut caption = String::new();

                let vote_phase = |i| {
                    if i < m.ballots.len() {
                        Phase::Vote(i)
                    } else if m.voted {
                        Phase::Result
                    } else {
                        Phase::Choose
                    }
                };
                let mut next = phase;
                match phase {
                    Phase::Introduction => {
                        caption = s.message(15, first, second, 0);
                        next = Phase::Nomination;
                    }
                    Phase::Nomination => {
                        caption = s.message(16, first, second, 0);
                        next = vote_phase(0);
                    }
                    Phase::Vote(i) => {
                        let b = &m.ballots[i];

                        caption = s.message(
                            if b.choice.is_some() { 17 } else { 18 },
                            b.choice.unwrap_or(b.voter),
                            second,
                            b.votes,
                        );
                        next = vote_phase(i + 1);
                    }
                    Phase::Result => {
                        caption = s.message(
                            if winner.is_some() { 19 } else { 20 },
                            winner.unwrap_or(first),
                            second,
                            0,
                        );
                        next = Phase::Ruling;
                    }
                    Phase::Refusal => {
                        caption = s.message(21, first, second, 0);
                    }
                    Phase::Tribute(i) => {
                        caption = a.council_tributes
                            [(g.turn() as usize + i) % a.council_tributes.len()]
                        .clone();
                        next = Phase::Tribute(i + 1);
                    }
                    Phase::Choose | Phase::Ruling => {
                        let choosing = phase == Phase::Choose;
                        let heading =
                            s.message(if choosing { 23 } else { 28 }, first, second, m.human_votes);
                        s.text(ui, panel.area(108., 382., 424., 24.), &heading, 18., GOLD);
                        if choosing {
                            for (row, id) in m.nominees.into_iter().enumerate() {
                                let label = if id == g.player_empire() {
                                    format!("{} (you)", s.name(id))
                                } else {
                                    s.name(id).to_owned()
                                };
                                if s.row(
                                    ui,
                                    phase,
                                    row,
                                    &label,
                                    &format!("Cast {} votes for {}", m.human_votes, s.name(id)),
                                ) {
                                    command = Some(PlayerCommand::CastBallot(Some(id)));
                                }
                            }
                            if s.row(
                                ui,
                                phase,
                                2,
                                &a.council_messages[25 - 15],
                                "Cast no votes for either candidate (Esc)",
                            ) || list_cancel(ui)
                            {
                                command = Some(PlayerCommand::CastBallot(None));
                            }
                        } else {
                            if s.row(
                                ui,
                                phase,
                                0,
                                "Accept ruling",
                                "Finish the campaign with the elected ruler",
                            ) {
                                if winner == Some(g.player_empire()) {
                                    self.phase = Some(Phase::Tribute(0));
                                } else {
                                    command = ruling(CouncilDecision::Accept);
                                }
                            }
                            if s.row(
                                ui,
                                phase,
                                1,
                                "Refuse and fight",
                                "Reject the election and enter the final war",
                            ) {
                                self.phase = Some(Phase::Refusal);
                            }
                            if list_cancel(ui) {
                                command = ruling(CouncilDecision::Return);
                            }
                        }
                    }
                }
                if !caption.is_empty() {
                    if let Some(id) = s.speaker(phase, &s.members()) {
                        s.text(
                            ui,
                            panel.area(30., 377., 580., 24.),
                            s.name(id),
                            18.,
                            Color32::WHITE,
                        );
                    }
                    let lines = a
                        .text
                        .large
                        .wrap(ui.painter(), &caption, 17., 550.)
                        .unwrap_or_else(|| vec![caption.clone()]);
                    for (i, line) in lines.iter().enumerate() {
                        let y = 469. - (lines.len() - i) as f32 * 21.;
                        s.text(ui, panel.area(26., y, 588., 21.), line, 17., GOLD);
                    }
                    if acknowledge(ui, panel.rect, ("Council message", phase), &caption)
                        || fresh_key(ui, Key::Enter) && ui.memory(|m| m.focused().is_none())
                    {
                        match phase {
                            Phase::Refusal => command = ruling(CouncilDecision::Refuse),
                            Phase::Result if winner.is_none() => {
                                command = ruling(CouncilDecision::Return)
                            }
                            Phase::Tribute(i) if i >= s.members().len() => {
                                command = ruling(CouncilDecision::Accept)
                            }
                            _ => self.phase = Some(next),
                        }
                    }
                }
                let diagnostic = self
                    .speaker
                    .as_ref()
                    .and_then(|(_, result)| result.as_ref().err());
                let show_controls = diagnostic.is_some()
                    || super::endgame::saved_recently(ui)
                    || ui.input(|i| {
                        i.pointer
                            .hover_pos()
                            .is_some_and(|pt| rail.rect.contains(pt))
                    });
                let save = if show_controls {
                    paint_stage_rail(ui, a, rail);
                    let hint = match phase {
                        Phase::Choose => "Choose a nominee  /  Esc to abstain",
                        Phase::Ruling => "Accept the ruling or refuse",
                        _ => "Click the chamber or press Enter to continue",
                    };
                    rail_text(
                        ui,
                        a,
                        rail,
                        120.,
                        509.,
                        diagnostic.map_or(hint, String::as_str),
                    );
                    super::endgame::save_key(ui, a, rail)
                } else {
                    ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S))
                };
                if save {
                    menu = Some(MenuAction::Save);
                }
                if matches!(command, Some(PlayerCommand::CouncilRuling(_)))
                    && self.decision.is_none()
                {
                    self.decision = command.take();
                }
                if self.decision.is_some() {
                    command = None;
                    menu = None;
                }
                if self
                    .fade
                    .paint(ui, ui.max_rect(), self.decision.is_some(), animations)
                {
                    command = self.decision.take();
                    self.fade = Default::default();
                }
                if self.phase != Some(phase) {
                    ctx.request_repaint();
                }
            });
        (command, menu)
    }
}
