use super::colonies::{self, Colonies};
use super::console::{self, Control, GameMenu};
use super::reports::{self, Summary};
use super::{art::*, colony, construction::Construction, inspector, map::StarMap, research};
use antares_sim::*;
use eframe::egui::*;
use std::collections::VecDeque;

pub enum MenuAction {
    Quit,
    Slots(bool),
    Audio,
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
    arrival_ships: VecDeque<(ShipId, StarId)>,
    founding: Option<super::founding::Founding>,
    council: super::council::Chamber,
    ending: super::endgame::Presentation,
    news: super::news::News,
    pub game: GameState,
    battlefield: super::battlefield::Battlefield,
    occupation: super::encounter::OccupationView,
    map: StarMap,
    game_menu: GameMenu,
    help: Option<String>,
    colonies: Colonies,
    accounts: Option<super::accounts::Account>,
    from_list: bool,
    queue_from_list: bool,
    screen: Screen,
    prospects: Option<super::prospects::Prospects>,
    detail: Option<ShipId>,
    ops: Option<super::fleet_ops::FleetOps>,
    research: bool,
    selector: research::Selector,
    breakthrough: bool,
    surface: colony::Surface,
    summary: Option<Summary>,
    return_summary: Option<Summary>,
    discoveries: VecDeque<String>,
    science: Option<reports::Discovery>,
    surveys: VecDeque<StarId>,
    emissaries: VecDeque<EmpireId>,
    first_contacts: VecDeque<EmpireId>,
    deferred_bases: std::collections::BTreeSet<ColonyId>,
    empty_yards: VecDeque<ColonyId>,
    quiet_since: Option<std::time::Instant>,
    officers: Option<super::officers::Personnel>,
    officer_offer: Option<super::officers::Offer>,
    diplomacy: Option<super::diplomacy::Races>,
    info: super::info::Info,
    defense: Option<StarId>,
    defense_from_info: bool,
    colony_from_info: bool,
    planet_prefs: (usize, [bool; 5]),
    fleet_filters: [bool; 2],
    feed: VecDeque<Report>,
}
impl Campaign {
    pub fn slot_backdrop(&mut self, ctx: &Context, c: &ContentRegistry, a: &Art) {
        console::panels(ctx, &self.game, c, a, false);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            ui.disable();
            self.map.show(ui, &self.game, c, a, &mut None, false);
            console::game_key(ui, a, ui.max_rect());
        });
    }
    pub fn feedback_view(&self) -> serde_json::Value {
        let (base, colony) = match &self.screen {
            Screen::Galaxy => ("Galaxy", None),
            Screen::Colonies => ("Colonies", None),
            Screen::Colony(id) => ("Colony", Some(*id)),
            Screen::Build(yard) => (
                if yard.designer.is_some() {
                    "Ship designer"
                } else {
                    "Construction"
                },
                Some(yard.colony),
            ),
        };
        let mut overlays = Vec::new();
        for (visible, name) in [
            (
                matches!(self.screen, Screen::Galaxy)
                    && self.map.star.is_some()
                    && self.map.fleet.is_none(),
                "System",
            ),
            (self.map.fleet.is_some(), "Fleet"),
            (self.ops.is_some(), "Fleet Operations"),
            (self.prospects.is_some(), "Planets"),
            (self.info.open, "Info"),
            (self.accounts.is_some(), "Accounts"),
            (self.defense.is_some(), "Defense"),
            (self.detail.is_some(), "Ship detail"),
            (self.officers.is_some(), "Officers"),
            (self.diplomacy.is_some(), "Diplomacy"),
            (self.officer_offer.is_some(), "Officer offer"),
            (self.research, "Research"),
            (self.breakthrough, "Mutation"),
            (!self.discoveries.is_empty(), "Discovery"),
            (self.summary.is_some(), "Turn Summary"),
            (!self.surveys.is_empty(), "Survey"),
            (self.founding.is_some(), "Colony founding"),
            (self.game.ending().is_some(), "Ending"),
            (self.game.council().meeting.is_some(), "Council"),
            (self.game.pending_news().is_some(), "News"),
            (self.help.is_some(), "Help"),
            (self.game_menu.open, "Game menu"),
        ] {
            if visible {
                overlays.push(name);
            }
        }
        if let Some(encounter) = self.game.encounter() {
            overlays.push(match encounter {
                Encounter::Tactical(_) => "Tactical battle",
                Encounter::Orbit(_) => "Orbital decision",
                Encounter::Targets(_) => "Encounter targets",
                Encounter::Result(_) => "Battle result",
            });
        }
        serde_json::json!({"screen":base, "overlays":overlays, "turn": self.game.turn(),
            "campaign": self.game.campaign_id(), "star":self.map.star, "fleet":self.map.fleet,
            "colony":colony, "selected_ships":self.map.selected_ships, "selected_residents":self.surface.residents,
            "ship_detail":self.detail, "tactical":self.game.encounter().and_then(|enc| matches!(enc, Encounter::Tactical(_)).then(||self.battlefield.feedback_view()))})
    }
    pub fn save_slot(
        &self,
        slots: &mut super::slots::Slots,
        content: &ContentRegistry,
    ) -> Result<std::path::PathBuf, String> {
        let staged = self.game_menu.staged_game(&self.game, content)?;
        slots.write(staged.as_ref().unwrap_or(&self.game))
    }
    pub fn finish_menu(
        &mut self,
        content: &ContentRegistry,
        prefs: &mut super::preferences::Preferences,
    ) -> Result<(), String> {
        self.game_menu.finish(&mut self.game, content, prefs)
    }
    pub fn managing(&self) -> bool {
        matches!(self.screen, Screen::Colonies)
            || self.ops.is_some()
            || self.prospects.is_some()
            || self.info.open
            || self.defense.is_some()
    }
    pub fn covers_map(&self) -> bool {
        self.founding.is_some()
            || self.managing()
            || self.research
            || self.breakthrough
            || !self.discoveries.is_empty()
            || !self.surveys.is_empty()
            || self.summary.is_some()
            || self.game.encounter().is_some()
            || self.game.pending_news().is_some()
            || self.game.council().meeting.is_some()
            || self.game.ending().is_some()
    }
    pub fn notice_space(&self, screen: Rect) -> Option<(Rect, Option<Rect>)> {
        match self.screen {
            Screen::Galaxy if self.map.viewport.is_positive() => {
                Some((self.map.viewport, self.map.popup_rect))
            }
            Screen::Colonies => Some((Panel::scene_rect(screen).area(107., 365., 265., 55.), None)),
            Screen::Colony(_) => Some((Panel::scene_rect(screen).area(0., 158., 290., 89.), None)),
            _ => None,
        }
    }

    pub fn new(
        game: GameState,
        c: &ContentRegistry,
        prefs: &super::preferences::Preferences,
    ) -> Self {
        let home = game
            .colonies()
            .values()
            .find(|c| c.owner == game.player_empire())
            .map(|c| c.star_id);
        let map = StarMap::new(&game, home);
        let breakthrough = game.empires()[&game.player_empire()].can_evolve();
        let mut feed = game.empires()[&game.player_empire()].intel.reports.clone();
        if feed.is_empty() {
            feed.extend(
                game.event_log()
                    .iter()
                    .filter_map(|ev| Report::from_event(&game, c, game.player_empire(), ev)),
            );
        }
        let mut campaign = Self {
            arrival_ships: VecDeque::new(),
            founding: None,
            council: Default::default(),
            ending: Default::default(),
            news: Default::default(),
            battlefield: Default::default(),
            occupation: Default::default(),
            game,
            map,
            game_menu: Default::default(),
            help: None,
            colonies: Colonies::default(),
            officers: None,
            officer_offer: None,
            diplomacy: None,
            accounts: None,
            from_list: false,
            queue_from_list: false,
            screen: Screen::Galaxy,
            prospects: None,
            detail: None,
            ops: None,
            research: false,
            selector: Default::default(),
            breakthrough,
            surface: Default::default(),
            summary: None,
            return_summary: None,
            discoveries: VecDeque::new(),
            science: None,
            surveys: VecDeque::new(),
            emissaries: VecDeque::new(),
            first_contacts: VecDeque::new(),
            deferred_bases: Default::default(),
            empty_yards: VecDeque::new(),
            quiet_since: None,
            info: Default::default(),
            planet_prefs: (0, [false, false, false, false, true]),
            fleet_filters: [true, true],
            defense: None,
            defense_from_info: false,
            colony_from_info: false,
            feed,
        };
        // A saved pending bulletin precedes the other reports of this turn.
        let pending = campaign.game.pending_news();
        let interrupted = pending.is_some()
            && campaign.game.event_log().iter().any(|e| match e {
                TurnEvent::News { observer, report } => {
                    *observer == campaign.game.player_empire() && Some(report) == pending
                }
                _ => false,
            });
        if interrupted && campaign.game.encounter().is_none() {
            let events = campaign.game.event_log().to_vec();
            campaign.prepare_reports(c, prefs, &events, true);
        }
        campaign
    }
    fn prepare_reports(
        &mut self,
        c: &ContentRegistry,
        prefs: &super::preferences::Preferences,
        events: &[TurnEvent],
        advanced: bool,
    ) {
        let player = self.game.player_empire();
        if advanced {
            self.deferred_bases.clear();
        }
        let mut summary = Summary::default();

        for e in events {
            if let TurnEvent::FleetArrived { fleet_id, star_id } = e
                && let Some(fleet) = self
                    .game
                    .fleets()
                    .get(fleet_id)
                    .filter(|f| f.owner == player)
            {
                self.arrival_ships.extend(
                    fleet
                        .ships
                        .iter()
                        .filter(|id| {
                            let ship = &self.game.ships()[id];
                            !self.game.missions().contains_key(id)
                                && (ship.hull_id == "outpost_ship"
                                    || c.hulls()[&ship.hull_id].can_colonize)
                        })
                        .map(|ship| (*ship, *star_id)),
                );
            }
            if let Some(report) = Report::from_event(&self.game, c, self.game.player_empire(), e) {
                match e {
                    TurnEvent::FirstContact { observer, other } if *observer == player => {
                        self.first_contacts.push_back(*other)
                    }
                    TurnEvent::TechResearched { tech_id, .. } if advanced => {
                        self.discoveries.push_back(tech_id.clone())
                    }
                    TurnEvent::StarExplored { star_id, .. }
                        if self.game.empires()[&player].race(c).trait_levels[27] == 0 =>
                    {
                        self.surveys.push_back(*star_id)
                    }
                    _ => {}
                }
                if let Some(mut row) = reports::Row::new(e, &report, player) {
                    row.localize(&self.game, c, e, &report);
                    summary.rows.push(row);
                }
                let yard = match e {
                    TurnEvent::BuildingCompleted { colony_id, .. } => Some(*colony_id),
                    TurnEvent::ShipBuilt { colony_id, .. } => *colony_id,
                    TurnEvent::ShipRefitted { colony, .. } => Some(*colony),
                    TurnEvent::ColonyReport {
                        colony,
                        report:
                            ColonyReport::Freight(_)
                            | ColonyReport::HousingEnded
                            | ColonyReport::Construction(_),
                        ..
                    } => Some(*colony),
                    _ => None,
                };
                if let Some(id) = yard
                    && self
                        .game
                        .colonies()
                        .get(&id)
                        .is_some_and(|col| col.owner == player && col.build_queue.is_empty())
                    && !self.empty_yards.contains(&id)
                {
                    self.empty_yards.push_back(id);
                }
            }
        }
        let empire = &self.game.empires()[&self.game.player_empire()];
        let discovery = events.iter().any(|event| match event {
            TurnEvent::TechResearched { empire, .. } | TurnEvent::HyperAdvanced { empire, .. } => {
                *empire == player
            }
            _ => false,
        });
        if discovery
            && empire.active_research.is_none()
            && c.techs().values().any(|t| empire.can_research(c, t))
        {
            self.breakthrough = true;
        }

        if advanced {
            self.emissaries.extend(
                self.game
                    .incoming_offers(player)
                    .map(|o| o.from)
                    .chain(self.game.incoming_deals(player).map(|o| o.from))
                    .filter(|other| {
                        self.game
                            .relationship(player, *other)
                            .is_none_or(|rel| !rel.ignored)
                    })
                    .chain(
                        self.game
                            .pending_frames(player)
                            .map(|incident| incident.victim),
                    )
                    .collect::<std::collections::BTreeSet<_>>(),
            );
        }
        if (advanced
            || events
                .iter()
                .any(|e| matches!(e, TurnEvent::ColonyFounded { .. })))
            && (summary.qualifies(prefs) || self.summary.is_some())
        {
            self.summary
                .get_or_insert_with(Summary::default)
                .rows
                .extend(summary.rows);
        }
    }
    pub fn track(
        &self,
        a: &Art,
        prefs: &super::preferences::Preferences,
    ) -> Option<super::audio::Track> {
        if let Some(news) = self.news.current(&self.game) {
            if news.scene == Some(NewsScene::RaidMovie) {
                Some(super::audio::Track::Movie)
            } else if news.incursion {
                Some(super::audio::Track::Incursion)
            } else {
                (prefs.gnn
                    && super::news::is_bulletin(news)
                    && super::news::installed_story(a, &self.game, news).is_some())
                .then_some(super::audio::Track::News)
            }
        } else if self.battlefield.final_frame.is_some()
            || matches!(self.game.encounter(), Some(Encounter::Tactical(_)))
        {
            Some(super::audio::Track::Battle)
        } else if self.game.ending().is_some() {
            self.ending
                .playing(&self.game)
                .then_some(super::audio::Track::Movie)
        } else if self.game.council().meeting.is_some() {
            Some(super::audio::Track::Council)
        } else if (self.research && self.selector.mandatory)
            || self.breakthrough
            || !self.discoveries.is_empty()
        {
            Some(super::audio::Track::Science)
        } else if let Some(track) = self.diplomacy.as_ref().and_then(|view| view.music) {
            Some(super::audio::Track::Audience(track))
        } else if matches!(&self.screen, Screen::Build(d) if d.designer.is_some()) {
            Some(super::audio::Track::Design)
        } else {
            None
        }
    }
    fn visit(&mut self, target: Destination) {
        if matches!(target, Destination::Research) {
            self.research = true;
            return;
        }
        if let Destination::Government(id) = target {
            self.diplomacy = Some(super::diplomacy::Races::at(id));
            return;
        }
        if matches!(self.screen, Screen::Colonies)
            && let Destination::Colony(id) = target
        {
            self.colonies.focus_row(id);
        }
        self.screen = Screen::Galaxy;
        self.map.close_fleet();
        match target {
            Destination::Officer(id) => {
                self.officers = Some(super::officers::Personnel::new(Some(id)))
            }
            Destination::Government(_) => unreachable!(),
            Destination::Research => self.research = true,
            Destination::Ship(id, star) => {
                let at = if let Some(f) = self.game.fleet_of(id) {
                    self.map.open_fleet(f.id, None);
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
            Destination::Approach(_, id) => {
                self.map.focus(&self.game.stars()[&id]);
                self.defense = Some(id);
            }
            Destination::System(id) => self.map.focus(&self.game.stars()[&id]),
            Destination::Fleet(id, at) => {
                let orbit = self.game.fleets().get(&id).and_then(|f| match f.location {
                    FleetLocation::Orbiting(s) => Some(s),
                    _ => None,
                });
                self.map.focus(&self.game.stars()[&orbit.unwrap_or(at)]);
                if self.game.fleets().contains_key(&id) {
                    self.map.open_fleet(id, None);
                }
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
                self.map.remembered.insert(col.star_id, col.planet_id);
                self.screen = Screen::Colony(id);
            }
        }
    }
    fn foreign_fleet_at_colony(&self, content: &ContentRegistry) -> bool {
        let player = self.game.player_empire();
        self.game
            .fleets()
            .values()
            .filter(|f| f.owner != player)
            .any(|fleet| {
                let target = match fleet.location {
                    FleetLocation::Orbiting(star) => star,
                    FleetLocation::InTransit { destination, .. } => destination,
                };
                self.game.colonies().values().any(|colony| {
                    colony.owner == player && !colony.outpost && colony.star_id == target
                }) && !self.game.detected_ships(content, player, fleet).is_empty()
            })
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut super::audio::Audio,
        prefs: &mut super::preferences::Preferences,
    ) -> Option<MenuAction> {
        if self.quiet_since.is_some()
            && ctx.input(|i| {
                i.pointer.any_down()
                    || i.events.iter().any(|event| {
                        matches!(
                            event,
                            Event::Key { pressed: true, .. }
                                | Event::PointerButton { pressed: true, .. }
                                | Event::MouseWheel { .. }
                        )
                    })
            })
        {
            self.quiet_since = None;
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space));
        }
        self.map.prefs = *prefs;
        if let Some(first) = self.news.current(&self.game) {
            let on_map = (!first.incursion
                && (!prefs.gnn
                    || !super::news::is_bulletin(first)
                    || super::news::installed_story(a, &self.game, first).is_none()))
                || first.scene == Some(NewsScene::RaidMovie);
            if on_map {
                console::panels(ctx, &self.game, c, a, false);
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    ui.add_enabled_ui(false, |ui| {
                        self.map.show(ui, &self.game, c, a, &mut None, false);
                        console::game_key(ui, a, ui.max_rect());
                    });
                });
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
                return Some(MenuAction::Save);
            }
            let command = self.news.show(ctx, &self.game, c, a, audio, prefs);
            if let Some(cmd) = command
                && let Err(e) = self.game.apply_command(c, self.game.player_empire(), cmd)
            {
                return Some(MenuAction::Notice(e.to_string()));
            }
            return None;
        }
        if let Some((before, field)) = self.battlefield.final_frame.take() {
            self.battlefield
                .show(ctx, &before, c, a, &field, prefs.animations);
            audio.combat(self.battlefield.take_sounds(), c);
            if self.battlefield.playing() {
                self.battlefield.final_frame = Some((before, field));
            } else {
                self.battlefield = Default::default();
            }
            ctx.request_repaint();
            return None;
        }
        if let Some(Encounter::Tactical(b)) = self.game.encounter() {
            let before = self.game.turn();
            let (cmd, menu) = self
                .battlefield
                .show(ctx, &self.game, c, a, b, prefs.animations);
            audio.combat(self.battlefield.take_sounds(), c);
            if let Some(cmd) = cmd {
                let before_battle = self.game.clone();
                match self.game.apply_command(c, self.game.player_empire(), cmd) {
                    Err(e) => return Some(MenuAction::Notice(e.to_string())),
                    Ok(events) => {
                        if self.game.turn() != before {
                            self.prepare_reports(c, prefs, &events, true);
                            self.feed = self.game.empires()[&self.game.player_empire()]
                                .intel
                                .reports
                                .clone();
                        }
                        if !matches!(self.game.encounter(), Some(Encounter::Tactical(_)))
                            && !events
                                .iter()
                                .any(|e| matches!(e, TurnEvent::CombatEnded(_)))
                        {
                            self.battlefield = Default::default();
                        }
                        for event in events {
                            if let TurnEvent::CombatEnded(field) = event {
                                self.battlefield.final_frame = Some((before_battle, field));
                                break;
                            }
                        }
                    }
                }
            }
            return menu;
        }
        if self.game.ending().is_some() {
            return self
                .ending
                .show(ctx, &self.game, c, a, audio, prefs.animations);
        }
        if self.game.council().meeting.is_some() {
            let (command, menu) = self.council.show(ctx, &self.game, c, a, prefs.animations);
            if let Some(cmd) = command {
                match self.game.apply_command(c, self.game.player_empire(), cmd) {
                    Ok(events) => {
                        audio.cue(41);
                        self.feed.extend(events.iter().filter_map(|ev| {
                            Report::from_event(&self.game, c, self.game.player_empire(), ev)
                        }));
                        if self.game.council().meeting.is_none() {
                            self.council = Default::default();
                        }
                        if let Some(enemy) = self.game.council().final_war {
                            return Some(MenuAction::Notice(format!(
                                "Final war with {}. The Council has consolidated the other governments.",
                                self.game.empires()[&enemy].name
                            )));
                        }
                    }
                    Err(e) => return Some(MenuAction::Notice(e.to_string())),
                }
            }
            return menu;
        }
        if let Some(panel) = &mut self.officers {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
                return Some(MenuAction::Save);
            }

            let result = panel.show(ctx, &self.game, c, a);
            match result {
                Some(super::officers::Action::Close) => self.officers = None,
                Some(super::officers::Action::Order(cmd)) => {
                    if let Err(e) = self.game.apply_command(c, self.game.player_empire(), cmd) {
                        return Some(MenuAction::Notice(e.to_string()));
                    }
                }
                None => {}
            }
            return None;
        }
        if let Some(view) = &mut self.diplomacy {
            let result = view.show(ctx, &self.game, c, a, prefs.animations);
            if let Some(cmd) = view.deployment()
                && let Err(e) = self.game.apply_command(c, self.game.player_empire(), cmd)
            {
                view.deployment_failed();
                return Some(MenuAction::Notice(e.to_string()));
            }
            return match result {
                Some(super::diplomacy::Action::Close) => {
                    self.diplomacy = None;
                    None
                }
                Some(super::diplomacy::Action::Save) => Some(MenuAction::Save),
                Some(super::diplomacy::Action::Order(cmd)) => {
                    let gift = match &cmd {
                        PlayerCommand::OfferDeal {
                            deal: Deal::GiftCash(_),
                            ..
                        } => Some(163),
                        PlayerCommand::OfferDeal {
                            deal: Deal::GiftTech(_),
                            ..
                        } => Some(161),
                        PlayerCommand::OfferDeal {
                            deal: Deal::PayTribute(_),
                            ..
                        } => Some(162),
                        PlayerCommand::OfferDeal {
                            deal: Deal::GiveSystem(_),
                            ..
                        } => Some(164),
                        _ => None,
                    };
                    let treaty = match &cmd {
                        PlayerCommand::Negotiate { other, terms } => Some((*other, *terms)),
                        _ => None,
                    };
                    match self.game.apply_command(c, self.game.player_empire(), cmd) {
                        Ok(events) => {
                            for event in &events {
                                if let Some(report) = Report::from_event(
                                    &self.game,
                                    c,
                                    self.game.player_empire(),
                                    event,
                                ) {
                                    view.reply = report.message.clone();
                                    self.feed.push_back(report);
                                }
                            }
                            if let Some(entry) = gift {
                                view.original_reply(entry);
                            }
                            if let Some((other, terms)) = treaty
                                && self
                                    .game
                                    .incoming_offers(self.game.player_empire())
                                    .all(|o| o.from != other)
                                && let Some(relation) =
                                    self.game.relationship(self.game.player_empire(), other)
                            {
                                view.reply_to_treaty(terms, relation);
                            }
                            None
                        }
                        Err(e) => Some(MenuAction::Notice(e.to_string())),
                    }
                }
                None => None,
            };
        }
        if matches!(self.screen, Screen::Galaxy)
            && self.game.encounter().is_none()
            && !self.managing()
            && !self.research
            && self.officer_offer.is_none()
        {
            if self.founding.is_none() {
                let arrived = self
                    .game
                    .missions()
                    .iter()
                    .find(|(s, p)| {
                        self.game.ships()[s].owner == self.game.player_empire()
                            && self.game.fleet_of(**s).is_some_and(|f| {
                                f.location
                                    == FleetLocation::Orbiting(self.game.planets()[p].star_id)
                            })
                    })
                    .map(|(ship, planet)| (*ship, *planet));
                let mut next = arrived.map(|(id, _)| id);
                while next.is_none()
                    && let Some((ship, star)) = self.arrival_ships.pop_front()
                {
                    if self
                        .game
                        .fleet_of(ship)
                        .is_some_and(|f| f.location == FleetLocation::Orbiting(star))
                        && self.game.stars()[&star].planets.iter().any(|pid| {
                            self.game
                                .settlement_order(c, self.game.player_empire(), ship, *pid)
                                .is_ok()
                        })
                    {
                        next = Some(ship);
                    }
                }
                if let Some(ship) = next {
                    self.founding = super::founding::Founding::new(&self.game, ship);
                } else if let Some(col) = self.game.colonies().values().find(|col| {
                    col.owner == self.game.player_empire()
                        && col.completed_bases > 0
                        && !self.deferred_bases.contains(&col.id)
                        && self.game.colony_base_sites(col).next().is_some()
                }) {
                    self.founding = Some(super::founding::Founding::base(col));
                }
            }
            if let Some(founding) = &mut self.founding {
                self.quiet_since = None;
                if !founding.has_landing() {
                    console::panels(ctx, &self.game, c, a, false);
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        ui.add_enabled_ui(false, |ui| {
                            self.map.show(ui, &self.game, c, a, &mut None, false);
                            console::game_key(ui, a, ui.max_rect());
                        });
                    });
                }
                match founding.show(ctx, &mut self.game, c, a, audio, prefs.animations) {
                    Err(e) => return Some(MenuAction::Notice(e)),
                    Ok(true) => {
                        let star = founding.star;
                        self.map.close_fleet();
                        self.map.focus(&self.game.stars()[&star]);
                        match founding.source {
                            super::founding::SettlementSource::Ship(_, fleet)
                                if self.game.fleets().contains_key(&fleet) =>
                            {
                                self.map.open_fleet(fleet, Some(star))
                            }
                            super::founding::SettlementSource::Base(source) => {
                                if let Some(new) = founding.settled {
                                    self.screen = Screen::Colony(new);
                                } else {
                                    self.deferred_bases.insert(source);
                                }
                            }
                            _ => {}
                        }
                        self.founding = None;
                        self.feed = self.game.empires()[&self.game.player_empire()]
                            .intel
                            .reports
                            .clone();
                    }
                    Ok(false) => {}
                }
                return None;
            }
        }
        if let Screen::Colony(id) = self.screen
            && self.game.colonies()[&id].establishment_notice
        {
            let acknowledged = CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_enabled_ui(false, |ui| {
                        colony::surface(
                            ui,
                            &self.game,
                            c,
                            a,
                            &self.game.colonies()[&id],
                            &mut self.surface,
                            &mut None,
                        )
                    });
                    super::news::established(ui, a, &self.game.colonies()[&id].name)
                })
                .inner;
            if acknowledged {
                audio.cue(41);
            }
            if acknowledged
                && let Err(e) = self.game.apply_command(
                    c,
                    self.game.player_empire(),
                    PlayerCommand::AcknowledgeSettlement { colony: id },
                )
            {
                return Some(MenuAction::Notice(e.to_string()));
            }
            return None;
        }
        if matches!(self.screen, Screen::Galaxy) && std::mem::take(&mut self.colony_from_info) {
            self.info.open = true;
        }
        if matches!(self.screen, Screen::Galaxy) && self.return_summary.is_some() {
            self.summary = self.return_summary.take();
        }
        if self.game.encounter().is_none() {
            if let Some(id) = self.discoveries.front()
                && let Some(tech) = c.techs().get(id)
            {
                let scene = self.science.get_or_insert_with(|| {
                    reports::Discovery::new(
                        ctx,
                        a,
                        tech,
                        &self.game.empires()[&self.game.player_empire()].race(c),
                    )
                });
                if scene.show(ctx, a, &self.game, c, tech, prefs.animations) {
                    if let Some(next) = self.discoveries.get(1).and_then(|id| c.techs().get(id)) {
                        scene.next_application(ctx, a, next);
                        self.discoveries.pop_front();
                    } else if scene.finish(ctx, a, prefs.animations) {
                        self.discoveries.pop_front();
                        self.science = None;
                    }
                    ctx.request_repaint();
                }
                return None;
            }
            if self.breakthrough {
                self.research = true;
                self.selector.mandatory = true;
                self.breakthrough = false;
            }
        }
        if self.officer_offer.is_none()
            && matches!(self.screen, Screen::Galaxy)
            && !self.managing()
            && !self.research
            && !self.breakthrough
            && self.game.encounter().is_none()
            && self.accounts.is_none()
            && self.detail.is_none()
            && self.help.is_none()
            && !self.game_menu.open
            && let Some(visitor) = self.game.officers().values().find(|o| {
                o.owner == Some(self.game.player_empire()) && o.service == Service::Visiting
            })
        {
            self.officer_offer = Some(super::officers::Offer::new(visitor.id));
            self.quiet_since = None;
        }
        self.battlefield = Default::default();
        let mut command = None;
        let mut action = None;
        let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let reports_ready = self.officer_offer.is_none()
            && !self.research
            && self.game.encounter().is_none()
            && matches!(self.screen, Screen::Galaxy);
        if reports_ready
            && self.surveys.is_empty()
            && let Some(other) = self.first_contacts.pop_front()
        {
            self.diplomacy = Some(super::diplomacy::Races::first_contact(other));
            self.emissaries.retain(|e| *e != other);
            return None;
        }
        if reports_ready
            && self.surveys.is_empty()
            && let Some(other) = self.emissaries.pop_front()
        {
            let incident = self
                .game
                .pending_frames(self.game.player_empire())
                .any(|v| v.victim == other);
            self.diplomacy = Some(super::diplomacy::Races::incoming(other, incident));
            return None;
        }
        if reports_ready
            && self.surveys.is_empty()
            && self.summary.is_none()
            && let Some(id) = self.empty_yards.pop_front()
            && let Some(col) = self.game.colonies().get(&id)
            && col.owner == self.game.player_empire()
            && col.build_queue.is_empty()
        {
            self.queue_from_list = false;
            self.screen = Screen::Build(Box::new(Construction::new(col)));
        }
        if self.officer_offer.is_none()
            && self.summary.is_none()
            && self.surveys.is_empty()
            && self.game.encounter().is_none()
            && !self.game_menu.open
            && self.help.is_none()
            && !ctx.wants_keyboard_input()
            && self.accounts.is_none()
            && !matches!(&self.screen,Screen::Build(b) if b.designer.is_some() || b.choosing_design || b.confirming)
            && !self.info.open
            && self.defense.is_none()
            && self.ops.is_none()
            && self.prospects.is_none()
            && self.detail.is_none()
            && self.colonies.dialog.is_none()
            && !self.research
            && self.map.fleet_list.is_none()
            && !ctx.memory(|m| m.any_popup_open())
        {
            if key(Key::Escape) {
                if (matches!(self.screen, Screen::Colonies) && self.colonies.cancel_hand())
                    || self.map.preview.take().is_some()
                    || !std::mem::take(&mut self.surface.residents).is_empty()
                {
                    return None;
                }
                if let Screen::Build(draft) = &mut self.screen
                    && !draft.cancel()
                {
                    return None;
                }
                self.screen = match &self.screen {
                    Screen::Build(_) if self.queue_from_list => Screen::Colonies,
                    Screen::Build(d) => Screen::Colony(d.colony),
                    Screen::Colony(_) if self.from_list => Screen::Colonies,
                    Screen::Colonies => Screen::Galaxy,
                    Screen::Colony(_) => Screen::Galaxy,
                    Screen::Galaxy => {
                        if !self.map.selected_ships.is_empty() {
                            self.map.selected_ships.clear();
                        } else if self.map.fleet.is_some() {
                            self.map.close_fleet();
                        } else if self.map.world_order.take().is_none()
                            && self.map.star.take().is_none()
                        {
                            self.game_menu.open = true;
                        }
                        Screen::Galaxy
                    }
                };
            } else if let Screen::Colony(current) = self.screen
                && let Some(forward) = ctx.input(|i| {
                    i.events.iter().find_map(|ev| match ev {
                        Event::Text(text) if text == "<" => Some(true),
                        Event::Text(text) if text == ">" => Some(false),
                        _ => None,
                    })
                })
            {
                let owned = self
                    .game
                    .colonies()
                    .values()
                    .filter(|c| c.owner == self.game.player_empire() && !c.outpost)
                    .map(|c| c.id)
                    .collect::<Vec<_>>();
                if let Some(i) = owned.iter().position(|id| *id == current) {
                    let n = owned.len();
                    let col = &self.game.colonies()[&owned[if forward {
                        (i + 1) % n
                    } else {
                        (i + n - 1) % n
                    }]];
                    self.map.remembered.insert(col.star_id, col.planet_id);
                    self.surface.residents.clear();
                    self.screen = Screen::Colony(col.id);
                }
            } else if self.summary.is_none() && key(Key::I) {
                self.info.enter();
            } else if self.summary.is_none() && key(Key::R) {
                audio.cue(41);
                self.research = true;
            } else if self.summary.is_none()
                && matches!(self.screen, Screen::Galaxy)
                && ctx.input(|i| {
                    i.events.iter().any(|event| {
                        matches!(
                            event,
                            Event::Key {
                                key: Key::Space | Key::Enter,
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
                })
                && (key(Key::Space) || (!ctx.memory(|m| m.focused().is_some()) && key(Key::Enter)))
            {
                command = Some(PlayerCommand::EndTurn);
            }
        }
        let mut visit = None;
        let mut open_list = false;
        match &mut self.screen {
            _ if self.research && self.selector.mandatory => {
                research::scientist_room(ctx, &self.game, c, a)
            }
            Screen::Colonies => {
                self.from_list = true;
                let nav = CentralPanel::default()
                    .show(ctx, |ui| {
                        self.colonies.show(ui, &self.game, c, a, &mut command)
                    })
                    .inner;
                match nav {
                    Some(colonies::Action::Accounts(id)) => {
                        self.accounts = Some(super::accounts::Account::Buy(id))
                    }
                    Some(colonies::Action::Back) => {
                        self.from_list = false;
                        self.screen = Screen::Galaxy;
                    }
                    Some(colonies::Action::Surface(id)) => {
                        self.surface.residents.clear();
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
                let active = self.officer_offer.is_none()
                    && self.game.encounter().is_none()
                    && self.summary.is_none()
                    && self.surveys.is_empty()
                    && !self.research
                    && !self.info.open
                    && self.defense.is_none()
                    && self.ops.is_none()
                    && self.prospects.is_none()
                    && self.detail.is_none();
                let active = active
                    && !self.game_menu.open
                    && self.accounts.is_none()
                    && self.help.is_none();
                let h = ctx.screen_rect().height();
                if let Some(start) = self.quiet_since.take()
                    && active
                    && !prefs.wait
                {
                    if start.elapsed() >= std::time::Duration::from_millis(550) {
                        command = Some(PlayerCommand::EndTurn);
                    } else {
                        self.quiet_since = Some(start);
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                }
                let mut control = console::panels(ctx, &self.game, c, a, active);
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    ui.add_enabled_ui(active, |ui| {
                        if let Some(cue) = self.map.show(ui, &self.game, c, a, &mut command, active)
                        {
                            audio.cue(cue);
                        }
                        if let Some(id) = self.map.enter_colony.take() {
                            visit = Some(Destination::Colony(id));
                        }
                        let game_key = console::game_key(ui, a, ui.max_rect());
                        if game_key.clicked() || game_key.secondary_clicked() {
                            control = Some((Control::Game, game_key));
                        }
                        if self.map.preview.is_some() {
                            return;
                        }
                        if self
                            .map
                            .fleet
                            .is_some_and(|id| self.game.fleets().contains_key(&id))
                        {
                            match super::fleet::show(ui, &self.game, c, a, &mut self.map) {
                                Some(super::fleet::FleetAction::Settle(ship)) => {
                                    self.founding =
                                        super::founding::Founding::new(&self.game, ship);
                                    audio.cue(41);
                                }
                                Some(super::fleet::FleetAction::Detail(id)) => {
                                    self.detail = Some(id);
                                    audio.cue(41);
                                }
                                Some(super::fleet::FleetAction::Order(cmd)) => {
                                    command = Some(cmd);
                                    audio.cue(41);
                                }
                                Some(super::fleet::FleetAction::Cue(cue)) => audio.cue(cue),
                                None => {}
                            }
                        } else if let Some(world) =
                            inspector::system(ui, &self.game, c, a, &mut self.map)
                        {
                            match world {
                                inspector::WorldAction::Enter(id) => {
                                    self.surface.residents.clear();
                                    self.screen = Screen::Colony(id);
                                    audio.cue(41);
                                }
                                inspector::WorldAction::Inspect(text) => {
                                    self.help = Some(text);
                                    audio.cue(41);
                                }
                                inspector::WorldAction::Close => audio.cue(40),
                                inspector::WorldAction::Fleet(id) => {
                                    self.map.open_fleet(id, self.map.star);
                                    audio.cue(41);
                                }
                                inspector::WorldAction::Order(cmd) => {
                                    command = Some(cmd);
                                    audio.cue(41);
                                }
                                inspector::WorldAction::Prospects(pid) => {
                                    let mut list = super::prospects::Prospects::default();
                                    (list.sort, list.filters) = self.planet_prefs;
                                    list.target = Some(pid);
                                    self.prospects = Some(list);
                                    audio.cue(41);
                                }
                            }
                        }
                    });
                });
                let active = active && self.map.fleet_list.is_none();
                if active && key(Key::H) {
                    visit = self
                        .game
                        .colonies()
                        .values()
                        .find(|col| col.owner == self.game.player_empire() && !col.outpost)
                        .map(|col| Destination::Colony(col.id));
                }
                let key_control = active
                    .then(|| {
                        [
                            (Key::C, Control::Colonies),
                            (Key::P, Control::Planets),
                            (Key::F, Control::Fleets),
                        ]
                        .into_iter()
                        .find(|(k, _)| key(*k))
                        .map(|(_, v)| v)
                    })
                    .flatten();
                let control = control
                    .map(|(k, r)| (k, r.secondary_clicked()))
                    .or(key_control.map(|k| (k, false)));
                if let Some((ctrl, right)) = control {
                    use Control::*;
                    if right {
                        self.help = Some(ctrl.help().into());
                    } else {
                        if ctrl != Turn {
                            audio.cue(
                                if matches!(
                                    ctrl,
                                    Game | Treasury | Command | Food | Freighters | Research
                                ) {
                                    41
                                } else {
                                    40
                                },
                            );
                        }
                        match ctrl {
                            Game => self.game_menu.open = true,
                            Turn => command = Some(PlayerCommand::EndTurn),
                            Colonies => open_list = true,
                            Planets => {
                                let mut view = super::prospects::Prospects::default();
                                (view.sort, view.filters) = self.planet_prefs;
                                self.prospects = Some(view);
                            }
                            Fleets => {
                                let mut ops = super::fleet_ops::FleetOps::default();
                                ops.roster.group = self.map.fleet;
                                ops.roster.filters = self.fleet_filters;
                                self.ops = Some(ops);
                            }
                            ZoomIn | ZoomOut => self.map.start_zoom(ctrl == ZoomIn),
                            Leaders => self.officers = Some(Default::default()),
                            Races => self.diplomacy = Some(Default::default()),
                            Info => self.info.enter(),
                            Research => self.research = true,
                            Treasury => self.accounts = Some(super::accounts::Account::Budget),
                            Freighters => {
                                self.accounts = Some(super::accounts::Account::Freighters(0))
                            }
                            Command | Food => {
                                if let Ok(s) =
                                    self.game.empire_summary(c, self.game.player_empire())
                                {
                                    self.help = Some(if ctrl == Command {
                                        format!(
                                            "Command points\n{}",
                                            super::accounts::command_summary(&self.game, c, a, &s)
                                        )
                                    } else {
                                        format!(
                                            "Food balance\n{}",
                                            super::accounts::food_summary(&self.game, c, a, &s)
                                        )
                                    });
                                }
                            }
                        }
                    }
                }
                if active && let Some(pos) = ctx.pointer_hover_pos() {
                    let size = a.cursor.size_vec2() * (h / 480.).clamp(1., 2.);
                    ctx.set_cursor_icon(CursorIcon::None);
                    ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("strategic pointer")))
                        .image(
                            a.cursor.id(),
                            Rect::from_min_size(pos, size),
                            UV,
                            Color32::WHITE,
                        );
                }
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
                            &mut self.surface,
                            &mut command,
                        )
                    })
                    .inner;
                match next {
                    Some(colony::ColonyAction::Accounts) => {
                        self.accounts = Some(super::accounts::Account::Buy(id))
                    }
                    Some(colony::ColonyAction::Help(message)) => {
                        self.accounts = Some(super::accounts::Account::Detail(message))
                    }
                    Some(colony::ColonyAction::Sale(key)) => {
                        self.accounts = Some(super::accounts::Account::Sale(id, key))
                    }
                    Some(colony::ColonyAction::Leaders(selected)) => {
                        self.officers = Some(super::officers::Personnel::new(selected))
                    }
                    Some(colony::ColonyAction::Transport) => {
                        if let [r] = self.surface.residents.as_slice() {
                            self.colonies.transport(id, *r, None);
                        }
                    }
                    Some(colony::ColonyAction::Return) => {
                        self.surface.residents.clear();
                        audio.cue(40);
                        self.screen = if self.from_list {
                            Screen::Colonies
                        } else {
                            Screen::Galaxy
                        };
                    }
                    Some(colony::ColonyAction::Sister(target)) => {
                        let col = &self.game.colonies()[&target];
                        self.map.remembered.insert(col.star_id, col.planet_id);
                        self.surface.residents.clear();
                        self.screen = Screen::Colony(target);
                        audio.cue(41);
                    }
                    Some(colony::ColonyAction::Change) => {
                        self.queue_from_list = false;
                        self.surface.residents.clear();
                        self.screen =
                            Screen::Build(Box::new(Construction::new(&self.game.colonies()[&id])))
                    }
                    None => {}
                }
            }
            Screen::Build(draft) => {
                let done = CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        if self.ops.is_some() {
                            ui.disable();
                        }
                        draft.show(ui, &self.game, c, a, &mut command, prefs.delete_products)
                    })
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
            self.fleet_filters = ops.roster.filters;
            self.ops = None;
            if let Screen::Build(d) = &mut self.screen {
                d.refresh_after_fleet_order(&self.game.colonies()[&d.colony]);
            }
        }
        if let Some(ops) = &mut self.ops
            && std::mem::take(&mut ops.roster.leaders)
        {
            self.officers = Some(super::officers::Personnel::from_fleet(
                &self.game,
                ops.roster.group,
            ));
        }
        if open_list {
            self.screen = Screen::Colonies;
        }
        if self
            .accounts
            .as_mut()
            .is_some_and(|account| account.show(ctx, &self.game, c, a, &mut command))
        {
            self.accounts = None;
        }
        if let Some(message) = &self.help {
            let (title, body) = message.split_once('\n').unwrap_or(("Galaxy help", message));
            if matches!(title, "Food balance" | "Command points") {
                if super::news::strategic_notice(
                    ctx,
                    a,
                    if title == "Command points" {
                        &a.command_labels[17]
                    } else {
                        &a.economy_labels[23]
                    },
                    body,
                ) {
                    self.help = None;
                }
            } else {
                let modal = super::management::utility_dialog(
                    ctx,
                    a,
                    "strategic help",
                    title,
                    vec2(475., 230.),
                    |ui| {
                        ScrollArea::vertical()
                            .max_height(ui.available_height() - 40.)
                            .show(ui, |ui| super::management::reading(ui, a, body));
                        super::management::action_key(ui, a, "Return", true).clicked()
                    },
                );
                if modal.inner || modal.should_close() {
                    self.help = None;
                }
            }
        }
        if self.game_menu.open {
            action = self.game_menu.show(ctx, a, audio, &mut self.game, c, prefs);
        }
        self.colonies.confirm(ctx, &self.game, c, a, &mut command);
        if let Some(target) = visit {
            self.visit(target);
        }
        if reports_ready && let Some(&star) = self.surveys.front() {
            if reports::survey(ctx, a, &self.game, c, star) {
                self.surveys.pop_front();
            }
            return None;
        }
        if reports_ready && let Some(summary) = &mut self.summary {
            match summary.show(ctx, a, &self.game) {
                Some(reports::Action::Close) => self.summary = None,
                Some(reports::Action::Visit(id)) => {
                    self.return_summary = self.summary.take();
                    self.from_list = false;
                    self.surface.residents.clear();
                    self.screen = Screen::Colony(id);
                }
                None => {}
            }
            return None;
        }
        if self.info.open
            && let Some(target) = self.info.show(ctx, &self.game, c, a, &self.feed)
        {
            self.colony_from_info = matches!(target, Destination::Colony(_));
            self.defense_from_info = matches!(target, Destination::Approach(..));
            self.visit(target);
        }
        if let Some(star) = self.defense {
            let done = super::info::defense(
                ctx,
                &self.game,
                c,
                a,
                star,
                self.defense_from_info,
                &mut command,
            );
            if done {
                if std::mem::take(&mut self.defense_from_info) {
                    self.info.open = true;
                }
                self.defense = None;
            }
        }
        if self.research {
            self.research = self
                .selector
                .show(ctx, &self.game, c, a, audio, &mut command);
            if !self.research {
                self.selector = Default::default();
            }
        }
        if let Some(prospects) = &mut self.prospects
            && !prospects.show(ctx, &self.game, c, a, &mut command)
        {
            self.planet_prefs = (prospects.sort, prospects.filters);
            self.prospects = None;
        }
        if let Some(s) = self.detail.and_then(|id| self.game.ships().get(&id)) {
            let m = super::management::utility_dialog(
                ctx,
                a,
                "ship detail",
                &s.name,
                vec2(490., 345.),
                |ui| {
                    ScrollArea::vertical()
                        .max_height(ui.available_height() - 40.)
                        .show(ui, |ui| {
                            super::prospects::ship_stats(ui, c, s);
                            if let Ok((warp, range)) = self.game.ship_movement(c, s.id) {
                                ui.label(format!("Speed {warp} pc/turn · Supply range {range} pc"));
                            }
                        });
                    super::management::action_key(ui, a, "Return", true).clicked()
                },
            );
            if m.inner || m.should_close() {
                self.detail = None;
            }
        }
        if self.quiet_since.is_some() {
            Area::new("quiet turn date".into())
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .interactable(false)
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::window(ui.style()).show(ui, |ui| {
                        ui.heading(format!(
                            "{} · {:.1}",
                            self.game.empires()[&self.game.player_empire()].name,
                            self.game.stardate()
                        ));
                    });
                });
        }
        if let Some(offer) = &mut self.officer_offer {
            if let Some(super::officers::Action::Order(cmd)) =
                offer.show(ctx, &self.game, c, a, false)
            {
                match self.game.apply_command(c, self.game.player_empire(), cmd) {
                    Ok(_) => self.officer_offer = None,
                    Err(e) => return Some(MenuAction::Notice(e.to_string())),
                }
            }
            return None;
        }
        self.occupation.animations = prefs.animations;
        super::encounter::show(
            ctx,
            &self.game,
            c,
            a,
            &mut command,
            &mut action,
            &mut self.occupation,
        );
        if let Some(cmd) = command {
            self.quiet_since = None;
            let before = self.game.turn();
            let moved = matches!(
                cmd,
                PlayerCommand::MoveShips { .. } | PlayerCommand::MoveFleet { .. }
            );
            let world_order = matches!(
                cmd,
                PlayerCommand::UnloadTransports { .. } | PlayerCommand::DispatchSettler { .. }
            );
            let build = if let PlayerCommand::ConfigureQueue { colony_id, .. } = &cmd {
                Some(*colony_id)
            } else {
                None
            };
            let publication = if let PlayerCommand::PublishDesign { previous, .. } = &cmd {
                Some(previous.map(|(id, _)| id))
            } else {
                None
            };
            let end_turn = matches!(cmd, PlayerCommand::EndTurn);
            if end_turn
                && prefs.autosave_due(self.game.turn())
                && let Err(e) = self.game.save_to_file(super::slots::checkpoint())
            {
                return Some(MenuAction::Notice(format!(
                    "Turn held. Could not write Continue checkpoint: {e}"
                )));
            }
            let roster = self.ops.as_mut().filter(|ops| ops.yard.is_none());
            let roster_order = roster.as_ref().map(|_| cmd.clone());
            let result = self.game.apply_command(c, self.game.player_empire(), cmd);
            if let (Some(ops), Some(order)) = (roster, &roster_order) {
                ops.roster
                    .completed(order, result.as_ref().err().map(ToString::to_string));
            }
            match result {
                Ok(events) => {
                    if let (Some(previous), Screen::Build(draft)) = (publication, &mut self.screen)
                    {
                        let empire = &self.game.empires()[&self.game.player_empire()];
                        let id = previous.or_else(|| empire.library.keys().next_back().copied());
                        if let Some(offer) = id.and_then(|id| empire.design_offer(c, id).ok()) {
                            draft.published(offer);
                        }
                    }
                    if world_order {
                        self.map.world_order = None;
                    }
                    if moved && self.defense.take().is_some() {
                        self.defense_from_info = false;
                    }
                    if moved && self.ops.is_none() {
                        self.map.dock_origin = None;
                        self.map.close_fleet();
                    }
                    if let Some(id) = build {
                        self.screen = if self.queue_from_list {
                            Screen::Colonies
                        } else {
                            Screen::Colony(id)
                        };
                    }
                    let advanced = self.game.turn() != before;
                    self.prepare_reports(c, prefs, &events, advanced);
                    for e in &events {
                        if let TurnEvent::FleetDetached { fleet } = e
                            && !moved
                        {
                            self.map.open_fleet(*fleet, None);
                        }
                    }
                    self.feed.extend(events.iter().filter_map(|e| {
                        Report::from_event(&self.game, c, self.game.player_empire(), e)
                    }));
                    self.feed.drain(..self.feed.len().saturating_sub(100));
                    self.map.fleet = self.map.fleet.filter(|id| {
                        self.game.fleets().get(id).is_some_and(|f| {
                            !self
                                .game
                                .detected_ships(c, self.game.player_empire(), f)
                                .is_empty()
                        })
                    });
                    if self.summary.is_none()
                        && end_turn
                        && self.game.turn() != before
                        && !prefs.wait
                        && self.surveys.is_empty()
                        && self.emissaries.is_empty()
                        && self.empty_yards.is_empty()
                        && !self.foreign_fleet_at_colony(c)
                        && !events.iter().any(|event| {
                            matches!(
                                event,
                                TurnEvent::ShipBuilt { .. }
                                    | TurnEvent::TechResearched { .. }
                                    | TurnEvent::ColonyFounded { .. }
                            ) && Report::from_event(&self.game, c, self.game.player_empire(), event)
                                .is_some()
                        })
                        && self.game.pending_news().is_none()
                        && self.game.encounter().is_none()
                        && self.game.council().meeting.is_none()
                        && self.game.ending().is_none()
                    {
                        self.quiet_since = Some(std::time::Instant::now());
                        ctx.request_repaint();
                    }
                }
                Err(_) if roster_order.is_some() => (),
                Err(e) => action = Some(MenuAction::Notice(e.to_string())),
            }
        }
        action
    }
}
