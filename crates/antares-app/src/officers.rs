use crate::art::*;
use crate::management::*;
use antares_sim::*;
use eframe::egui::*;
mod offer;
pub use offer::Offer;

#[derive(Default)]
pub struct Personnel {
    selected: Option<LeaderId>,
    profession: Option<Profession>,
    page: usize,
    destination: usize,
    ship_page: usize,
    offer: Option<Offer>,
    question: Option<(String, String, OfficerOrder)>,
    help: Option<(String, String)>,
}
pub enum Action {
    Close,
    Save,
    Order(PlayerCommand),
}
fn order(id: LeaderId, order: OfficerOrder) -> Action {
    Action::Order(PlayerCommand::Officer { id, order })
}

fn post_name(g: &GameState, post: OfficerPost) -> String {
    match post {
        OfficerPost::System(s) => g.stars()[&s].name.clone(),
        OfficerPost::Ship(s) => g.ships().get(&s).map_or_else(
            || format!("Refit #{}", s.0),
            |v| format!("{} (#{})", v.name, s.0),
        ),
    }
}
fn identity(g: &GameState, c: &ContentRegistry, a: &Art, o: &Officer) -> (String, String) {
    let rank = g.officer_rank(c, o);
    let role = a
        .officer_labels
        .get(0x308 + 6 * o.profession as usize + (rank - 1) as usize)
        .cloned()
        .unwrap_or_else(|| format!("{:?} {rank}", o.profession));
    let (name, title) = a
        .officer_names
        .get(o.id.0 as usize)
        .cloned()
        .unwrap_or_else(|| {
            (
                format!("Officer #{}", o.id.0),
                format!("{:?}", o.profession),
            )
        });
    (format!("{role} {name}"), title)
}
fn portrait<'a>(c: &ContentRegistry, a: &'a Art, o: &Officer) -> Option<&'a TextureHandle> {
    a.officer_portraits.get(c.officers.template(o.id)?.portrait)
}
fn gift_text(c: &ContentRegistry, o: &Officer) -> String {
    if c.officers.template(o.id).is_some_and(|t| t.government_gift) {
        return "Gift: advanced government".into();
    }
    o.gifts
        .iter()
        .filter_map(|n| {
            c.techs()
                .values()
                .find(|t| t.application == Some(u16::from(*n)))
        })
        .map(|t| t.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
const BLUE: Color32 = Color32::from_rgb(152, 198, 232);
fn line(ui: &Ui, p: Panel, a: &Art, xy: [f32; 4], text: &str, align: Align) {
    let [x, y, w, h] = xy;
    let r = p.area(x, y, w, h);
    a.fonts[1].paint_aligned(ui.painter(), r, text, r.height() * 0.82, BLUE, align);
}
fn display_skills<'a>(c: &'a ContentRegistry, o: &Officer) -> Vec<(&'a SkillRule, usize)> {
    let mut skills: Vec<_> = o.skills(c).collect();
    skills.sort_by_key(|(rule, _)| rule.kind == 0);
    skills
}
#[allow(clippy::too_many_arguments)]
fn skill_row(
    ui: &mut Ui,
    a: &Art,
    g: &GameState,
    c: &ContentRegistry,
    o: &Officer,
    rule: &SkillRule,
    grade: usize,
    r: Rect,
) -> Option<(String, String)> {
    let name = a
        .officer_labels
        .get(rule.labels[grade])
        .map_or("Skill", String::as_str);
    let value = g.officer_skill_value(c, o, rule, grade);
    let size = r.height();
    if let Some(icon) = a.skill_icon(rule.labels[1]) {
        picture(ui, icon, Rect::from_min_size(r.min, Vec2::splat(size)));
    }
    let txt = Rect::from_min_max(
        r.min + vec2(size * 1.3, 0.),
        r.max - vec2(r.width() * 0.19, 0.),
    );
    a.fonts[1].paint_aligned(ui.painter(), txt, name, size * 0.82, BLUE, Align::Min);
    let val = if (rule.kind, rule.bit) == (1, 4) {
        "Survey".into()
    } else {
        format!("{value:+}")
    };
    a.fonts[1].paint_aligned(
        ui.painter(),
        Rect::from_min_max(pos2(txt.right(), r.top()), r.max),
        &val,
        size * 0.82,
        BLUE,
        Align::Max,
    );
    let detail = a
        .help_titles
        .iter()
        .position(|t| t.eq_ignore_ascii_case(name.trim_end_matches('*')))
        .and_then(|n| a.help_topics.get(n))
        .cloned()
        .unwrap_or_else(|| format!("{name} {val} at rank {}.", g.officer_rank(c, o)));
    let hit = plate(ui, r, (o.id, rule.kind, rule.bit), name).on_hover_text(&detail);
    hit.secondary_clicked().then(|| (name.to_owned(), detail))
}
impl Personnel {
    pub fn new(selected: Option<LeaderId>) -> Self {
        Self {
            selected,
            ..Self::default()
        }
    }
    pub fn from_fleet(g: &GameState, group: Option<FleetId>) -> Self {
        let mut panel = Self {
            profession: Some(Profession::Captain),
            ..Self::default()
        };
        let captains: Vec<_> = g
            .officers()
            .values()
            .filter(|o| o.owner == Some(g.player_empire()) && o.profession == Profession::Captain)
            .collect();
        let fleet = group.and_then(|id| g.fleets().get(&id));
        let berth = captains.iter().position(|o| matches!(o.service, Service::Posted { post: OfficerPost::Ship(id), .. } if fleet.is_some_and(|f| f.ships.contains(&id))));
        let row = berth.unwrap_or_default();
        if let Some(o) = captains.get(row) {
            panel.focus(g, o);
            panel.page = row / 4;
        }
        if let Some(index) = eligible_fleets(g).iter().position(|f| Some(f.id) == group) {
            panel.destination = index;
            if berth.is_none() {
                panel.ship_page = 0;
            }
        }
        panel
    }
    fn focus(&mut self, g: &GameState, o: &Officer) {
        self.selected = Some(o.id);
        if let Service::Posted { post, .. } = o.service {
            match post {
                OfficerPost::System(_) => {
                    self.destination = g
                        .officer_sites(g.player_empire(), o.profession)
                        .iter()
                        .position(|p| *p == post)
                        .unwrap_or(0)
                }
                OfficerPost::Ship(id) => {
                    if let Some(f) = g.fleet_of(id) {
                        self.destination = eligible_fleets(g)
                            .iter()
                            .position(|fleet| fleet.id == f.id)
                            .unwrap_or(0);
                        self.ship_page = f
                            .ships
                            .iter()
                            .filter(|s| g.ships()[s].fitted.is_some())
                            .position(|s| *s == id)
                            .unwrap_or(0)
                            / 15;
                    }
                }
            }
        }
    }
    fn assign(&mut self, g: &GameState, c: &ContentRegistry, a: &Art, post: OfficerPost) {
        let Some(id) = self.selected else { return };
        let (eta, incumbent) = match g.posting_quote(g.player_empire(), id, post) {
            Ok(quote) => quote,
            Err(reason) => {
                self.help = Some((post_name(g, post), reason.to_string()));
                return;
            }
        };
        let name = &identity(g, c, a, &g.officers()[&id]).0;
        let destination = post_name(g, post);
        let when = if eta == 0 {
            format!("Local bonuses start immediately on turn {}.", g.turn())
        } else {
            format!(
                "{eta} turns in transit. Local bonuses start on turn {}.",
                g.turn() + u32::from(eta)
            )
        };
        let mut message = format!("{name} to {destination}. {when}");
        let cmd = if let Some(incumbent) = incumbent {
            message.push_str(&format!(
                " {} returns to the pool.",
                identity(g, c, a, &g.officers()[&incumbent]).0
            ));
            OfficerOrder::Replace { post, incumbent }
        } else {
            OfficerOrder::Post(post)
        };
        self.question = Some(("Confirm assignment".into(), message, cmd));
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
    ) -> Option<Action> {
        let owner = g.player_empire();
        let mut action = None;
        if self.profession.is_none() {
            let o = self
                .selected
                .and_then(|id| g.officers().get(&id))
                .filter(|o| o.owner == Some(owner));
            self.profession = Some(o.map_or(Profession::Administrator, |o| o.profession));
            if let Some(o) = o {
                self.focus(g, o);
                self.page = g
                    .officers()
                    .values()
                    .filter(|v| v.owner == Some(owner) && v.profession == o.profession)
                    .position(|v| v.id == o.id)
                    .unwrap_or(0)
                    / 4;
            }
        }
        let role = self.profession.unwrap();
        let staff: Vec<_> = g
            .officers()
            .values()
            .filter(|o| o.owner == Some(owner) && o.profession == role)
            .collect();
        self.page = self.page.min(staff.len().saturating_sub(1) / 4);
        if !staff.iter().any(|o| Some(o.id) == self.selected) {
            self.selected = staff.first().map(|o| o.id);
            if let Some(o) = staff.first() {
                self.focus(g, o);
            }
        }
        let selected = self.selected.and_then(|id| g.officers().get(&id));
        let blocked = self.help.is_some() || self.offer.is_some() || self.question.is_some();
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let p = page(ui, a, PanelArt::Personnel);
            if blocked {
                ui.disable();
            }
            let plate_art = if role == Profession::Captain {
                PanelArt::CaptainGrid
            } else {
                PanelArt::AdministratorSystem
            };
            let image = &a.panels[&plate_art];
            let size = image.size_vec2();
            picture(ui, image, p.area(300., 12., size.x, size.y));
            for (i, (tab, x, name)) in [
                (Profession::Administrator, 7., "Colony Leaders"),
                (Profession::Captain, 160., "Ship Officers"),
            ]
            .into_iter()
            .enumerate()
            {
                if field(ui, p, [x, 10.], &a.officer_keys[i], name, role == tab, true).activated()
                    && role != tab
                {
                    self.profession = Some(tab);
                    self.page = 0;
                    self.selected = None;
                    self.destination = 0;
                    self.ship_page = 0;
                }
            }
            for (i, o) in staff.iter().skip(self.page * 4).take(4).enumerate() {
                let y = 35. + 109. * i as f32;
                let hit = plate(
                    ui,
                    p.area(8., y, 287., 107.),
                    ("officer", o.id),
                    "Select officer",
                );
                if hit.activated() {
                    self.focus(g, o);
                }
                let (name, title) = identity(g, c, a, o);
                let image_area = p.area(13., y + 3., 73., 88.);
                if let Some(image) = portrait(c, a, o) {
                    picture(ui, image, image_area);
                }
                if self.selected == Some(o.id) {
                    ui.painter().rect_stroke(
                        image_area,
                        1.,
                        Stroke::new(1.5_f32, AMBER),
                        StrokeKind::Outside,
                    );
                }
                let (fee, pay) = g.officer_terms(c, owner, o.id).unwrap_or_default();
                line(ui, p, a, [94., y, 154., 15.], &name, Align::Min);
                line(
                    ui,
                    p,
                    a,
                    [249., y, 45., 15.],
                    &format!("{pay} BC/t"),
                    Align::Max,
                );
                let state = match o.service {
                    Service::Visiting => "Applicant".into(),
                    Service::Waiting(age) => format!("Wait {} turns", 30u8.saturating_sub(age)),
                    Service::Reserve => "Officer Pool".into(),
                    Service::Posted { post, eta: 0 } => post_name(g, post),
                    Service::Posted { eta, .. } => format!("ETA {eta} turns"),
                    _ => "Unavailable".into(),
                };
                line(ui, p, a, [8., y + 95., 83., 13.], &state, Align::Center);
                let detail = if o.service.hired() {
                    format!(
                        "{name}, {title}. {} XP. {state}. Salary {pay} BC per turn.",
                        o.xp
                    )
                } else {
                    format!("{name}, {title}. {state}. Hire for {fee} BC plus {pay} BC per turn.")
                };
                if hit.secondary_clicked() {
                    self.help = Some((name.clone(), detail.clone()));
                }
                hit.on_hover_text(&detail);
                let rows = display_skills(c, o);
                let h = (81. / rows.len().max(1) as f32).min(16.);
                for (n, (rule, grade)) in rows.into_iter().enumerate() {
                    if let Some(help) = skill_row(
                        ui,
                        a,
                        g,
                        c,
                        o,
                        rule,
                        grade,
                        p.area(94., y + 17. + n as f32 * h, 200., h),
                    ) {
                        self.help = Some(help);
                    }
                }
            }
            if staff.len() > 4 {
                let pages = staff.len().div_ceil(4);
                if metal_action(
                    ui,
                    a,
                    p.area(11., 468., 285., 12.),
                    &format!("Roster page {} / {pages}", self.page + 1),
                    true,
                )
                .activated()
                {
                    self.page = (self.page + 1) % pages;
                    self.focus(g, staff[self.page * 4]);
                }
            }
            self.destinations(ui, p, g, c, a, role);
            if let Some(o) = selected {
                let text = match o.service {
                    Service::Posted { post, eta: 0 } => {
                        format!("On duty at {}  |  {} XP", post_name(g, post), o.xp)
                    }
                    Service::Posted { post, eta } => format!(
                        "{} in {eta} turns  |  On duty turn {}",
                        post_name(g, post),
                        g.turn() + u32::from(eta)
                    ),
                    Service::Waiting(age) => format!(
                        "{} turns left  |  Hire {} BC",
                        30u8.saturating_sub(age),
                        g.officer_terms(c, owner, o.id).unwrap_or_default().0
                    ),
                    Service::Visiting => "Applicant awaiting a decision".into(),
                    _ => format!("Officer Pool  |  {} XP", o.xp),
                };
                line(ui, p, a, [353., 410., 263., 25.], &text, Align::Center);
            }
            let applicant = selected
                .is_some_and(|o| matches!(o.service, Service::Visiting | Service::Waiting(_)));
            let enabled = [
                applicant,
                selected.is_some_and(|o| matches!(o.service, Service::Posted { .. })),
                selected
                    .is_some_and(|o| o.service.hired() || matches!(o.service, Service::Waiting(_))),
                true,
            ];
            for (i, (x, name)) in [
                (313., "Hire"),
                (388., "Pool"),
                (463., "Dismiss"),
                (538., "Return"),
            ]
            .into_iter()
            .enumerate()
            {
                if !field(
                    ui,
                    p,
                    [x, 441.],
                    &a.officer_keys[6 + i],
                    name,
                    false,
                    enabled[i],
                )
                .activated()
                {
                    continue;
                }
                if i == 3 {
                    action = Some(Action::Close);
                    continue;
                }
                let Some(o) = selected else {
                    continue;
                };
                let name = identity(g, c, a, o).0;
                match i {
                    0 => self.offer = Some(Offer::new(o.id)),
                    1 => {
                        self.question = Some((
                            "Return to pool?".into(),
                            format!(
                                "{name} leaves the current posting. Salary continues in the pool."
                            ),
                            OfficerOrder::Recall,
                        ))
                    }
                    _ => {
                        self.question = Some((
                            "Dismiss officer?".into(),
                            format!("{name} leaves your service and payroll."),
                            OfficerOrder::Dismiss,
                        ))
                    }
                }
            }
            if metal_action(ui, a, p.area(304., 411., 45., 20.), "Save", true).activated() {
                action = Some(Action::Save);
            }
        });
        if let Some((title, body)) = &self.help {
            if notice(ctx, a, "officer details", title, body) {
                self.help = None;
            }
        } else if let Some(offer) = &mut self.offer {
            if let Some(answer) = offer.show(ctx, g, c, a, true) {
                self.offer = None;
                if matches!(answer, Action::Order(_)) {
                    action = Some(answer);
                }
            }
        } else if let Some((title, body, cmd)) = &self.question {
            if let Some(yes) = session_question(ctx, a, title, body) {
                if yes && let Some(id) = self.selected {
                    action = Some(order(id, *cmd));
                }
                self.question = None;
            }
        } else if !blocked && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            action = Some(Action::Close);
        }
        action
    }
}
fn eligible_fleets(g: &GameState) -> Vec<&Fleet> {
    g.fleets()
        .values()
        .filter(|f| {
            f.owner == g.player_empire() && f.ships.iter().any(|id| g.ships()[id].fitted.is_some())
        })
        .collect()
}
impl Personnel {
    fn destinations(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        role: Profession,
    ) {
        let owner = g.player_empire();
        let fleets = eligible_fleets(g);
        let systems = g.officer_sites(owner, Profession::Administrator);
        let count = if role == Profession::Captain {
            fleets.len()
        } else {
            systems.len()
        };
        self.destination = self.destination.min(count.saturating_sub(1));
        let mut star = None;
        let mut destination = None;
        let mut label = String::new();
        if role == Profession::Captain
            && let Some(f) = fleets.get(self.destination)
        {
            let members: Vec<_> = f
                .ships
                .iter()
                .filter(|id| g.ships()[id].fitted.is_some())
                .collect();
            let pages = members.len().div_ceil(15);
            self.ship_page = self.ship_page.min(pages.saturating_sub(1));
            star = Some(match f.location {
                FleetLocation::Orbiting(s) => s,
                FleetLocation::InTransit { destination, .. } => destination,
            });
            label = format!("Fleet {}  |  {}", f.id.0, g.stars()[&star.unwrap()].name);
            for (i, id) in members
                .iter()
                .skip(self.ship_page * 15)
                .take(15)
                .enumerate()
            {
                let ship = &g.ships()[id];
                let cell = p.area(
                    303. + 62. * (i % 5) as f32,
                    20. + 60. * (i / 5) as f32,
                    56.,
                    55.,
                );
                let color = Art::livery(g.empires()[&owner].color_rgb);
                let builder = ship
                    .builder
                    .and_then(|id| g.empires().get(&id))
                    .map_or(color, |e| Art::livery(e.color_rgb));
                let image = a.ship_variant(
                    &c.hulls()[&ship.hull_id],
                    builder,
                    color,
                    ship.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
                );
                fitted(ui, image, cell.shrink(cell.height() * 0.13));
                let post = OfficerPost::Ship(ship.id);
                let ship_name = post_name(g, post);
                let hit = plate(ui, cell, ("officer ship", ship.id), &ship_name)
                    .on_hover_text(&ship_name);
                if hit.hovered()
                    || self
                        .selected
                        .and_then(|s| g.officers().get(&s))
                        .is_some_and(|o| matches!(o.service,Service::Posted{post:p,..} if p==post))
                {
                    ui.painter().rect_stroke(
                        cell,
                        1.,
                        Stroke::new(1_f32, AMBER),
                        StrokeKind::Inside,
                    );
                }
                if hit.activated() {
                    destination = Some(post);
                }
            }
            for (entry, y, down) in [(2, 22., false), (3, 170., true)] {
                if field(
                    ui,
                    p,
                    [613., y],
                    &a.officer_keys[entry],
                    if down { "More ships" } else { "Previous ships" },
                    false,
                    if down {
                        self.ship_page + 1 < pages
                    } else {
                        self.ship_page > 0
                    },
                )
                .activated()
                {
                    if down {
                        self.ship_page += 1;
                    } else {
                        self.ship_page = self.ship_page.saturating_sub(1);
                    }
                }
            }
        } else if role == Profession::Administrator
            && let Some(OfficerPost::System(id)) = systems.get(self.destination).copied()
        {
            star = Some(id);
            label = g.stars()[&id].name.clone();
            let r = p.area(310., 25., 308., 163.);
            crate::inspector::orbital_view(
                ui,
                a,
                g,
                id,
                r,
                (r.height() / 154.).min(r.width() / 288.),
            );
            if plate(ui, r, ("officer system", id), "Assign to this system")
                .on_hover_text(format!("Assign to {label}"))
                .activated()
            {
                destination = Some(OfficerPost::System(id));
            }
        }
        line(ui, p, a, [365., 204., 199., 23.], &label, Align::Center);
        for (index, x, next) in [(4, 327., false), (5, 568., true)] {
            if field(
                ui,
                p,
                [x, 205.],
                &a.officer_keys[index],
                if next {
                    "Next destination"
                } else {
                    "Previous destination"
                },
                false,
                count > 1,
            )
            .activated()
            {
                self.destination = if next {
                    (self.destination + 1) % count
                } else {
                    (self.destination + count - 1) % count
                };
                self.ship_page = 0;
            }
        }
        let map = p.area(307., 238., 312., 162.);
        if let Some(id) = stars(ui, g, c, map, star) {
            let pos = if role == Profession::Captain {
                fleets
                    .iter()
                    .position(|f| f.location == FleetLocation::Orbiting(id))
            } else {
                systems.iter().position(|p| *p == OfficerPost::System(id))
            };
            if let Some(i) = pos {
                self.destination = i;
                self.ship_page = 0;
            }
        }
        for (index, fleet) in fleets.iter().enumerate() {
            let pos = star_pos(g, map, fleet.position);
            let rect = Rect::from_center_size(pos + vec2(4., -5.), vec2(15., 13.));
            ui.painter().image(
                a.fleet_icon(g.empires()[&owner].color_rgb),
                rect,
                UV,
                Color32::WHITE,
            );
            if role == Profession::Captain
                && plate(ui, rect, ("posting fleet", fleet.id), "Inspect fleet").activated()
            {
                self.destination = index;
                self.ship_page = 0;
            }
        }
        if let Some(post) = destination {
            self.assign(g, c, a, post);
        }
    }
}
