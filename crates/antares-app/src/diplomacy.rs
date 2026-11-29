mod spies;
use super::art::*;
use super::management::{PointerEnter, field, label, metal_action};
use antares_sim::*;
use eframe::egui::*;

pub enum Action {
    Close,
    Save,
    Order(PlayerCommand),
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum View {
    #[default]
    Board,
    Room,
    Report,
    Incident,
    Receipt,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Audience,
    Report,
    War,
    Ignore,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Propose,
    Break,
    Demand,
    Gift,
    Exchange,
}
impl Menu {
    fn name(self) -> &'static str {
        match self {
            Self::Propose => "Propose treaty",
            Self::Break => "Break treaty",
            Self::Demand => "Demand",
            Self::Gift => "Offer gift",
            Self::Exchange => "Exchange technology",
        }
    }
    fn deal(self, d: &Deal) -> bool {
        self == match d {
            Deal::GiftCash(_) | Deal::GiftTech(_) | Deal::GiveSystem(_) | Deal::PayTribute(_) => {
                Self::Gift
            }
            Deal::Exchange { .. } => Self::Exchange,
            Deal::Surrender => return false,
            _ => Self::Demand,
        }
    }
    fn treaty(self, t: Terms) -> bool {
        match t {
            Terms::Trade
            | Terms::Research
            | Terms::Peace
            | Terms::NonAggression
            | Terms::Alliance => self == Self::Propose,
            Terms::BreakPact | Terms::EndTrade | Terms::EndResearch | Terms::EndTribute => {
                self == Self::Break
            }
            _ => false,
        }
    }
}
#[derive(Default)]
pub struct Races {
    selected: Option<EmpireId>,
    view: View,
    target: Option<Target>,
    help: Option<usize>,
    spies: spies::Deployment,
    publish_spies: bool,
    menu: Option<Menu>,
    confirm: Option<Terms>,
    deal: Option<Deal>,
    page: usize,
    library: super::info_library::Library,
    pub reply: String,
    first: bool,
    statement: Option<usize>,
    counter_response: bool,
    speaker: Option<(usize, Vec<TextureHandle>)>,
    pub music: Option<usize>,
}
fn text(
    ui: &Ui,
    a: &Art,
    p: Panel,
    rect: [f32; 4],
    value: impl AsRef<str>,
    size: f32,
    color: Color32,
) {
    let [x, y, w, h] = rect;
    label(
        ui,
        a,
        p.area(x, y, w, h),
        value,
        p.area(0., 0., 0., size).height(),
        color,
    );
}
fn paint_audience_speech(ui: &Ui, p: Panel, a: &Art, speech: &str) {
    let caption = p.area(12., 401., 616., 68.);
    let height = p.rect.height() * 0.037;
    let font = &a.text.large;
    let lines = font.lines(ui.painter(), speech, height, caption.width());
    let step = height.min(caption.height() / lines.len().max(1) as f32);
    let clip = ui.painter().with_clip_rect(caption);
    for (i, line) in lines.iter().enumerate() {
        let y = caption.center().y + (i as f32 - (lines.len() as f32 - 1.) * 0.5) * step;
        font.paint_plain(
            &clip,
            Rect::from_center_size(pos2(caption.center().x, y), vec2(caption.width(), step)),
            line,
            step,
            Color32::from_rgb(145, 225, 113),
            Align::Center,
        );
    }
}

