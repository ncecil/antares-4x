use super::colonies::{self, Colonies};
use super::{art::*, colony, construction::Construction, inspector, map::StarMap, research};
use antares_sim::*;
use eframe::egui::*;
use std::collections::VecDeque;

pub enum MenuAction {
    Save,
    Load,
    Setup,
    Notice(String),
}
enum Screen {
    Colonies,
    Galaxy,
    Colony(ColonyId),
    Build(Box<Construction>),
}
pub struct Campaign {
    pub game: GameState,
    battlefield: super::battlefield::Battlefield,
    map: StarMap,
    colonies: Colonies,
    accounts: Option<super::accounts::Account>,
    from_list: bool,
    queue_from_list: bool,
    planet: Option<PlanetId>,
    screen: Screen,
    prospects: Option<super::prospects::Prospects>,
    detail: Option<ShipId>,
    ops: Option<super::fleet_ops::FleetOps>,
    research: bool,
    evolution: Option<Vec<TraitChoice>>,
    resident: Option<ResidentId>,
    summary: Option<usize>,
    feed: VecDeque<Report>,
}
#[derive(Clone, Copy)]
enum Destination {
    Ship(ShipId, StarId),
    System(StarId),
    Fleet(FleetId, StarId),
    Colony(ColonyId),
    Research,
}
struct Report {
    message: String,
    target: Destination,
}