fn choice(ui: &mut Ui, a: &Art, value: &str, enabled: bool) -> bool {
    let size = ui.spacing().interact_size.y.max(20.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
    let mut child = ui.new_child(UiBuilder::new().max_rect(r));
    if !enabled {
        child.disable();
    }
    let resp = plate(&mut child, r, value, value);
    let col = if !enabled {
        Color32::GRAY
    } else if resp.hovered() || resp.has_focus() {
        AMBER
    } else {
        Color32::from_rgb(150, 236, 109)
    };
    a.text
        .large
        .paint_aligned(ui.painter(), r, value, r.height() * 0.88, col, Align::LEFT);
    resp.activated()
}
impl Races {
    pub fn at(id: EmpireId) -> Self {
        Self {
            selected: Some(id),
            ..Default::default()
        }
    }
    pub fn first_contact(id: EmpireId) -> Self {
        Self {
            first: true,
            ..Self::incoming(id, false)
        }
    }
    pub fn original_reply(&mut self, entry: usize) {
        self.reply.clear();
        self.statement = Some(entry);
    }
    pub fn reply_to_treaty(&mut self, terms: Terms, relation: &Relationship) {
        self.statement = Some(match terms {
            Terms::Trade if relation.trade.is_some() => 133,
            Terms::Research if relation.research.is_some() => 134,
            Terms::NonAggression if relation.pact == Pact::NonAggression => 131,
            Terms::Alliance if relation.pact == Pact::Alliance => 132,
            Terms::Peace if relation.war_since.is_none() => 135,
            Terms::EndTrade => 156,
            Terms::EndResearch => 158,
            Terms::War => 160,
            Terms::Trade
            | Terms::Research
            | Terms::NonAggression
            | Terms::Alliance
            | Terms::Peace => 138,
            _ => return,
        });
        self.reply.clear();
    }
    pub fn reply_to_counteroffer(&mut self, terms: Terms, accepted: bool) {
        let entry = match (terms, accepted) {
            (Terms::NonAggression, true) => 131,
            (Terms::Alliance, true) => 132,
            (Terms::Peace, true) => 135,
            _ => 138,
        };
        self.original_reply(entry);
        self.counter_response = true;
        self.menu = None;
    }
    pub fn incoming(id: EmpireId, incident: bool) -> Self {
        Self {
            view: if incident { View::Incident } else { View::Room },
            ..Self::at(id)
        }
    }
    fn back(&mut self) -> Option<Action> {
        if self.deal.take().is_some()
            || self.confirm.take().is_some()
            || self.menu.take().is_some()
            || self.target.take().is_some()
        {
            return None;
        }
        if self.view == View::Board {
            return Some(Action::Close);
        }
        self.view = View::Board;
        self.reply.clear();
        None
    }
    pub fn deployment(&mut self) -> Option<PlayerCommand> {
        if !std::mem::take(&mut self.publish_spies) {
            return None;
        }
        let draft = self.spies.edits();
        (!draft.is_empty()).then_some(PlayerCommand::DeploySpies(draft))
    }
    pub fn deployment_failed(&mut self) {
        self.view = View::Board;
        self.confirm = None;
        self.target = None;
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        animations: bool,
    ) -> Option<Action> {
        if self.view != View::Room {
            self.music = None;
            self.first = false;
            self.statement = None;
            self.speaker = None;
        }
        let owner = g.player_empire();
        let contacts: Vec<_> = g
            .empires()
            .values()
            .filter(|e| g.relationship(owner, e.id).is_some())
            .collect();
        if self.selected.is_none() {
            self.selected = g
                .pending_frames(owner)
                .next()
                .map(|i| i.victim)
                .or_else(|| g.incoming_offers(owner).next().map(|o| o.from))
                .or_else(|| g.incoming_deals(owner).next().map(|o| o.from))
                .or_else(|| contacts.first().map(|e| e.id));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
            self.publish_spies = true;
            return Some(Action::Save);
        }
        let mut action = None;
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let p = Panel::scene(ui);
            let other = self.selected.and_then(|id| g.empires().get(&id));
            match (self.view, other) {
                (View::Board, _) | (_, None) => action = self.board(ui, p, g, c, a, &contacts),
                (View::Room, Some(e)) => action = self.room(ui, p, g, c, a, e, animations),
                (View::Report, Some(e)) => self.report(ui, p, g, c, a, e),
                (View::Incident | View::Receipt, Some(_)) => {
                    self.board(ui, p, g, c, a, &contacts);
                }
            }
        });
        if self.view == View::Receipt {
            if super::management::notice(
                ctx,
                a,
                "incident attribution",
                "Intelligence report",
                &self.reply,
            ) {
                self.view = View::Board;
                self.reply.clear();
            }
            return None;
        }
        if self.view == View::Incident
            && let Some(b) = self.selected
        {
            let incident = g.pending_frames(owner).find(|i| i.victim == b);
            if let Some(i) = incident {
                let candidate = &g.empires()[&i.candidate].name;
                let m = super::management::frame_dialog(
                    ctx,
                    a,
                    "intelligence decision",
                    vec2(475., 290.),
                    |ui, p| {
                        text(
                            ui,
                            a,
                            p,
                            [23., 25., 267., 34.],
                            "Intelligence report",
                            22.,
                            AMBER,
                        );
                        super::info_library::paragraph(
                            ui,
                            a,
                            p.area(36., 73., 241., 76.),
                            "spy evidence",
                            &format!(
                                "{}: {} Your agents can implicate {}.",
                                g.empires()[&b].name,
                                i.outcome,
                                candidate
                            ),
                        );
                        for (x, frame, name) in [
                            (20., true, format!("Implicate {candidate}")),
                            (159., false, "Leave evidence intact".to_string()),
                        ] {
                            if metal_action(ui, a, p.area(x, 175., 134., 31.), &name, true)
                                .activated()
                            {
                                return Some(frame);
                            }
                        }
                        None
                    },
                );
                if let Some(frame) = m.inner {
                    action = Some(Action::Order(PlayerCommand::ResolveFrame {
                        incident: i.id,
                        frame,
                    }));
                    self.view = View::Receipt;
                } else if m.should_close() {
                    self.view = View::Board;
                }
                return action;
            }
            self.view = View::Board;
        }
        if let Some(topic) = self.help {
            if super::management::notice(
                ctx,
                a,
                "diplomacy help",
                &a.help_titles[topic],
                &a.help_topics[topic],
            ) {
                self.help = None;
            }
            return None;
        }
        if let Some(t) = self.confirm {
            let e = &g.empires()[&self.selected.unwrap()];
            if let Some(yes) = super::management::session_question(
                ctx,
                a,
                t.label(),
                &format!("{} · {}", e.name, t.label()),
            ) {
                self.confirm = None;
                if yes {
                    action = Some(Action::Order(PlayerCommand::Negotiate {
                        other: e.id,
                        terms: t,
                    }));
                }
            }
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.counter_response {
                self.counter_response = false;
                return None;
            }
            if self.view == View::Room
                && let Some(o) = g
                    .incoming_offers(owner)
                    .find(|o| Some(o.from) == self.selected && o.payment.is_some())
            {
                return Some(Action::Order(PlayerCommand::Answer {
                    offer: o.id,
                    accept: false,
                }));
            }
            if self.view == View::Board {
                if self.target.is_some() {
                    self.spies = Default::default();
                } else {
                    self.publish_spies = true;
                }
            }
            return self.back();
        }
        action
    }
    fn board(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        contacts: &[&Empire],
    ) -> Option<Action> {
        let owner = g.player_empire();
        let mut action = None;
        a.panel(ui, PanelArt::Relations, p.rect);
        let green = Color32::from_rgb(97, 220, 78);
        let race = g.empires()[&owner].race(c);
        let icon = race
            .original_index
            .and_then(|i| a.relations_pictures.get(&(46 + i)))
            .or_else(|| a.portrait(&race));
        let held_at_start = self.spies.holding();

        let mut group_clicked = false;
        let who_at_start = self.target;
        let ctx_spies = spies::Board { g, art: a, icon };
        let active = contacts.iter().any(|e| !e.eliminated);
        let ordinary = self.help.is_none() && self.confirm.is_none() && self.view == View::Board;
        if ordinary && ui.input(|i| i.key_pressed(Key::F1)) {
            self.help = Some(257);
        }
        for (mode, x, y, i, key, topic, name) in [
            (Target::Audience, 334., 423., 2, Key::A, 262, "Audience"),
            (Target::Report, 429., 423., 1, Key::R, 261, "Report"),
            (Target::War, 334., 444., 25, Key::D, 572, "Declare war"),
            (Target::Ignore, 429., 444., 0, Key::I, 260, "Ignore"),
        ] {
            let hit = field(
                ui,
                p,
                [x, y],
                &a.relations_keys[i],
                name,
                self.target == Some(mode),
                active,
            );
            if hit.secondary_clicked() {
                self.help = Some(topic);
            }
            if hit.activated()
                || (active
                    && ordinary
                    && self.confirm.is_none()
                    && self.help.is_none()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)))
            {
                self.spies.release();
                self.target = if self.target == Some(mode) {
                    None
                } else {
                    Some(mode)
                };
                self.reply.clear();
            }
        }
        if field(
            ui,
            p,
            [535., 433.],
            &a.relations_keys[3],
            "Return",
            false,
            true,
        )
        .activated()
        {
            self.publish_spies = true;
            return Some(Action::Close);
        }
        let pages = contacts.len().div_ceil(7).max(1);
        if pages > 1 {
            for (x, delta, enabled) in [(32., -1, self.page > 0), (107., 1, self.page + 1 < pages)]
            {
                if metal_action(
                    ui,
                    a,
                    p.area(x, 12., 55., 25.),
                    if delta < 0 { "Previous" } else { "Next" },
                    enabled,
                )
                .activated()
                {
                    self.page = self.page.saturating_add_signed(delta);
                }
            }
        }
        for i in 0..7 {
            let x = if i < 4 { 20. } else { 541. };
            let y = [49., 155., 261., 368.][i % 4];
            let sx = if i < 4 { 120. } else { 333. };
            let Some(e) = contacts.get(self.page * 7 + i) else {
                let bar = if i < 4 { 105. } else { 528. };
                picture(
                    ui,
                    &a.relations_pictures[&2],
                    p.area(bar - 8., y + 75., 25., 13.),
                );
                text(
                    ui,
                    a,
                    p,
                    [sx, y + 5., 185., 24.],
                    "- NO CONTACT -",
                    19.,
                    green,
                );
                for (j, (dx, caption)) in [(0., "Espionage"), (76., "Sabotage"), (149., "Hide")]
                    .into_iter()
                    .enumerate()
                {
                    let size = a.relations_keys[4 + j * 7 + i][0].size_vec2();
                    crate::chrome::keys::paint(
                        ui.painter(),
                        p.area(sx + dx, y + 76., size.x, size.y),
                        caption,
                        0,
                        false,
                        0.,
                    );
                }
                continue;
            };
            let rel = g.relationship(owner, e.id).unwrap();
            let portrait = p.area(x, y, 76., 88.);
            let race = e.race(c);
            if let Some(tex) = a.mod_portraits.get(&race.id).or_else(|| {
                race.original_index
                    .and_then(|j| a.relations_pictures.get(&(32 + j)))
            }) {
                picture(ui, tex, portrait);
            }
            if e.eliminated {
                picture(ui, &a.relations_pictures[&31], portrait);
            }
            let [r, gr, b] = e.color_rgb;
            ui.painter().rect_stroke(
                portrait,
                0.,
                Stroke::new(2_f32, Color32::from_rgb(r, gr, b)),
                StrokeKind::Inside,
            );
            text(
                ui,
                a,
                p,
                [x, y + 73., 76., 15.],
                &e.name,
                11.,
                Color32::WHITE,
            );
            let pending = g.incoming_offers(owner).any(|o| o.from == e.id)
                || g.incoming_deals(owner).any(|o| o.from == e.id);
            let incident = g.pending_frames(owner).any(|o| o.victim == e.id);
            let status = if e.eliminated {
                "Eliminated"
            } else if rel.ignored {
                "Messages ignored"
            } else if g.at_war(owner, e.id) {
                "At war"
            } else {
                match rel.pact {
                    Pact::None => "No pact",
                    Pact::Alliance => "Alliance",
                    Pact::NonAggression => "Non-aggression pact",
                }
            };
            text(
                ui,
                a,
                p,
                [sx, y + 1., 185., 20.],
                status.to_uppercase(),
                16.,
                green,
            );
            let notice = if incident {
                Some("Intelligence decision")
            } else if pending {
                Some("Incoming emissary")
            } else {
                None
            };
            let mut accounts = [(rel.trade, "Trade"), (rel.research, "Research")]
                .into_iter()
                .filter_map(|(v, name)| {
                    v.map(|v| {
                        format!(
                            "{name} {:+} {}",
                            v.current,
                            if name == "Research" && v.current > 0 {
                                "RP"
                            } else {
                                "BC"
                            }
                        )
                    })
                })
                .collect::<Vec<_>>();
            if rel.tribute != 0 {
                accounts.push(format!("Pay {}%", rel.tribute * 5));
            }
            if let Some(rate) = g
                .relationship(e.id, owner)
                .map(|r| r.tribute)
                .filter(|v| *v != 0)
            {
                accounts.push(format!("Receive {}%", rate * 5));
            }
            let suspension = g.spy_suspension(owner, e.id);
            if suspension > 0 {
                accounts.push(format!("Spying suspended {suspension} turns"));
            }
            let details = accounts.join(" / ");
            if !details.is_empty() {
                text(
                    ui,
                    a,
                    p,
                    [sx, y + 21., 185., 20.],
                    details.to_uppercase(),
                    15.,
                    green,
                );
            }
            if let Some(notice) = notice {
                if details.is_empty() {
                    text(
                        ui,
                        a,
                        p,
                        [sx, y + 21., 185., 20.],
                        notice.to_uppercase(),
                        15.,
                        AMBER,
                    );
                } else {
                    let badge = p.area(x + 1., y + 1., 74., 15.);
                    ui.painter()
                        .rect_filled(badge, 0., Color32::from_black_alpha(200));
                    label(
                        ui,
                        a,
                        badge,
                        if incident { "DECISION" } else { "EMISSARY" },
                        badge.height() * 0.9,
                        AMBER,
                    );
                }
            }
            let bar = if i < 4 { 105. } else { 528. };
            picture(ui, &a.relations_pictures[&3], p.area(bar, y, 8., 88.));
            // InitRaceDisplay's 26 slider positions and 17 inclusive disposition bands.
            let disposition = (rel.disposition.clamp(-100, 100) + 100) as u8;
            let offset = f32::from(
                [
                    74_u8, 72, 68, 66, 62, 60, 56, 54, 50, 48, 44, 42, 38, 36, 32, 30, 26, 24, 20,
                    18, 14, 12, 8, 6, 2, 0,
                ][usize::from(disposition / 8)],
            );
            let band = [
                9, 21, 33, 45, 57, 69, 81, 93, 107, 119, 131, 143, 155, 167, 179, 191, 255,
            ]
            .partition_point(|v| *v < disposition);
            picture(
                ui,
                &a.relations_pictures[&2],
                p.area(bar - 8., y + offset - 2., 25., 13.),
            );
            let row = p.area(
                if i < 4 { 18. } else { 331. },
                y,
                291.,
                if self.target.is_some() { 88. } else { 45. },
            );
            let hit = plate(ui, row, ("contact", e.id), &e.name)
                .on_hover_text(format!("{} · {status}", e.name));
            let portrait_lower = p.area(x, y + 45., 76., 43.);
            let hit2 = plate(ui, portrait_lower, ("portrait", e.id), &e.name);
            let meter = p.area(bar - 6., y, 21., 88.);
            if ui.rect_contains_pointer(meter) {
                let _ = plate(ui, meter, ("disposition", e.id), &a.relations_labels[band])
                    .on_hover_text(&a.relations_labels[band]);
            }
            if hit.secondary_clicked() || hit2.secondary_clicked() {
                self.help = Some(258);
            }
            if !e.eliminated && !held_at_start && (hit.activated() || hit2.activated()) {
                self.selected = Some(e.id);
                self.reply.clear();
                let chosen = self.target.take();
                if incident && chosen.is_none() {
                    self.view = View::Incident;
                    self.publish_spies = true;
                    continue;
                }
                match chosen.unwrap_or(Target::Audience) {
                    Target::Audience => {
                        if pending || g.audience(owner, e.id).is_ok() {
                            self.publish_spies = true;
                            self.view = View::Room;
                            if rel.ignored {
                                action = Some(Action::Order(PlayerCommand::IgnoreMessages {
                                    other: e.id,
                                    ignored: false,
                                }));
                            }
                        } else if let Err(err) = g.audience(owner, e.id) {
                            self.reply = err.to_string();
                        }
                    }
                    Target::Report => {
                        self.publish_spies = true;
                        self.library = Default::default();
                        self.view = View::Report;
                    }
                    Target::Ignore => {
                        self.spies = Default::default();
                        action = Some(Action::Order(PlayerCommand::IgnoreMessages {
                            other: e.id,
                            ignored: !rel.ignored,
                        }))
                    }
                    Target::War => {
                        self.publish_spies = true;
                        if g.political_actions(c, owner, e.id).contains(&Terms::War) {
                            self.confirm = Some(Terms::War)
                        } else {
                            self.reply = "War declaration unavailable".into()
                        }
                    }
                }
            }
            if !e.eliminated && self.target.is_none() {
                let allowed = g.spy_suspension(owner, e.id) == 0;
                let hit = self.spies.group(
                    ui,
                    &ctx_spies,
                    p.area(sx, y + 44., 185., 30.),
                    Some(e.id),
                    allowed,
                );
                group_clicked |= hit.activated();
                if hit.secondary_clicked() {
                    self.help = Some(258);
                }
                self.spies
                    .mission(ui, p, &ctx_spies, (i, [sx, y + 76.], e.id), allowed);
            }
        }
        let (spy, agent) = g.spy_modifiers(c, owner);
        for (x, name, value) in [(416., "SPY", spy), (519., "AGENT", agent)] {
            text(
                ui,
                a,
                p,
                [x, 366., 99., 22.],
                format!("{name}: {value}%"),
                15.,
                green,
            );
        }
        if self.target.is_none() {
            let hit = self
                .spies
                .group(ui, &ctx_spies, p.area(334., 391., 283., 27.), None, active);
            group_clicked |= hit.activated();
            if hit.secondary_clicked() {
                self.help = Some(259);
            }
        }
        if ordinary && held_at_start && !group_clicked && ui.input(|i| i.pointer.primary_clicked())
        {
            self.spies.release();
        }
        if self.help.is_none() {
            self.spies.cursor(ui, a, icon);
        }
        if ordinary
            && who_at_start.is_some()
            && self.target == who_at_start
            && ui.input(|i| i.pointer.primary_clicked())
        {
            self.target = None;
            self.spies = Default::default();
        }
        let hint = self
            .target
            .map(|m| match m {
                Target::Audience => "Choose a ruler for an audience",
                Target::Report => "Choose a ruler to inspect",
                Target::Ignore => "Choose a ruler to toggle messages",
                Target::War => "Choose the target of the declaration",
            })
            .unwrap_or(&self.reply);
        if !hint.is_empty() {
            let r = p.area(334., 391., 283., 26.);
            ui.painter()
                .rect_filled(r, 0., Color32::from_black_alpha(218));
            label(ui, a, r, hint, r.height() * 0.66, AMBER);
        }
        action
    }
    #[allow(clippy::too_many_arguments)]
    fn room(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        e: &Empire,
        animations: bool,
    ) -> Option<Action> {
        let owner = g.player_empire();
        let b = e.id;
        let r = g.relationship(owner, b)?;
        if let Some(room) = a.ambassador(&e.race(c)) {
            picture(ui, room, p.rect)
        } else {
            a.backdrop(ui.painter(), p.rect, Vec2::ZERO);
        }
        if animations
            && !a.mod_portraits.contains_key(&e.race_id)
            && let Some(race) = e.race(c).original_index
        {
            if self.speaker.as_ref().is_none_or(|(id, _)| *id != race) {
                let images = antares_assets::AssetAtlas::ambassador_frames(&a.data_dir, race);
                let frames = match images {
                    Ok(images) => images
                        .into_iter()
                        .enumerate()
                        .map(|(i, img)| {
                            ui.ctx().load_texture(
                                format!("ambassador-{race}-{i}"),
                                ColorImage::from_rgba_unmultiplied(
                                    [img.width as usize, img.height as usize],
                                    &img.pixels,
                                ),
                                TextureOptions::NEAREST,
                            )
                        })
                        .collect(),
                    Err(err) => {
                        eprintln!("{err}");
                        vec![]
                    }
                };
                self.speaker = Some((race, frames));
            }
            if let Some((_, frames)) = &self.speaker
                && !frames.is_empty()
            {
                let now = ui.input(|i| i.time);
                let frame = &frames[(now * 10.) as usize % frames.len()];
                let size = frame.size_vec2();
                picture(ui, frame, p.area(0., 0., size.x, size.y));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        text(
            ui,
            a,
            p,
            [125., 4., 390., 27.],
            format!("{} Ambassador", e.race(c).name),
            18.,
            Color32::from_rgb(e.color_rgb[0], e.color_rgb[1], e.color_rgb[2]),
        );
        let race = e.race(c);
        let player = &g.empires()[&owner];
        let offer = g.incoming_offers(owner).find(|o| o.from == b);
        let counter = offer.filter(|o| o.payment.is_some());
        let entry = if counter.is_some() {
            170
        } else {
            self.statement.unwrap_or_else(|| {
                if self.first {
                    1 + e
                        .diplomatic_profile()
                        .map_or(3, |(personality, _)| personality.min(5))
                } else if r.disposition < -12 {
                    129
                } else {
                    128
                }
            })
        };
        let payment = counter
            .and_then(|o| o.payment.as_ref())
            .map(|payment| match payment {
                Deal::GiftCash(amount) => format!("{amount} BC"),
                Deal::GiftTech(id) => c
                    .techs()
                    .get(id)
                    .map_or_else(|| id.clone(), |t| t.name.clone()),
                payment => payment.describe(g, c, owner, b),
            });
        let (racial, variants) = &a.greetings[&entry];
        let greeting = variants[(g.turn() as usize + b.0 as usize) % variants.len()]
            .chars()
            .map(|ch| match ch {
                '\u{80}' => player.ruler().to_owned(),
                '\u{81}' => player.race(c).name.clone(),
                '\u{82}' => race.name.clone(),
                '\u{83}' => e.ruler().to_owned(),
                '\u{84}' | '\u{85}' => {
                    let name = if ch == '\u{84}' {
                        player.race(c).name.clone()
                    } else {
                        race.name.clone()
                    };
                    if name.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']) {
                        "an".into()
                    } else {
                        "a".into()
                    }
                }
                '\u{8e}' => format!("{:.1}", g.stardate()),
                '\u{90}' => payment.clone().unwrap_or_default(),
                '\r' => " ".into(),
                _ => ch.to_string(),
            })
            .collect::<String>();
        self.music = race
            .original_index
            .map(|i| if *racial { 1 + i } else { 13 });
        let mut speech = if self.reply.is_empty() || counter.is_some() {
            greeting
        } else {
            self.reply.clone()
        };
        let mut action = None;
        if let Some(counter) = counter {
            let labels = &a.counteroffer_labels;
            let title = p.area(10., 117., 245., 21.);
            a.text.large.paint_aligned(
                ui.painter(),
                title,
                &labels[2 + counter.id as usize % 2],
                title.height() * 0.8,
                AMBER,
                Align::Min,
            );
            for (row, label) in labels[..2].iter().enumerate() {
                let rect = p.area(10., 138. + 21. * row as f32, 245., 21.);
                let hit = plate(ui, rect, ("counteroffer", counter.id, row), label);
                let color = if hit.hovered() || hit.has_focus() {
                    AMBER
                } else {
                    Color32::from_rgb(150, 236, 109)
                };
                a.text.large.paint_aligned(
                    ui.painter(),
                    rect,
                    label,
                    rect.height() * 0.8,
                    color,
                    Align::Min,
                );
                if hit.clicked_by(PointerButton::Primary)
                    || hit.hovered() && super::endgame::fresh_key(ui, Key::Enter)
                {
                    action = Some(Action::Order(PlayerCommand::Answer {
                        offer: counter.id,
                        accept: row == 0,
                    }));
                }
            }
            paint_audience_speech(ui, p, a, &speech);
            return action;
        }
        if self.counter_response {
            if super::reports::acknowledge(ui, p.rect, "counteroffer response", "Continue audience")
            {
                self.counter_response = false;
                ui.ctx().request_repaint();
            }
            paint_audience_speech(ui, p, a, &speech);
            return None;
        }
        let area = p.area(16., 112., 250., 265.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        child.spacing_mut().interact_size.y = p.area(0., 0., 0., 18.).height();
        ScrollArea::vertical()
            .id_salt(("audience", b, self.menu.map(|m| m.name())))
            .show(&mut child, |ui| {
                if let Some((id, desc)) = offer
                    .map(|o| (o.id, format!("{} proposes a {}.", e.name, o.terms.label())))
                    .or_else(|| {
                        g.incoming_deals(owner)
                            .find(|o| o.from == b)
                            .map(|o| (o.id, o.deal.describe(g, c, b, owner)))
                    })
                {
                    speech = desc;
                    for (yes, name) in [(true, "Accept"), (false, "Refuse")] {
                        if choice(ui, a, name, true) {
                            action = Some(Action::Order(PlayerCommand::Answer {
                                offer: id,
                                accept: yes,
                            }));
                        }
                    }
                } else if let Some(d) = self.deal.clone() {
                    speech = d.describe(g, c, owner, b);
                    if choice(ui, a, "Deliver terms", true) {
                        self.deal = None;
                        self.menu = None;
                        action = Some(Action::Order(PlayerCommand::OfferDeal {
                            other: b,
                            deal: d,
                        }));
                    }
                    if choice(ui, a, "Cancel", true) {
                        self.deal = None;
                    }
                } else {
                    let terms = g.political_actions(c, owner, b);
                    let deals = g.deal_choices(c, owner, b);
                    if let Some(m) = self.menu {
                        ui.colored_label(AMBER, m.name());
                        for t in terms.iter().copied().filter(|t| m.treaty(*t)) {
                            let label = match t {
                                Terms::Trade => &a.treaty_labels[0],
                                Terms::Research => &a.treaty_labels[1],
                                Terms::Peace => &a.treaty_labels[2],
                                Terms::NonAggression => &a.treaty_labels[3],
                                Terms::Alliance => &a.treaty_labels[4],
                                Terms::BreakPact => {
                                    &a.treaty_labels[if r.pact == Pact::Alliance { 6 } else { 5 }]
                                }
                                _ => t.label(),
                            };
                            if choice(ui, a, label, true) {
                                if m == Menu::Break {
                                    self.confirm = Some(t);
                                } else {
                                    action = Some(Action::Order(PlayerCommand::Negotiate {
                                        other: b,
                                        terms: t,
                                    }));
                                }
                                self.menu = None;
                            }
                        }
                        for d in deals.iter().filter(|d| m.deal(d)) {
                            if choice(ui, a, &d.describe(g, c, owner, b), true) {
                                self.deal = Some(d.clone());
                            }
                        }
                        if choice(ui, a, "Cancel", true) {
                            self.menu = None;
                        }
                    } else {
                        for m in [
                            Menu::Propose,
                            Menu::Break,
                            Menu::Demand,
                            Menu::Gift,
                            Menu::Exchange,
                        ] {
                            if choice(
                                ui,
                                a,
                                m.name(),
                                terms.iter().any(|t| m.treaty(*t))
                                    || deals.iter().any(|d| m.deal(d)),
                            ) {
                                self.menu = Some(m);
                            }
                        }
                        if choice(ui, a, "Declare war", terms.contains(&Terms::War)) {
                            self.confirm = Some(Terms::War);
                        }
                        if choice(ui, a, "Surrender", deals.contains(&Deal::Surrender)) {
                            self.deal = Some(Deal::Surrender);
                        }
                        if choice(ui, a, "Goodbye", true) {
                            self.view = View::Board;
                            self.reply.clear();
                        }
                    }
                }
            });
        paint_audience_speech(ui, p, a, &speech);
        action
    }
    fn report(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        e: &Empire,
    ) {
        a.panel(ui, PanelArt::RaceReport, p.rect);
        let owner = g.player_empire();
        let r = g.relationship(owner, e.id).unwrap();
        let race = e.race(c);
        if let Some(tex) = a.mod_portraits.get(&race.id).or_else(|| {
            race.original_index
                .and_then(|j| a.relations_pictures.get(&(32 + j)))
        }) {
            picture(ui, tex, p.area(70., 28., 76., 88.));
        }
        text(ui, a, p, [32., 131., 148., 25.], &e.name, 17., AMBER);
        if let Some((personality, objective)) = e.diplomatic_profile() {
            for (y, base, index) in [(163., 616, personality), (182., 623, objective)] {
                if let Some(name) = a.officer_labels.get(base + index) {
                    text(ui, a, p, [22., y, 166., 21.], name, 14., ACCENT);
                }
            }
        }
        let well = p.area(213., 23., 406., 430.);
        ui.painter()
            .rect_filled(well, 0., Color32::from_rgb(5, 17, 11));
        text(ui, a, p, [223., 23., 382., 28.], "Tech review", 17., ACCENT);
        let net = g.network(owner, e.id);
        text(
            ui,
            a,
            p,
            [24., 216., 162., 25.],
            format!("{} assigned spies", net.count),
            13.,
            ACCENT,
        );
        let mut lines = vec![
            format!("Last report · {}", r.reported.label()),
            format!("Ceasefire · {} turns", r.ceasefire),
        ];
        for (name, account, reverse) in [
            (
                "Trade",
                r.trade,
                g.relationship(e.id, owner).and_then(|v| v.trade),
            ),
            (
                "Research",
                r.research,
                g.relationship(e.id, owner).and_then(|v| v.research),
            ),
        ] {
            if let Some(v) = account {
                let unit = |n| {
                    if name == "Research" && n > 0 {
                        "RP"
                    } else {
                        "BC"
                    }
                };
                let them = reverse.map_or(0, |v| v.current);
                lines.push(format!(
                    "{name} · you {:+} {} (target +{}), {} {:+} {}",
                    v.current,
                    unit(v.current),
                    v.target,
                    e.name,
                    them,
                    unit(them)
                ));
            }
        }
        for (title, war) in [("Allies", false), ("Wars", true)] {
            let names = g
                .empires()
                .values()
                .filter(|other| {
                    other.id != e.id
                        && (other.id == owner || g.relationship(owner, other.id).is_some())
                        && if war {
                            g.at_war(e.id, other.id)
                        } else {
                            g.allied(e.id, other.id)
                        }
                })
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>();
            if !names.is_empty() {
                lines.push(format!("{title} · {}", names.join(", ")));
            }
        }
        lines.extend(
            g.empires()[&owner]
                .intel
                .reports
                .iter()
                .rev()
                .filter(|n| n.target == Destination::Government(e.id))
                .map(|n| n.message.clone()),
        );
        super::info_library::paragraph(
            ui,
            a,
            p.area(24., 257., 163., 143.),
            "diplomatic history",
            &lines.join(
                "
",
            ),
        );
        self.library.tech(ui, p, a, e, c);
        let t = if r.recalled {
            Terms::SendAmbassador
        } else {
            Terms::Recall
        };
        if metal_action(
            ui,
            a,
            p.area(25., 419., 161., 28.),
            t.label(),
            g.political_actions(c, owner, e.id).contains(&t),
        )
        .activated()
        {
            self.confirm = Some(t);
        }
        if metal_action(ui, a, p.area(518., 421., 100., 39.), "Return", true).activated() {
            self.view = View::Board;
            self.reply.clear();
        }
    }
}