impl Campaign {
    pub fn new(game: GameState, c: &ContentRegistry) -> Self {
        let home = game
            .colonies()
            .values()
            .find(|c| c.owner == game.player_empire())
            .map(|c| c.star_id);
        let map = StarMap::new(&game, home);
        let feed = game
            .event_log()
            .iter()
            .rev()
            .filter_map(|e| Report::from_event(&game, c, e))
            .take(80)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        Self {
            battlefield: Default::default(),
            game,
            map,
            colonies: Colonies::default(),
            accounts: None,
            from_list: false,
            queue_from_list: false,
            planet: None,
            screen: Screen::Galaxy,
            prospects: None,
            detail: None,
            ops: None,
            research: false,
            evolution: None,
            resident: None,
            summary: None,
            feed,
        }
    }
    fn visit(&mut self, target: Destination) {
        self.summary = None;
        if matches!(target, Destination::Research) {
            self.research = true;
            return;
        }
        self.screen = Screen::Galaxy;
        self.map.fleet = None;
        match target {
            Destination::Research => self.research = true,
            Destination::Ship(id, star) => {
                let at = if let Some(f) = self.game.fleet_of(id) {
                    self.map.fleet = Some(f.id);
                    self.detail = Some(id);
                    match f.location {
                        FleetLocation::Orbiting(at) => at,
                        FleetLocation::InTransit { destination, .. } => destination,
                    }
                } else {
                    star
                };
                self.map.focus(&self.game.stars()[&at]);
            }
            Destination::System(id) => self.map.focus(&self.game.stars()[&id]),
            Destination::Fleet(id, at) => {
                let orbit = self.game.fleets().get(&id).and_then(|f| match f.location {
                    FleetLocation::Orbiting(s) => Some(s),
                    _ => None,
                });
                self.map.focus(&self.game.stars()[&orbit.unwrap_or(at)]);
                self.map.fleet = self.game.fleets().get(&id).map(|f| f.id);
            }
            Destination::Colony(id) => {
                let Some(col) = self
                    .game
                    .colonies()
                    .get(&id)
                    .filter(|col| col.owner == self.game.player_empire())
                else {
                    return;
                };
                self.map.focus(&self.game.stars()[&col.star_id]);
                self.planet = Some(col.planet_id);
                self.screen = Screen::Colony(id);
            }
        }
    }
    pub fn show(&mut self, ctx: &Context, c: &ContentRegistry, a: &Art) -> Option<MenuAction> {
        if let Some(Encounter::Tactical(b)) = self.game.encounter() {
            let (cmd, menu) = self.battlefield.show(ctx, &self.game, c, a, b);
            if let Some(cmd) = cmd
                && let Err(e) = self.game.apply_command(c, self.game.player_empire(), cmd)
            {
                return Some(MenuAction::Notice(e.to_string()));
            }
            return menu;
        }
        if self.game.encounter().is_none()
            && (self.game.conventional_winner().is_some()
                || self.game.empires()[&self.game.player_empire()].eliminated)
        {
            let mut menu = None;
            CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(if let Some(w) = self.game.conventional_winner() {
                            format!("{} wins by conquest", self.game.empires()[&w].name)
                        } else {
                            "Your empire has lost its last colony".into()
                        });
                        if ui.button("New game").clicked() {
                            menu = Some(MenuAction::Setup);
                        }
                        if ui.button("Load campaign").clicked() {
                            menu = Some(MenuAction::Load);
                        }
                    });
                });
            });
            return menu;
        }
        self.battlefield = Default::default();
        let mut command = None;
        let mut action = None;
        let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let arrived = self
            .game
            .missions()
            .iter()
            .find(|(s, p)| {
                self.game.ships()[s].owner == self.game.player_empire()
                    && self.game.fleet_of(**s).is_some_and(|f| {
                        f.location == FleetLocation::Orbiting(self.game.planets()[p].star_id)
                    })
            })
            .map(|(ship, planet)| (*ship, *planet));
        if self.game.encounter().is_none()
            && !matches!(&self.screen,Screen::Build(b) if b.designer.is_some())
            && self.ops.is_none()
            && self.prospects.is_none()
            && self.detail.is_none()
            && self.colonies.dialog.is_none()
            && !self.research
            && (arrived.is_none()
                || self.summary.is_some()
                || !matches!(self.screen, Screen::Galaxy))
            && !ctx.memory(|m| m.any_popup_open())
        {
            if key(Key::Escape) {
                if self.resident.take().is_some() {
                    return None;
                }
                if self.summary.take().is_none() {
                    self.screen = match &self.screen {
                        Screen::Build(_) if self.queue_from_list => Screen::Colonies,
                        Screen::Build(d) => Screen::Colony(d.colony),
                        Screen::Colony(_) if self.from_list => Screen::Colonies,
                        Screen::Colonies => Screen::Galaxy,
                        Screen::Colony(_) => Screen::Galaxy,
                        Screen::Galaxy => {
                            self.map.fleet = None;
                            self.map.star = None;
                            self.map.course_fleet = None;
                            Screen::Galaxy
                        }
                    };
                }
            } else if self.summary.is_none() && key(Key::R) {
                self.research = true;
            } else if self.summary.is_none()
                && matches!(self.screen, Screen::Galaxy)
                && (key(Key::Space) || key(Key::Enter))
            {
                command = Some(PlayerCommand::EndTurn);
            }
        }
        let mut visit = None;
        let mut open_list = None;
        match &mut self.screen {
            Screen::Colonies => {
                self.from_list = true;
                let nav = CentralPanel::default()
                    .show(ctx, |ui| {
                        self.colonies.show(ui, &self.game, c, a, &mut command)
                    })
                    .inner;
                match nav {
                    Some(colonies::Action::Accounts(id)) => {
                        self.accounts = Some(super::accounts::Account::Colony(id))
                    }
                    Some(colonies::Action::Back) => {
                        self.from_list = false;
                        self.screen = Screen::Galaxy;
                    }
                    Some(colonies::Action::Surface(id)) => {
                        self.resident = None;
                        self.screen = Screen::Colony(id);
                    }
                    Some(colonies::Action::Queue(id)) => {
                        self.queue_from_list = true;
                        self.screen =
                            Screen::Build(Box::new(Construction::new(&self.game.colonies()[&id])));
                    }
                    None => {}
                }
            }
            Screen::Galaxy => {
                self.from_list = false;
                self.queue_from_list = false;
                let active = self.game.encounter().is_none()
                    && self.summary.is_none()
                    && !self.research
                    && self.ops.is_none()
                    && self.prospects.is_none()
                    && self.detail.is_none();
                let (w, h) = (ctx.screen_rect().width(), ctx.screen_rect().height());
                SidePanel::right("command rail")
                    .exact_width((h * 0.224).clamp(110., w * 0.19))
                    .resizable(false)
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        ui.add_enabled_ui(active, |ui| {
                            if let Some(order) = rail(ui, &self.game, c, a) {
                                match order {
                                    RailAction::Budget => {
                                        self.accounts = Some(super::accounts::Account::Budget(
                                            self.game.empires()[&self.game.player_empire()]
                                                .tax_percent,
                                        ))
                                    }
                                    RailAction::Turn => command = Some(PlayerCommand::EndTurn),
                                    RailAction::Colonies(food) => open_list = Some(food),
                                    RailAction::Research => self.research = true,
                                }
                            }
                        });
                    });
                TopBottomPanel::bottom("command deck")
                    .exact_height((h * 0.085).clamp(46., 75.))
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        let r = ui.max_rect();
                        ui.painter()
                            .rect_filled(r, 0., Color32::from_rgb(30, 29, 39));
                        a.bezel(ui.painter(), r);
                        let p = Panel::new(r, vec2(640., 44.));
                        for (i, label) in [
                            "Home colony",
                            "Reports",
                            "Research",
                            "Planets",
                            "− Zoom",
                            "+ Zoom",
                            "Fit",
                            "Save",
                            "Load",
                            "New game",
                            "Fleets",
                        ]
                        .iter()
                        .enumerate()
                        {
                            let width = 622. / 11.;
                            let area = p.area(9. + i as f32 * width, 1., width - 1., 43.);
                            let clicked = a.deck_button(ui, p, area, label).clicked();
                            if clicked && active {
                                match i {
                                    10 => self.ops = Some(Default::default()),
                                    0 => {
                                        visit = self
                                            .game
                                            .colonies()
                                            .values()
                                            .find(|col| col.owner == self.game.player_empire())
                                            .map(|col| Destination::Colony(col.id))
                                    }
                                    1 => self.summary = Some(0),
                                    2 => self.research = true,
                                    3 => self.prospects = Some(Default::default()),
                                    4 => self.map.zoom_by(0.8),
                                    5 => self.map.zoom_by(1.25),
                                    6 => self.map.fit(&self.game),
                                    7 => action = Some(MenuAction::Save),
                                    8 => action = Some(MenuAction::Load),
                                    _ => action = Some(MenuAction::Setup),
                                }
                            }
                        }
                    });
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    ui.add_enabled_ui(active, |ui| {
                        self.map.show(ui, &self.game, c, a, &mut command, active);
                        if self
                            .map
                            .fleet
                            .is_some_and(|id| self.game.fleets().contains_key(&id))
                        {
                            inspector::fleet(
                                ui,
                                &self.game,
                                c,
                                a,
                                &mut self.map,
                                &mut command,
                                &mut self.detail,
                            );
                        } else if let Some(id) = inspector::system(
                            ui,
                            (&self.game, c),
                            a,
                            &mut self.map,
                            &mut self.planet,
                            &mut self.prospects,
                            &mut command,
                        ) {
                            visit = Some(Destination::Colony(id));
                        }
                    });
                });
            }
            Screen::Colony(id) => {
                let id = *id;
                let next = CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        colony::surface(
                            ui,
                            &self.game,
                            c,
                            a,
                            &self.game.colonies()[&id],
                            &mut self.resident,
                            &mut command,
                        )
                    })
                    .inner;
                match next {
                    Some(colony::ColonyAction::Accounts) => {
                        self.accounts = Some(super::accounts::Account::Colony(id))
                    }
                    Some(colony::ColonyAction::Transport) => {
                        if let Some(r) = self.resident {
                            self.colonies.transport(id, r, None);
                        }
                    }
                    Some(colony::ColonyAction::Return) => {
                        self.resident = None;
                        self.map.star = None;
                        self.map.course_fleet = None;
                        self.screen = if self.from_list {
                            Screen::Colonies
                        } else {
                            Screen::Galaxy
                        };
                    }
                    Some(colony::ColonyAction::Change) => {
                        self.queue_from_list = false;
                        self.resident = None;
                        self.screen =
                            Screen::Build(Box::new(Construction::new(&self.game.colonies()[&id])))
                    }
                    None => {}
                }
            }
            Screen::Build(draft) => {
                let done = CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| draft.show(ui, &self.game, c, a, &mut command))
                    .inner;
                if std::mem::take(&mut draft.show_fleet_ops) {
                    self.ops = Some(super::fleet_ops::FleetOps::at(
                        draft.colony,
                        draft.remove_refit.take(),
                    ));
                }
                if done {
                    self.screen = if self.queue_from_list {
                        Screen::Colonies
                    } else {
                        Screen::Colony(draft.colony)
                    };
                }
            }
        }
        if let Some(ops) = &mut self.ops
            && !ops.show(ctx, &self.game, c, a, &mut command)
        {
            self.ops = None;
            if let Screen::Build(d) = &mut self.screen {
                d.refresh_after_fleet_order(&self.game.colonies()[&d.colony]);
            }
        }
        if let Some(food) = open_list {
            self.screen = Screen::Colonies;
            if food {
                self.colonies.focus_food();
            }
        }
        if self
            .accounts
            .as_mut()
            .is_some_and(|a| a.show(ctx, &self.game, c, &mut command))
        {
            self.accounts = None;
        }
        self.colonies.confirm(ctx, &self.game, c, &mut command);
        if let Some(target) = visit {
            self.visit(target);
        }
        if let Some(first) = self.summary {
            let mut close = false;
            let mut jump = None;
            let modal = Modal::new("turn summary".into())
                .frame(Frame::NONE)
                .backdrop_color(Color32::from_black_alpha(35))
                .show(ctx, |ui| {
                    let scale = (ctx.screen_rect().height() / 520.).clamp(1., 1.7);
                    let (r, _) = ui.allocate_exact_size(vec2(380., 350.) * scale, Sense::hover());
                    picture(ui, &a.panels[&PanelArt::TurnSummary], r);
                    let p = Panel::new(r, vec2(380., 350.));
                    ui.scope_builder(
                        UiBuilder::new().max_rect(p.area(18., 44., 330., 263.)),
                        |ui| {
                            ScrollArea::vertical().show(ui, |ui| {
                                if self.feed.is_empty() {
                                    ui.weak("No reports yet.");
                                }
                                for report in self.feed.iter().skip(first) {
                                    if ui
                                        .add(
                                            Button::new(
                                                RichText::new(&report.message)
                                                    .color(Color32::LIGHT_GREEN)
                                                    .size(15. * scale),
                                            )
                                            .frame(false)
                                            .wrap(),
                                        )
                                        .clicked()
                                    {
                                        jump = Some(report.target);
                                    }
                                }
                            });
                        },
                    );
                    close = plate(
                        ui,
                        p.area(142., 321., 95., 26.),
                        "close summary",
                        "Close turn summary",
                    )
                    .clicked();
                });
            if close || modal.should_close() {
                self.summary = None;
            }
            if let Some(target) = jump {
                self.visit(target);
            }
        }
        if self.research {
            self.research =
                research::show(ctx, &self.game, c, a, &mut command, &mut self.evolution);
            if !self.research {
                self.evolution = None;
            }
        }
        if let Some(prospects) = &mut self.prospects
            && !prospects.show(ctx, &self.game, c, &mut command)
        {
            self.prospects = None;
        }
        if let Some(s) = self.detail.and_then(|id| self.game.ships().get(&id)) {
            let mut closed = false;
            let m = Modal::new("ship detail".into()).show(ctx, |ui| {
                super::prospects::detail(ui, c, s);
                if let Ok((warp, range)) = self.game.ship_movement(c, s.id) {
                    ui.label(format!("Speed {warp} pc/turn · Supply range {range} pc"));
                }
                closed = ui.button("Return").clicked();
            });
            if closed || m.should_close() {
                self.detail = None;
            }
        }
        if self.summary.is_none()
            && matches!(self.screen, Screen::Galaxy)
            && self.ops.is_none()
            && self.prospects.is_none()
            && !self.research
            && let Some((ship, planet)) = arrived
        {
            let p = &self.game.planets()[&planet];
            let s = &self.game.ships()[&ship];
            let outpost = s.hull_id == "outpost_ship";
            Modal::new("settlement confirmation".into()).show(ctx, |ui| {
                ui.heading(if outpost {
                    "Establish outpost"
                } else {
                    "Found colony"
                });
                ui.label(format!(
                    "Deploy {} at {} {}?",
                    s.name,
                    self.game.stars()[&p.star_id].name,
                    p.orbit + 1
                ));
                ui.label(if outpost {
                    "The vessel becomes an unpopulated supply base."
                } else {
                    "The vessel establishes a populated settlement."
                });
                let legal = self.game.settlement_eligible(s.owner, p.id, outpost);
                if !legal {
                    ui.label("This orbit has since been settled.");
                }
                if ui.add_enabled(legal, Button::new("Deploy")).clicked() {
                    command = Some(PlayerCommand::DecideSettlement { ship, accept: true });
                }
                if ui.button("Decline · retain vessel").clicked() {
                    command = Some(PlayerCommand::DecideSettlement {
                        ship,
                        accept: false,
                    });
                }
            });
        }
        super::encounter::show(ctx, &self.game, c, a, &mut command, &mut action);
        if let Some(cmd) = command {
            let before = self.game.turn();
            let moved = if let PlayerCommand::MoveFleet { fleet_id, .. } = &cmd {
                Some(*fleet_id)
            } else {
                None
            };
            let build = if let PlayerCommand::ConfigureQueue { colony_id, .. } = &cmd {
                Some(*colony_id)
            } else {
                None
            };
            match self.game.apply_command(c, self.game.player_empire(), cmd) {
                Ok(events) => {
                    if let Some(id) = moved {
                        self.map.fleet = Some(id);
                        self.map.course_fleet = None;
                    }
                    if let Some(id) = build {
                        self.screen = if self.queue_from_list {
                            Screen::Colonies
                        } else {
                            Screen::Colony(id)
                        };
                    }
                    let mut count = 0;
                    for e in &events {
                        if let TurnEvent::FleetDetached { fleet } = e {
                            self.map.fleet = Some(*fleet);
                            self.map.course_fleet = None;
                        }
                        if let Some(report) = Report::from_event(&self.game, c, e) {
                            self.feed.push_back(report);
                            count += 1;
                        }
                    }
                    while self.feed.len() > 80 {
                        self.feed.pop_front();
                    }
                    self.map.fleet = self
                        .map
                        .fleet
                        .filter(|id| self.game.fleets().contains_key(id));
                    if count > 0
                        && (self.game.turn() != before
                            || events
                                .iter()
                                .any(|e| matches!(e, TurnEvent::ColonyFounded { .. })))
                    {
                        self.summary = Some(self.feed.len().saturating_sub(count));
                    }
                }
                Err(e) => action = Some(MenuAction::Notice(e.to_string())),
            }
        }
        action
    }
}

enum RailAction {
    Colonies(bool),
    Budget,
    Turn,
    Research,
}
fn rail(ui: &mut Ui, g: &GameState, c: &ContentRegistry, a: &Art) -> Option<RailAction> {
    let p = Panel::new(ui.max_rect(), vec2(111., 480.));
    ui.painter().image(
        a.console.id(),
        p.rect,
        Rect::from_min_max(pos2(529. / 640., 0.), pos2(1., 1.)),
        Color32::WHITE,
    );
    p.text(
        ui,
        p.area(13., 24., 75., 18.),
        format!("{:.1}", g.stardate()),
        13.,
        Color32::WHITE,
    );
    let empire = &g.empires()[&g.player_empire()];
    if let Ok(s) = g.empire_summary(c, empire.id) {
        let colonies = g
            .colonies()
            .values()
            .filter(|col| col.owner == empire.id)
            .count();
        let fleets = g.fleets().values().filter(|f| f.owner == empire.id).count();
        let research = empire
            .active_research
            .as_ref()
            .and_then(|id| c.techs().get(id))
            .map(|t| {
                format!(
                    "{} · {}/{} RP · {}% chance next turn",
                    t.name,
                    empire.research_progress,
                    empire.research_cost(c, t),
                    breakthrough_chance(
                        empire.research_cost(c, t),
                        empire.research_progress,
                        s.research_per_turn
                    )
                )
            })
            .unwrap_or_else(|| "Select research".into());
        for (i, (value, tip)) in [
            (
                format!("{} ({:+}) BC", s.treasury, s.net_income),
                format!("Treasury · {:+} BC per turn", s.net_income),
            ),
            (
                if colonies == 1 {
                    "1 colony".into()
                } else {
                    format!("{colonies} colonies")
                },
                "Colonies".into(),
            ),
            (
                format!("{:+} food", s.food_net),
                format!(
                    "{} food delivered · {} unmet · {} reserved freight · {} free",
                    s.freight_used, s.unmet_food, s.freight_reserved, s.freight_free
                ),
            ),
            (
                format!("{}/{} CP", s.command_used, s.command_capacity),
                format!(
                    "{fleets} fleets · {} BC excess command upkeep",
                    s.command_cost
                ),
            ),
            (format!("{} RP", s.research_per_turn), research.clone()),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = p.area(14., 98. + i as f32 * 74., 71., 20.);
            ui.painter()
                .rect_filled(rect, 0., Color32::from_black_alpha(185));
            p.text(ui, rect, value, 11., Color32::WHITE);
            if i == 2 {
                let freight = p.area(10., 119. + i as f32 * 74., 78., 14.);
                ui.painter()
                    .rect_filled(freight, 0., Color32::from_black_alpha(185));
                p.text(
                    ui,
                    freight,
                    format!("{} unmet · {} free", s.unmet_food, s.freight_free),
                    9.,
                    AMBER,
                );
            }
            let hit = p.area(12., 47. + i as f32 * 74., 75., 72.);
            if i == 4 {
                if plate(ui, hit, "research", &research)
                    .on_hover_text(tip)
                    .clicked()
                {
                    return Some(RailAction::Research);
                }
            } else if i == 0 || i == 3 {
                if plate(ui, hit, ("budget", i), &tip)
                    .on_hover_text(tip)
                    .clicked()
                {
                    return Some(RailAction::Budget);
                }
            } else if i == 1 || i == 2 {
                if plate(ui, hit, ("colonies", i), &tip)
                    .on_hover_text(&tip)
                    .clicked()
                {
                    return Some(RailAction::Colonies(i == 2));
                }
            } else {
                ui.interact(hit, ui.id().with(i), Sense::hover())
                    .on_hover_text(tip);
            }
        }
    }
    if plate(ui, p.area(12., 436., 77., 36.), "turn", "End turn")
        .on_hover_text(format!("End turn {} (Space)", g.turn()))
        .clicked()
    {
        return Some(RailAction::Turn);
    }
    None
}
pub fn turns(n: Option<u32>) -> String {
    n.map_or_else(|| "stalled".into(), |n| format!("{n}t"))
}

impl Report {
    fn from_event(g: &GameState, c: &ContentRegistry, event: &TurnEvent) -> Option<Self> {
        let player = g.player_empire();
        let (message, target) = match event {
            TurnEvent::Occupation {
                colony,
                star,
                owner,
                previous,
                message,
            } if *owner == player || *previous == player => (
                message.clone(),
                colony
                    .filter(|id| g.colonies().get(id).is_some_and(|col| col.owner == player))
                    .map_or(Destination::System(*star), Destination::Colony),
            ),
            TurnEvent::Battle(r) => (
                format!(
                    "Battle of {} · {} holds orbit after {} rounds",
                    g.stars().get(&r.target.star)?.name,
                    g.empires()
                        .get(&if r.attacker_won {
                            r.target.attacker
                        } else {
                            r.target.defender
                        })?
                        .name,
                    r.rounds
                ),
                Destination::System(r.target.star),
            ),
            TurnEvent::ColonyReport {
                turn,
                owner,
                colony,
                report:
                    ColonyReport::Disposal {
                        ship: Some(id),
                        asset,
                        refund,
                        ..
                    },
            } if *owner == player => (
                format!(
                    "Turn {turn} · Sold {asset} (#{}) for {refund} BC to meet expenses.",
                    id.0
                ),
                Destination::Colony(*colony),
            ),
            TurnEvent::ColonyReport {
                turn,
                owner,
                colony,
                report,
            } if *owner == player => {
                let name = &g.colonies().get(colony)?.name;
                let detail = match report {
                    ColonyReport::Construction(s) => s.clone(),
                    ColonyReport::Disposal { asset, refund, .. } => {
                        format!("sold {asset} for {refund} BC to meet expenses")
                    }
                    ColonyReport::Birth(r) => format!("resident #{} born", r.0),
                    ColonyReport::Loss(r) => format!("resident #{} lost to deprivation", r.0),
                    ColonyReport::Arrival(r) => format!("resident #{} arrived", r.0),
                    ColonyReport::TransitLoss(r) => format!("settler #{} lost on arrival", r.0),
                    ColonyReport::Freight(n) => format!("completed {n} freight units"),
                    ColonyReport::HousingEnded => "Housing finished at capacity".into(),
                    ColonyReport::Shortage { food, industry } => {
                        format!("unmet demand · {food} food, {industry} PP")
                    }
                };
                (
                    format!("Turn {turn} · {name} · {detail}"),
                    Destination::Colony(*colony),
                )
            }
            TurnEvent::OutpostEstablished {
                owner,
                star,
                planet,
                ..
            } if *owner == player => (
                format!(
                    "Outpost established at {} {}. Fleet supply extended.",
                    g.stars()[star].name,
                    g.planets()[planet].orbit + 1
                ),
                Destination::System(*star),
            ),
            TurnEvent::StarExplored { empire, star_id } if *empire == player => (
                format!("Survey complete at {}.", g.stars().get(star_id)?.name),
                Destination::System(*star_id),
            ),
            TurnEvent::FleetArrived { fleet_id, star_id }
                if g.fleets().get(fleet_id)?.owner == player =>
            {
                (
                    format!(
                        "Fleet {} arrived at {}.",
                        fleet_id.0,
                        g.stars().get(star_id)?.name
                    ),
                    Destination::Fleet(*fleet_id, *star_id),
                )
            }
            TurnEvent::ColonyFounded { colony_id, .. }
                if g.colonies().get(colony_id)?.owner == player =>
            {
                (
                    format!("Founded the colony of {}.", g.colonies()[colony_id].name),
                    Destination::Colony(*colony_id),
                )
            }
            TurnEvent::BuildingCompleted {
                colony_id,
                building_id,
                turn,
                ..
            } if g.colonies().get(colony_id)?.owner == player => {
                let col = &g.colonies()[colony_id];
                let next = col.build_queue.first().map_or_else(
                    || "Queue is empty.".to_owned(),
                    |item| format!("Next up is {}.", item.label(c)),
                );
                (
                    format!(
                        "Turn {turn} · {} finished construction of {}. {next}",
                        col.name,
                        c.buildings().get(building_id)?.name
                    ),
                    Destination::Colony(*colony_id),
                )
            }
            TurnEvent::ShipRefitted {
                colony,
                ship,
                name,
                turn,
            } if g.colonies().get(colony)?.owner == player => {
                let yard = &g.colonies()[colony];
                (
                    format!("Turn {turn} · {} finished refitting {name}.", yard.name),
                    Destination::Ship(*ship, yard.star_id),
                )
            }
            TurnEvent::ShipBuilt {
                turn,
                ship_id,
                star_id,
                ..
            } if g.ships().get(ship_id)?.owner == player => (
                format!(
                    "Turn {turn} · {} launched {}.",
                    g.stars()[star_id].name,
                    g.ships()[ship_id].name
                ),
                Destination::Ship(*ship_id, *star_id),
            ),
            TurnEvent::ArtifactDiscovery {
                empire,
                star_id,
                grants,
            } if *empire == player => {
                let names = grants
                    .iter()
                    .filter_map(|k| c.techs().get(k))
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let discovery = if names.is_empty() {
                    "Site surveyed. No new application.".into()
                } else {
                    format!("Learned {names}.")
                };
                (
                    format!("Artifacts at {}. {discovery}", g.stars().get(star_id)?.name),
                    Destination::Research,
                )
            }
            TurnEvent::HyperAdvanced {
                empire,
                tech_id,
                level,
            } if *empire == player => (
                format!("{} reached level {level}.", c.techs().get(tech_id)?.name),
                Destination::Research,
            ),
            TurnEvent::TechResearched { empire, tech_id } if *empire == player => (
                format!("Research completed on {}.", c.techs().get(tech_id)?.name),
                Destination::Research,
            ),
            _ => return None,
        };
        Some(Self { message, target })
    }
}
