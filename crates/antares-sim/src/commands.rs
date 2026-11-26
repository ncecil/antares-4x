use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerCommand {
    CastBallot(Option<EmpireId>),
    CouncilRuling(CouncilDecision),
    BribeDragon {
        target: BattleTarget,
        destination: StarId,
    },
    AcknowledgeNews,
    AcknowledgeBroadcast,
    Officer {
        id: LeaderId,
        order: OfficerOrder,
    },
    DeploySpies(BTreeMap<EmpireId, Network>),
    AssignSpies {
        target: EmpireId,
        count: u32,
        mission: SpyMission,
    },
    ResolveFrame {
        incident: u64,
        frame: bool,
    },
    OfferDeal {
        other: EmpireId,
        deal: Deal,
    },
    IgnoreMessages {
        other: EmpireId,
        ignored: bool,
    },
    Negotiate {
        other: EmpireId,
        terms: Terms,
    },
    Answer {
        offer: u64,
        accept: bool,
    },
    StageInvasion {
        planet: PlanetId,
        rally: StarId,
    },
    CancelInvasion,
    LaunchInvasion {
        ships: BTreeSet<ShipId>,
    },
    Intercept {
        ship: ShipId,
        star: StarId,
    },
    Tactical(TacticalCommand),
    ShipInitiative(bool),
    DecideBattle {
        target: BattleTarget,
        engage: bool,
    },
    AcknowledgeBattle,
    Orbit(OrbitOrder),
    Eradication {
        colony: ColonyId,
        enabled: bool,
    },
    LaunchPortal {
        fleet: FleetId,
        include_local_warships: bool,
    },
    InspectTargets {
        fleet: FleetId,
    },
    BeginCustomRefit {
        quote: Box<CustomRefitOffer>,
    },
    BeginRefit {
        quote: Box<RefitOffer>,
    },
    RemoveRefit {
        colony: ColonyId,
        ship: ShipId,
    },
    Relocate {
        colony: ColonyId,
        target: Option<StarId>,
    },
    ScrapShips {
        quote: ScrapOffer,
    },
    CancelSettlementOrder {
        ship: ShipId,
        target: PlanetId,
    },
    RenameShip {
        ship: ShipId,
        name: String,
    },
    DispatchGuardedSettler {
        ship: ShipId,
        target: PlanetId,
    },
    DispatchSettler {
        ship: ShipId,
        target: PlanetId,
    },
    LandSettler {
        ship: ShipId,
        target: PlanetId,
    },
    NameSettledSystem {
        colony: ColonyId,
        name: String,
    },
    DeployColonyBase {
        colony: ColonyId,
        planet: PlanetId,
    },
    AcknowledgeSettlement {
        colony: ColonyId,
    },
    DecideSettlement {
        ship: ShipId,
        accept: bool,
    },
    SplitFleet {
        fleet: FleetId,
        ships: BTreeSet<ShipId>,
    },
    PublishDesign {
        colony: ColonyId,
        previous: Option<(DesignId, u32)>,
        fit: Blueprint,
        quoted: Box<ShipQuote>,
    },
    RetireDesign {
        colony: ColonyId,
        id: DesignId,
        revision: u32,
    },
    Buy {
        colony_id: ColonyId,
        head: BuildItem,
        price: i32,
    },
    Sell {
        colony_id: ColonyId,
        building: String,
    },
    SetTax {
        percent: u8,
    },
    Policy {
        colony_id: ColonyId,
        auto_build: bool,
        repeat: bool,
    },
    Transfer {
        source: ColonyId,
        resident: ResidentId,
        destination: ColonyId,
        accept_loss: bool,
    },
    TransferToJob {
        source: ColonyId,
        resident: ResidentId,
        destination: ColonyId,
        job: Job,
        accept_loss: bool,
    },
    ScrapFreight {
        units: u32,
    },
    UnloadTransports {
        fleet: FleetId,
        ships: BTreeSet<ShipId>,
        target: PlanetId,
    },
    MoveShips {
        fleet: FleetId,
        ships: BTreeSet<ShipId>,
        destination: StarId,
    },
    MoveFleet {
        fleet_id: FleetId,
        destination: StarId,
    },
    ColonizePlanet {
        fleet_id: FleetId,
        planet_id: PlanetId,
    },
    AssignResidents {
        colony_id: ColonyId,
        residents: Vec<ResidentId>,
        job: Job,
    },
    AssignResident {
        colony_id: ColonyId,
        resident_id: ResidentId,
        job: Job,
    },
    SetPopulationJobs {
        colony_id: ColonyId,
        farmers: u32,
        workers: u32,
        scientists: u32,
    },
    ConfigureQueue {
        colony_id: ColonyId,
        queue: Vec<BuildItem>,
        auto_build: bool,
        repeat: bool,
    },
    SetBuildQueue {
        colony_id: ColonyId,
        queue: Vec<BuildItem>,
    },
    SelectResearch {
        tech_id: String,
    },
    Evolve {
        choices: Vec<TraitChoice>,
    },
    EndTurn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnEvent {
    CombatFeedback(Vec<CombatCue>),
    CombatEnded(Box<TacticalBattle>),
    News {
        observer: EmpireId,
        report: Report,
    },
    Officer {
        owner: EmpireId,
        id: LeaderId,
        message: String,
    },
    CrisisUpdate {
        observer: EmpireId,
        event_id: String,
        target: Destination,
        message: String,
    },
    BeastActivity {
        observer: EmpireId,
        victim: Option<(EmpireId, ShipId)>,
        message: String,
    },
    FirstContact {
        observer: EmpireId,
        other: EmpireId,
    },
    Diplomatic {
        #[serde(default)]
        initiator: Option<EmpireId>,
        observer: EmpireId,
        other: EmpireId,
        message: String,
    },
    Incoming {
        observer: EmpireId,
        fleet: FleetId,
        star: StarId,
        eta: u32,
        seen: u32,
    },
    ObservedBattle {
        observer: EmpireId,
        star: StarId,
    },
    Occupation {
        #[serde(default)]
        alert: Option<OccupationAlert>,
        colony: Option<ColonyId>,
        star: StarId,
        owner: EmpireId,
        previous: EmpireId,
        message: String,
    },
    Battle(Box<BattleReport>),
    ShipRefitted {
        colony: ColonyId,
        ship: ShipId,
        name: String,
        turn: u32,
    },
    OutpostEstablished {
        owner: EmpireId,
        ship: ShipId,
        planet: PlanetId,
        star: StarId,
    },
    FleetDetached {
        fleet: FleetId,
    },
    ColonyReport {
        turn: u32,
        owner: EmpireId,
        colony: ColonyId,
        report: ColonyReport,
    },
    StarExplored {
        empire: EmpireId,
        star_id: StarId,
    },
    FleetArrived {
        fleet_id: FleetId,
        star_id: StarId,
    },
    ColonyFounded {
        colony_id: ColonyId,
        planet_id: PlanetId,
        star_id: StarId,
    },
    BuildingCompleted {
        #[serde(default)]
        turn: u32,
        colony_id: ColonyId,
        star_id: StarId,
        building_id: String,
    },
    ShipBuilt {
        #[serde(default)]
        colony_id: Option<ColonyId>,
        #[serde(default)]
        turn: u32,
        ship_id: ShipId,
        fleet_id: FleetId,
        star_id: StarId,
        hull_id: String,
    },
    HyperAdvanced {
        empire: EmpireId,
        tech_id: String,
        level: u32,
    },
    ArtifactDiscovery {
        empire: EmpireId,
        star_id: StarId,
        grants: Vec<String>,
    },
    TechResearched {
        empire: EmpireId,
        tech_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OccupationAlert {
    Rebellion(EmpireId),
    ColonyLost(EmpireId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColonyReport {
    Shortage {
        food: i32,
        industry: i32,
    },
    Loss(ResidentId),
    Birth(ResidentId),
    Arrival(ResidentId),
    TransitLoss(ResidentId),
    Freight(u32),
    HousingEnded,
    Construction(String),
    Disposal {
        asset: String,
        refund: i32,
        #[serde(default)]
        ship: Option<ShipId>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CommandError {
    #[error("unknown or retired design {0:?}")]
    UnknownDesign(DesignId),
    #[error("the design or its quote changed")]
    StaleDesign,
    #[error("equipment exceeds hull space by {0}")]
    InsufficientSpace(i32),
    #[error("this hull needs a Star Base or better")]
    UnavailableYard,
    #[error("invalid or duplicate ship reservation")]
    InvalidReservation,
    #[error("{0}")]
    Order(&'static str),
    #[error("unknown empire {0:?}")]
    UnknownEmpire(EmpireId),
    #[error("unknown fleet {0:?}")]
    UnknownFleet(FleetId),
    #[error("unknown star {0:?}")]
    UnknownStar(StarId),
    #[error("unknown planet {0:?}")]
    UnknownPlanet(PlanetId),
    #[error("unknown colony {0:?}")]
    UnknownColony(ColonyId),
    #[error("the selected fleet or colony belongs to another empire")]
    NotOwner,
    #[error("the fleet is in transit")]
    InTransit,
    #[error("Outside communications range")]
    OutOfContact,
    #[error("the fleet is empty")]
    EmptyFleet,
    #[error("the fleet already orbits the destination")]
    AlreadyThere,
    #[error("destination is beyond fuel range from every owned colony")]
    OutOfRange,
    #[error("fleet must orbit the planet's star")]
    WrongSystem,
    #[error("planet already has a colony")]
    AlreadyColonized,
    #[error("fleet has no colony ship")]
    NoColonyShip,
    #[error("jobs must add up to the colony's population of {0}")]
    InvalidJobs(u32),
    #[error("this climate cannot support farmers")]
    NoFarmland,
    #[error("this orbit needs an artificial planet before settlement")]
    Uninhabitable,
    #[error("the selected resident is no longer at this colony")]
    UnknownResident,
    #[error("this resident has a fixed specialty")]
    FixedSpecialty,
    #[error("select another owned colony")]
    SameColony,
    #[error("a colony must retain at least one resident")]
    LastResident,
    #[error("this resident cannot be transported")]
    CannotTransport,
    #[error("the source is blockaded")]
    Blockaded,
    #[error("insufficient unreserved freight")]
    InsufficientFreight,
    #[error("the destination may lose this settler; explicit confirmation is required")]
    ArrivalRisk,
    #[error("Lithovores cannot farm")]
    LithovoreFarmer,
    #[error("unknown {kind} ID {id} in content pack")]
    UnknownContent { kind: &'static str, id: String },
    #[error("requires research into {0}")]
    MissingTech(String),
    #[error("tech {0} already researched")]
    AlreadyKnown(String),
    #[error("{0} already built or queued")]
    DuplicateBuilding(String),
    #[error("simulation value exceeds representable range")]
    LimitReached,
}

pub(crate) fn missing(kind: &'static str, id: &str) -> CommandError {
    CommandError::UnknownContent {
        kind,
        id: id.into(),
    }
}

impl BuildItem {
    pub fn definition<'a>(
        &self,
        content: &'a ContentRegistry,
    ) -> Result<(i32, Option<&'a str>), CommandError> {
        match self {
            BuildItem::Design(o) => Ok((o.price, None)),
            BuildItem::Reserved(r) => Ok((r.price, None)),
            BuildItem::Project(id) => content
                .projects
                .get(id)
                .map(|p| (p.cost, p.requires_tech.as_deref()))
                .ok_or_else(|| missing("project", id)),
            BuildItem::Building(id) | BuildItem::Site(id, _) => content
                .buildings
                .get(id)
                .map(|b| (b.cost, b.requires_tech.as_deref()))
                .ok_or_else(|| missing("building", id)),
            BuildItem::Ship(id) => content
                .hulls
                .get(id)
                .map(|h| (h.cost, h.requires_tech.as_deref()))
                .ok_or_else(|| missing("hull", id)),
        }
    }
}

impl GameState {
    pub fn apply_command(
        &mut self,
        content: &ContentRegistry,
        empire: EmpireId,
        cmd: PlayerCommand,
    ) -> Result<Vec<TurnEvent>, CommandError> {
        let actor = self
            .empires
            .get(&empire)
            .ok_or(CommandError::UnknownEmpire(empire))?;
        if matches!(
            cmd,
            PlayerCommand::AcknowledgeNews | PlayerCommand::AcknowledgeBroadcast
        ) {
            if empire != self.player_empire || self.galaxy_events.news.is_empty() {
                return Err(CommandError::Order("No pending broadcast"));
            }
            let queue = &mut self.galaxy_events.news;
            let raid = queue.iter().position(|r| r.incursion);
            if matches!(cmd, PlayerCommand::AcknowledgeBroadcast) {
                if raid.is_some() {
                    return Err(CommandError::Order("Acknowledge the Antaran warning first"));
                }
                queue.clear();
            } else {
                queue.remove(raid.unwrap_or(0));
            }
            return Ok(vec![]);
        }
        if matches!(
            cmd,
            PlayerCommand::CastBallot(_) | PlayerCommand::CouncilRuling(_)
        ) {
            if empire != self.player_empire || self.encounter().is_some() {
                return Err(CommandError::Order("The Council is unavailable"));
            }
            let mut next = self.clone();
            let events = next.council_command(content, cmd)?;
            *self = next;
            return Ok(events);
        }
        if self.council.meeting.is_some() {
            return Err(CommandError::Order("Finish the Galactic Council first"));
        }
        if self.encounter().is_none()
            && (self.conventional_winner().is_some()
                || self.council.accepted.is_some()
                || self.antarans.victor.is_some()
                || actor.eliminated)
        {
            return Err(CommandError::Order(
                "The campaign has ended for this empire",
            ));
        }
        if matches!(
            cmd,
            PlayerCommand::Tactical(_)
                | PlayerCommand::ShipInitiative(_)
                | PlayerCommand::LaunchPortal { .. }
                | PlayerCommand::BribeDragon { .. }
                | PlayerCommand::DecideBattle { .. }
                | PlayerCommand::Orbit(_)
                | PlayerCommand::AcknowledgeBattle
                | PlayerCommand::InspectTargets { .. }
        ) {
            let mut next = self.clone();
            let events = next.encounter_command(content, empire, cmd)?;
            if next.turn == self.turn && !events.is_empty() {
                next.archive_reports(content, &events);
            }
            next.reconcile_officers();
            *self = next;
            return Ok(events);
        }
        if self.encounter().is_some() {
            return Err(CommandError::Order(
                "Finish the encounter before issuing other orders",
            ));
        }
        if self.flux_blocks(content, empire)
            && matches!(
                cmd,
                PlayerCommand::LaunchInvasion { .. } | PlayerCommand::Intercept { .. }
            )
        {
            return Err(CommandError::Order(
                "Hyperspace flux prevents departure until the disturbance clears",
            ));
        }
        let mut events = vec![];
        match cmd {
            PlayerCommand::AcknowledgeNews | PlayerCommand::AcknowledgeBroadcast => unreachable!(),
            PlayerCommand::Tactical(_)
            | PlayerCommand::ShipInitiative(_)
            | PlayerCommand::BribeDragon { .. }
            | PlayerCommand::CastBallot(_)
            | PlayerCommand::CouncilRuling(_)
            | PlayerCommand::DecideBattle { .. }
            | PlayerCommand::Orbit(_)
            | PlayerCommand::AcknowledgeBattle
            | PlayerCommand::LaunchPortal { .. }
            | PlayerCommand::InspectTargets { .. } => unreachable!(),
            PlayerCommand::Officer { id, order } => {
                let mut next = self.clone();
                next.officer_command(content, empire, id, order)?;
                *self = next;
            }
            PlayerCommand::DeploySpies(networks) => self.deploy_spies(empire, &networks)?,
            PlayerCommand::AssignSpies {
                target,
                count,
                mission,
            } => self.assign_spies(empire, target, count, mission)?,
            PlayerCommand::ResolveFrame { incident, frame } => {
                self.resolve_frame(empire, incident, frame, &mut events)?
            }
            PlayerCommand::OfferDeal { other, deal } => {
                let mut next = self.clone();
                next.offer_deal(content, empire, other, deal, &mut events)?;
                *self = next;
            }
            PlayerCommand::IgnoreMessages { other, ignored } => {
                if self.relationship(empire, other).is_none() || self.empires[&other].eliminated {
                    return Err(CommandError::Order("Select a living contact"));
                }
                self.foreign_office(empire, other).ignored = ignored;
            }
            PlayerCommand::Negotiate { other, terms } => {
                let mut next = self.clone();
                next.negotiate(content, empire, other, terms, &mut events)?;
                *self = next;
            }
            PlayerCommand::Answer { offer, accept } => {
                let mut next = self.clone();
                next.answer(content, empire, offer, accept, &mut events)?;
                *self = next;
            }
            PlayerCommand::StageInvasion { planet, rally } => {
                self.stage_invasion(content, empire, planet, rally)?
            }
            PlayerCommand::CancelInvasion => {
                self.cancel_invasion(empire);
            }
            PlayerCommand::LaunchInvasion { ships } => {
                self.launch_invasion(content, empire, &ships)?
            }
            PlayerCommand::Intercept { ship, star } => {
                self.send_interceptor(content, empire, ship, star)?
            }
            PlayerCommand::Eradication { colony, enabled } => {
                self.set_eradication(content, empire, colony, enabled)?
            }
            PlayerCommand::BeginCustomRefit { quote } => {
                self.begin_custom_refit(content, empire, *quote)?
            }
            PlayerCommand::BeginRefit { quote } => self.begin_refit(content, empire, *quote)?,
            PlayerCommand::RemoveRefit { colony, ship } => {
                self.remove_refit(empire, colony, ship)?
            }
            PlayerCommand::Relocate { colony, target } => {
                self.set_relocation(empire, colony, target)?
            }
            PlayerCommand::ScrapShips { quote } => self.scrap_selected(content, empire, quote)?,
            PlayerCommand::SplitFleet { fleet, ships } => {
                let fleet = self.detach(empire, fleet, &ships)?;
                events.push(TurnEvent::FleetDetached { fleet });
            }
            PlayerCommand::UnloadTransports {
                fleet,
                ships,
                target,
            } => {
                let group = self.selected_group(empire, fleet, &ships)?;
                let planet = self
                    .planets
                    .get(&target)
                    .ok_or(CommandError::UnknownPlanet(target))?;
                if group.location != FleetLocation::Orbiting(planet.star_id) {
                    return Err(CommandError::WrongSystem);
                }
                let col = planet
                    .colony_id
                    .and_then(|id| self.colonies.get(&id))
                    .filter(|col| col.owner == empire && !col.outpost)
                    .ok_or(CommandError::Order(
                        "Choose an inhabited colony of your empire",
                    ))?;
                if group
                    .ships
                    .iter()
                    .any(|id| self.troops_aboard(content, *id) == 0)
                {
                    return Err(CommandError::Order("Choose troop transports"));
                }
                let id = col.id;
                let cap = self.garrison_cap(content, id);
                if col.occupation.marines >= cap {
                    return Err(CommandError::Order("The garrison is full"));
                }
                for ship in group.ships {
                    if self.colonies[&id].occupation.marines >= cap {
                        break;
                    }
                    let troops = self.troops_aboard(content, ship);
                    self.colonies.get_mut(&id).unwrap().occupation.marines += troops;
                    self.release_ship_post(empire, ship);
                    self.take_ship(ship);
                }
            }
            PlayerCommand::RenameShip { ship, name } => {
                let vessel = self
                    .ships
                    .get_mut(&ship)
                    .ok_or(CommandError::Order("Ship is unavailable"))?;
                if vessel.owner != empire {
                    return Err(CommandError::NotOwner);
                }
                let name = name.trim();
                if name.is_empty() || name.chars().any(char::is_control) {
                    return Err(CommandError::Order("Enter a ship name"));
                }
                vessel.name = name.into();
            }
            PlayerCommand::CancelSettlementOrder { ship, target } => {
                let (fleet, course) = self.settlement_recall(content, empire, ship, target)?;
                self.fleets.get_mut(&fleet).unwrap().set_course(course);
                self.missions.remove(&ship);
            }
            PlayerCommand::DispatchGuardedSettler { ship, target }
            | PlayerCommand::DispatchSettler { ship, target } => {
                let (fleet, destination) = self.expedition_course(
                    content,
                    empire,
                    ship,
                    target,
                    matches!(cmd, PlayerCommand::DispatchGuardedSettler { .. }),
                )?;
                let fleet =
                    if let FleetLocation::InTransit { origin, .. } = self.fleets[&fleet].location {
                        if self.fleets[&fleet].ships.len() == 1 {
                            self.fleets.get_mut(&fleet).unwrap().location =
                                FleetLocation::Orbiting(origin);
                            fleet
                        } else {
                            let moving = self.orbiting_fleet(empire, origin)?;
                            self.fleets
                                .get_mut(&fleet)
                                .unwrap()
                                .ships
                                .retain(|id| *id != ship);
                            self.fleets.get_mut(&moving).unwrap().ships.push(ship);
                            moving
                        }
                    } else {
                        self.detach(empire, fleet, &BTreeSet::from([ship]))?
                    };
                let f = self.fleets.get_mut(&fleet).unwrap();
                if let FleetLocation::Orbiting(origin) = f.location
                    && origin != destination
                {
                    f.location = FleetLocation::InTransit {
                        origin,
                        destination,
                    };
                }
                self.missions.insert(ship, target);
            }
            PlayerCommand::LandSettler { ship, target } => {
                if let Some(reserved) = self.missions.get(&ship) {
                    if *reserved != target {
                        return Err(CommandError::Order("Ship is assigned to another world"));
                    }
                } else {
                    self.settlement_order(content, empire, ship, target)?;
                }
                self.land_civilian_ship(content, empire, ship, target, &mut events)?;
                if let Some(TurnEvent::ColonyFounded { colony_id, .. }) = events.last() {
                    self.colonies
                        .get_mut(colony_id)
                        .unwrap()
                        .establishment_notice = true;
                }
            }
            PlayerCommand::NameSettledSystem { colony, name } => {
                let col = self.owned_colony(empire, colony)?;
                let star = col.star_id;
                let planet = col.planet_id;
                if !col.establishment_notice
                    || self.stars[&star].planets.iter().any(|id| {
                        *id != planet
                            && (self.planets[id].colony_id.is_some()
                                || self.outposts.contains_key(id))
                    })
                {
                    return Err(CommandError::Order(
                        "Only a newly settled system can be named",
                    ));
                }
                let name = name.trim();
                if name.chars().any(char::is_control) {
                    return Err(CommandError::Order("Enter a single-line system name"));
                }
                if !name.is_empty() {
                    self.stars.get_mut(&star).unwrap().name = name.into();
                    self.colonies.get_mut(&colony).unwrap().name = self.planet_name(planet, true);
                }
            }
            PlayerCommand::DeployColonyBase { colony, planet } => {
                let col = self.owned_colony(empire, colony)?;
                if col.completed_bases == 0 || !self.colony_base_sites(col).any(|p| p == planet) {
                    return Err(CommandError::Order(
                        "Choose an available planet for a completed colony base",
                    ));
                }
                let star_id = col.star_id;
                let colony_id = self.found_colony(content, empire, planet)?;
                self.colonies.get_mut(&colony).unwrap().completed_bases -= 1;
                self.colonies
                    .get_mut(&colony_id)
                    .unwrap()
                    .establishment_notice = true;
                events.push(TurnEvent::ColonyFounded {
                    colony_id,
                    planet_id: planet,
                    star_id,
                });
            }
            PlayerCommand::AcknowledgeSettlement { colony } => {
                self.owned_colony(empire, colony)?;
                self.colonies.get_mut(&colony).unwrap().establishment_notice = false;
            }
            PlayerCommand::DecideSettlement { ship, accept } => {
                self.deploy(content, empire, ship, accept, &mut events)?
            }
            PlayerCommand::PublishDesign {
                colony,
                previous,
                fit,
                quoted,
            } => {
                self.owned_colony(empire, colony)?;
                if actor.ship_rules != ShipRules::Tactical {
                    return Err(CommandError::Order(
                        "Strategic designs are generated automatically",
                    ));
                }
                if fit.name.trim().is_empty() {
                    return Err(CommandError::Order("Name the blueprint"));
                }
                let quote = actor.fit_quote(content, &fit)?;
                if quote != *quoted {
                    return Err(CommandError::StaleDesign);
                }
                if quote.free_space() < 0 {
                    return Err(CommandError::InsufficientSpace(-quote.free_space()));
                }
                let (id, revision, original) = if let Some((id, rev)) = previous {
                    let e = actor
                        .library
                        .get(&id)
                        .filter(|e| !e.retired)
                        .ok_or(CommandError::UnknownDesign(id))?;
                    if e.current.revision != rev {
                        return Err(CommandError::StaleDesign);
                    }
                    (
                        id,
                        rev.checked_add(1).ok_or(CommandError::LimitReached)?,
                        e.original.clone(),
                    )
                } else {
                    (
                        DesignId(
                            actor
                                .library
                                .keys()
                                .next_back()
                                .map_or(Some(0), |id| id.0.checked_add(1))
                                .ok_or(CommandError::LimitReached)?,
                        ),
                        1,
                        String::new(),
                    )
                };
                self.empires.get_mut(&empire).unwrap().library.insert(
                    id,
                    LibraryEntry {
                        original,
                        retired: false,
                        current: DesignRevision {
                            owner: empire,
                            id,
                            revision,
                            fit,
                        },
                    },
                );
            }
            PlayerCommand::RetireDesign {
                colony,
                id,
                revision,
            } => {
                self.owned_colony(empire, colony)?;
                if actor.ship_rules != ShipRules::Tactical {
                    return Err(CommandError::Order(
                        "Strategic designs are generated automatically",
                    ));
                }
                let e = self
                    .empires
                    .get_mut(&empire)
                    .unwrap()
                    .library
                    .get_mut(&id)
                    .filter(|e| !e.retired)
                    .ok_or(CommandError::UnknownDesign(id))?;
                if e.current.revision != revision {
                    return Err(CommandError::StaleDesign);
                }
                e.retired = true;
            }
            PlayerCommand::Evolve { choices } => {
                let mut draft = EvolutionDraft::begin(actor, content)?;
                for choice in choices {
                    draft.edit(content, choice)?;
                }
                self.empires.get_mut(&empire).unwrap().evolved_traits = Some(draft.finish()?);
            }
            PlayerCommand::SetTax { percent } => {
                if percent > 50 || !percent.is_multiple_of(10) {
                    return Err(CommandError::Order(
                        "Choose a tax from 0 to 50% in 10% steps",
                    ));
                }
                self.empires.get_mut(&empire).unwrap().tax_percent = percent;
            }
            PlayerCommand::Policy {
                colony_id,
                auto_build,
                repeat,
            } => {
                self.owned_colony(empire, colony_id)?;
                let c = self.colonies.get_mut(&colony_id).unwrap();
                c.auto_build = auto_build;
                c.repeat = repeat;
            }
            PlayerCommand::Buy {
                colony_id,
                head,
                price,
            } => {
                let colony = self.owned_colony(empire, colony_id)?;
                let quote = self.buy_quote(content, colony_id)?;
                if quote.0 != head || quote.1 != price {
                    return Err(CommandError::Order("The quote changed"));
                }
                if actor.treasury < price {
                    return Err(CommandError::Order("Insufficient treasury"));
                }
                let work = self.project_cost(content, colony, &head)? - colony.production_stored;
                self.empires.get_mut(&empire).unwrap().treasury -= price;
                self.colonies.get_mut(&colony_id).unwrap().paid_work = work;
            }
            PlayerCommand::Sell {
                colony_id,
                building,
            } => {
                let colony = self.owned_colony(empire, colony_id)?;
                let refund = self.sale_quote(content, colony, &building)?;
                let cash = actor
                    .treasury
                    .checked_add(refund)
                    .ok_or(CommandError::LimitReached)?;
                self.empires.get_mut(&empire).unwrap().treasury = cash;
                let col = self.colonies.get_mut(&colony_id).unwrap();
                col.buildings.remove(&building);
                col.last_sale = Some(self.turn);
            }
            PlayerCommand::TransferToJob {
                source,
                resident,
                destination,
                accept_loss,
                ..
            }
            | PlayerCommand::Transfer {
                source,
                resident,
                destination,
                accept_loss,
            } => {
                let terms = self.transfer_terms(content, empire, source, resident, destination)?;
                if terms.at_risk && !accept_loss {
                    return Err(CommandError::ArrivalRisk);
                }
                let requested_job = if let PlayerCommand::TransferToJob { job, .. } = cmd {
                    let r = self.colonies[&source]
                        .residents
                        .iter()
                        .find(|r| r.id == resident)
                        .ok_or(CommandError::UnknownResident)?;
                    self.check_assignment(content, &self.colonies[&destination], r, job)?;
                    Some(job)
                } else {
                    None
                };
                let c = self.colonies.get_mut(&source).unwrap();
                let mut person = c
                    .residents
                    .remove(c.residents.iter().position(|r| r.id == resident).unwrap());
                if let Some(job) = requested_job {
                    person.job = job;
                }
                let trip = Settler {
                    source,
                    destination,
                    owner: empire,
                    resident: person,
                    eta: terms.eta,
                };
                if trip.eta == 0 {
                    self.land_settler(content, trip, &mut events)?;
                } else {
                    self.settlers.push(trip);
                }
            }
            PlayerCommand::ScrapFreight { units } => {
                if units == 0 || units > actor.freight.saturating_sub(self.reserved_freight(empire))
                {
                    return Err(CommandError::InsufficientFreight);
                }
                self.empires.get_mut(&empire).unwrap().freight -= units;
            }
            PlayerCommand::MoveFleet {
                fleet_id,
                destination,
            } => {
                let fleet = self.owned_fleet(empire, fleet_id)?;
                let (course, _) = self.course(content, fleet, destination)?;
                self.fleets.get_mut(&fleet_id).unwrap().set_course(course);
            }
            PlayerCommand::MoveShips {
                fleet,
                ships,
                destination,
            } => {
                let group = self.selected_group(empire, fleet, &ships)?;
                let (course, _) = self.course(content, &group, destination)?;
                if matches!(course, FleetLocation::Orbiting(_)) && course == group.location {
                    return Ok(events);
                }
                let moving = self.detach_group(group)?;
                self.fleets.get_mut(&moving).unwrap().set_course(course);
                if moving != fleet {
                    events.push(TurnEvent::FleetDetached { fleet: moving });
                }
            }
            PlayerCommand::ColonizePlanet {
                fleet_id,
                planet_id,
            } => {
                let fleet = self.owned_fleet(empire, fleet_id)?;
                let planet = self
                    .planets
                    .get(&planet_id)
                    .ok_or(CommandError::UnknownPlanet(planet_id))?;
                let star_id = planet.star_id;
                if fleet.location != FleetLocation::Orbiting(star_id) {
                    return Err(CommandError::WrongSystem);
                }
                if planet.colony_id.is_some()
                    || self.outposts.get(&planet_id).is_some_and(|e| *e != empire)
                {
                    return Err(CommandError::AlreadyColonized);
                }
                if self.guarded_by(star_id).is_some() {
                    return Err(CommandError::Order(
                        "Defeat the guardian before settling here",
                    ));
                }
                let mut colony_ship = None;
                for id in &fleet.ships {
                    let hull_id = &self.ships[id].hull_id;
                    if content
                        .hulls
                        .get(hull_id)
                        .ok_or_else(|| missing("hull", hull_id))?
                        .can_colonize
                    {
                        colony_ship = Some(*id);
                        break;
                    }
                }
                let ship = colony_ship.ok_or(CommandError::NoColonyShip)?;
                if self.missions.contains_key(&ship) {
                    return Err(CommandError::Order(
                        "Respond to this ship’s pending settlement order",
                    ));
                }
                let colony_id = self.found_colony(content, empire, planet_id)?;
                self.ships.remove(&ship);
                let fleet = self.fleets.get_mut(&fleet_id).unwrap();
                fleet.ships.retain(|id| *id != ship);
                if fleet.ships.is_empty() {
                    self.fleets.remove(&fleet_id);
                }
                self.empires
                    .get_mut(&empire)
                    .unwrap()
                    .explored_stars
                    .insert(star_id);
                events.push(TurnEvent::ColonyFounded {
                    colony_id,
                    planet_id,
                    star_id,
                });
            }
            PlayerCommand::AssignResidents {
                colony_id,
                residents,
                job,
            } => {
                let c = self.owned_colony(empire, colony_id)?;
                let ids: std::collections::BTreeSet<_> = residents.iter().copied().collect();
                if ids.is_empty() || ids.len() != residents.len() {
                    return Err(CommandError::Order("Choose distinct residents"));
                }
                let matching = c.residents.iter().filter(|r| ids.contains(&r.id));
                if matching.clone().count() != ids.len() {
                    return Err(CommandError::UnknownResident);
                }
                for r in matching {
                    self.check_assignment(content, c, r, job)?;
                }
                for r in &mut self.colonies.get_mut(&colony_id).unwrap().residents {
                    if ids.contains(&r.id) {
                        r.job = job;
                    }
                }
            }
            PlayerCommand::AssignResident {
                colony_id,
                resident_id,
                job,
            } => {
                let c = self.owned_colony(empire, colony_id)?;
                let index = c
                    .residents
                    .iter()
                    .position(|r| r.id == resident_id)
                    .ok_or(CommandError::UnknownResident)?;
                self.check_assignment(content, c, &c.residents[index], job)?;
                self.colonies.get_mut(&colony_id).unwrap().residents[index].job = job;
            }
            PlayerCommand::SetPopulationJobs {
                colony_id,
                farmers,
                workers,
                scientists,
            } => {
                let colony = self.owned_colony(empire, colony_id)?;
                let desired = [farmers, workers, scientists];
                if desired.into_iter().map(u64::from).sum::<u64>() != u64::from(colony.population())
                {
                    return Err(CommandError::InvalidJobs(colony.population()));
                }
                let mut residents = colony.residents.clone();
                let mut counts = Job::ALL.map(|j| colony.jobs(j));
                for job in Job::ALL {
                    let mut surplus = colony.jobs(job).saturating_sub(desired[job as usize]);
                    for r in residents
                        .iter_mut()
                        .filter(|r| r.job == job && r.specialty.is_none())
                    {
                        if surplus == 0 {
                            break;
                        }
                        let target = Job::ALL.into_iter().find(|j| {
                            colony.jobs(*j) < desired[*j as usize]
                                && self.check_assignment(content, colony, r, *j).is_ok()
                                && counts[*j as usize] < desired[*j as usize]
                        });
                        if let Some(to) = target {
                            counts[job as usize] -= 1;
                            counts[to as usize] += 1;
                            r.job = to;
                            surplus -= 1;
                        }
                    }
                }
                if counts != desired {
                    if counts[0] < farmers && !self.farmland(content, colony)? {
                        return Err(CommandError::NoFarmland);
                    }
                    return Err(CommandError::FixedSpecialty);
                }
                self.colonies.get_mut(&colony_id).unwrap().residents = residents;
            }
            PlayerCommand::ConfigureQueue {
                colony_id,
                queue,
                auto_build,
                repeat,
            } => {
                self.apply_command(
                    content,
                    empire,
                    PlayerCommand::SetBuildQueue { colony_id, queue },
                )?;
                let col = self.colonies.get_mut(&colony_id).unwrap();
                col.auto_build = auto_build;
                col.repeat = repeat;
            }
            PlayerCommand::SetBuildQueue { colony_id, queue } => {
                let colony = self.owned_colony(empire, colony_id)?;
                if colony.build_queue.iter().any(|i| {
                    matches!(i,BuildItem::Reserved(r) if r.veteran.is_some()) && !queue.contains(i)
                }) {
                    return Err(CommandError::Order(
                        "Confirm destruction of the ship in refit",
                    ));
                }
                if colony.paid_work > 0 && queue.first() != colony.build_queue.first() {
                    return Err(CommandError::Order(
                        "The paid project must stay at the head",
                    ));
                }
                let mut sites = BTreeSet::new();
                let mut buildings: BTreeSet<_> = colony.buildings.iter().collect();
                for item in &queue {
                    self.check_product(content, colony, item)?;
                    if let BuildItem::Site(_,site)=item && (!sites.insert(site) || self.colonies.values().any(|other|other.owner==empire && other.id!=colony_id && other.build_queue.iter().any(|order|matches!(order,BuildItem::Site(_,target) if target==site)))){return Err(CommandError::Order("A project already reserves this orbit"));}
                    if let BuildItem::Building(id) = item
                        && !buildings.insert(id)
                    {
                        return Err(CommandError::DuplicateBuilding(id.clone()));
                    }
                }
                let queue = self.reserve_queue(content, colony_id, queue)?;
                self.colonies.get_mut(&colony_id).unwrap().build_queue = queue;
            }
            PlayerCommand::SelectResearch { tech_id } => {
                let tech = content
                    .techs
                    .get(&tech_id)
                    .ok_or_else(|| missing("tech", &tech_id))?;
                if actor.known_techs.contains(&tech_id) {
                    return Err(CommandError::AlreadyKnown(tech_id));
                }
                if let Some(id) = tech
                    .requires
                    .iter()
                    .find(|id| !actor.known_techs.contains(*id))
                {
                    return Err(CommandError::MissingTech(id.clone()));
                }
                if !actor.can_research(content, tech) {
                    return Err(CommandError::Order(
                        "This research field or application is unavailable",
                    ));
                }
                self.empires.get_mut(&empire).unwrap().active_research = Some(tech_id);
            }
            PlayerCommand::EndTurn => {
                if self.pending_frames(empire).next().is_some() {
                    return Err(CommandError::Order(
                        "Resolve the intelligence report in Races before advancing",
                    ));
                }
                // A missing pack definition or exhausted ID late in resolution must roll back
                // fleet arrivals and production completed earlier in this same turn.
                let mut next = self.clone();
                next.galaxy_events.news.clear();
                next.antaran_turn(content, &mut events)?;
                next.refresh_contacts(content);
                next.register_contacts(false, &mut events);
                next.advance_relations(content, &mut events)?;
                next.plan_governments(content)?;
                next.advance_fleets(content, &mut events)?;
                next.start_encounter_phase(content, &mut events)?;
                *self = next;
                return Ok(events);
            }
        }
        self.reconcile_officers();
        if self.war_contacts().next().is_some() {
            self.refresh_blockades();
        }
        if self.empires[&empire].is_human && !events.is_empty() {
            self.archive_reports(content, &events);
        }
        self.event_log.extend_from_slice(&events);
        Ok(events)
    }

    pub(crate) fn finish_turn(
        &mut self,
        content: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        self.settle_arrivals(content, events)?;
        self.advance_occupation(content, events)?;
        self.train_crews(content);
        self.resolve_economy(content, events)?;
        self.advance_accounts(content);
        let changed: BTreeSet<_> = events
            .iter()
            .filter_map(|e| match e {
                TurnEvent::TechResearched { empire, .. }
                | TurnEvent::HyperAdvanced { empire, .. }
                | TurnEvent::ArtifactDiscovery { empire, .. } => Some(*empire),
                _ => None,
            })
            .collect();
        for owner in changed {
            self.refresh_equipment(content, owner)?;
        }
        self.advance_settlers(content, events)?;
        self.record_history(content);
        self.turn = self.turn.checked_add(1).ok_or(CommandError::LimitReached)?;
        self.advance_galactic_events(content, events)?;
        self.reconcile_officers();
        self.retire_invasions();
        self.record_surveys(content);
        self.refresh_contacts(content);
        self.register_contacts(false, events);
        self.emissaries(content, events)?;
        self.resolve_agents(content, events)?;
        events.append(&mut self.encounters.officer_reports);
        self.advance_officers(content, events)?;
        self.publish_relations(events);
        self.approach_warnings(content, events);
        self.archive_reports(content, events);
        self.event_log.clone_from(events);
        self.convene_council(content);
        Ok(())
    }

    fn owned_fleet(&self, empire: EmpireId, id: FleetId) -> Result<&Fleet, CommandError> {
        let fleet = self.fleets.get(&id).ok_or(CommandError::UnknownFleet(id))?;
        if fleet.owner != empire {
            return Err(CommandError::NotOwner);
        }
        if fleet.ships.is_empty() {
            return Err(CommandError::EmptyFleet);
        }
        Ok(fleet)
    }
    pub(crate) fn owned_colony(
        &self,
        empire: EmpireId,
        id: ColonyId,
    ) -> Result<&Colony, CommandError> {
        let colony = self
            .colonies
            .get(&id)
            .ok_or(CommandError::UnknownColony(id))?;
        if colony.owner != empire {
            return Err(CommandError::NotOwner);
        }
        Ok(colony)
    }

    pub(crate) fn movement_bonuses(
        &self,
        content: &ContentRegistry,
        empire: EmpireId,
    ) -> Result<(f32, f32), CommandError> {
        let mut speed = 0.0_f32;
        let mut range = 0.0_f32;
        for id in &self.empires[&empire].known_techs {
            let effects = &content
                .techs
                .get(id)
                .ok_or_else(|| missing("tech", id))?
                .effects;
            speed = speed.max(effects.fleet_speed_bonus);
            range = if effects.unlimited_fuel {
                f32::INFINITY
            } else {
                range.max(effects.fuel_range_bonus)
            };
        }
        Ok((speed, range))
    }

    pub fn hull_movement(
        &self,
        content: &ContentRegistry,
        empire: EmpireId,
        hull: &Hull,
    ) -> Result<(f32, f32), CommandError> {
        if !self.empires.contains_key(&empire) {
            return Err(CommandError::UnknownEmpire(empire));
        }
        Ok(hull.movement(self.movement_bonuses(content, empire)?))
    }

    pub(crate) fn fleet_stats(
        &self,
        content: &ContentRegistry,
        fleet: &Fleet,
    ) -> Result<(f32, f32), CommandError> {
        if fleet.ships.is_empty() {
            return Err(CommandError::EmptyFleet);
        }
        let (mut speed, mut range) = (f32::INFINITY, f32::INFINITY);
        for ship in &fleet.ships {
            let (ship_speed, ship_range) = self.ship_movement(content, *ship)?;
            speed = speed.min(ship_speed);
            range = range.min(ship_range);
        }
        Ok((speed + self.navigator(content, fleet) as f32, range))
    }

    pub(crate) fn selected_group(
        &self,
        owner: EmpireId,
        fleet: FleetId,
        ships: &BTreeSet<ShipId>,
    ) -> Result<Fleet, CommandError> {
        let original = self.owned_fleet(owner, fleet)?;
        if ships.is_empty() || !ships.iter().all(|id| original.ships.contains(id)) {
            return Err(CommandError::Order(
                "Select available ships from this fleet",
            ));
        }
        let mut group = original.clone();
        group.ships.retain(|ship| ships.contains(ship));
        Ok(group)
    }

    pub(crate) fn course(
        &self,
        c: &ContentRegistry,
        group: &Fleet,
        destination: StarId,
    ) -> Result<(FleetLocation, u32), CommandError> {
        if group.ships.iter().any(|s| self.missions.contains_key(s)) {
            return Err(CommandError::Order("This fleet has a settlement order"));
        }
        let star = self
            .stars
            .get(&destination)
            .ok_or(CommandError::UnknownStar(destination))?;
        if star.class == StarClass::BlackHole {
            return Err(CommandError::Order(
                "A black hole is not a fleet destination",
            ));
        }
        self.fleet_order_permission(group)?;
        let origin = match group.location {
            FleetLocation::Orbiting(at) if at == destination => {
                return Ok((group.location, 0));
            }
            FleetLocation::Orbiting(at) => at,
            FleetLocation::InTransit { origin, .. } => {
                if origin == destination && group.position == star.position {
                    return Ok((FleetLocation::Orbiting(origin), 0));
                }
                origin
            }
        };
        if self.flux_blocks(c, group.owner) {
            return Err(CommandError::Order(
                "Hyperspace flux prevents departure until the disturbance clears",
            ));
        }
        if self.route_drive(group, destination) == crate::travel::RouteDrive::Ordinary
            && self.navigator(c, group) == 0
            && self.black_hole_blocks(group.position, star.position)
        {
            return Err(CommandError::Order("A black hole blocks this course"));
        }
        let (speed, range) = self.fleet_stats(c, group)?;
        if !self.in_range(group.owner, destination, range) {
            return Err(CommandError::OutOfRange);
        }
        if speed <= 0. {
            return Err(CommandError::Order("Fleet needs a working drive"));
        }
        Ok((
            FleetLocation::InTransit {
                origin,
                destination,
            },
            self.travel_turns(group, star, speed),
        ))
    }

    pub(crate) fn black_hole_blocks(&self, from: [f32; 2], to: [f32; 2]) -> bool {
        self.stars.values().any(|s| {
            s.class == StarClass::BlackHole
                && crate::galaxy::placement::blocked(from, to, s.position, 1.5 * PARSECS_TO_WORLD)
        })
    }
    pub(crate) fn ship_course(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        to: StarId,
    ) -> Result<u32, CommandError> {
        let fleet = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("Ship has no fleet"))?;
        self.selected_course(c, owner, fleet.id, &BTreeSet::from([ship]), to)
    }
    pub fn selected_course(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        fleet: FleetId,
        ships: &BTreeSet<ShipId>,
        destination: StarId,
    ) -> Result<u32, CommandError> {
        self.course(c, &self.selected_group(owner, fleet, ships)?, destination)
            .map(|(_, eta)| eta)
    }

    pub fn selected_fuel_range(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        fleet: FleetId,
        ships: &BTreeSet<ShipId>,
    ) -> Result<f32, CommandError> {
        self.fleet_stats(c, &self.selected_group(owner, fleet, ships)?)
            .map(|(_, range)| range)
    }

    /// Reach of the limiting ship, including its empire's researched range bonuses.
    pub fn fleet_fuel_range_pc(
        &self,
        content: &ContentRegistry,
        id: FleetId,
    ) -> Result<f32, CommandError> {
        let fleet = self.fleets.get(&id).ok_or(CommandError::UnknownFleet(id))?;
        self.fleet_stats(content, fleet).map(|(_, range)| range)
    }

    pub fn in_range(&self, empire: EmpireId, destination: StarId, range: f32) -> bool {
        let Some(star) = self.stars.get(&destination) else {
            return false;
        };
        if star.class == StarClass::BlackHole {
            return false;
        }
        // A mapped or remotely surveyed system is not an explored wormhole exit.
        // Each allied supplier uses its own exploration with the requesting ship's range.
        let direct = |port: StarId, target: StarId| {
            let source = self.stars[&port].position;
            let dest = self.stars[&target].position;
            distance(source, dest) <= range * PARSECS_TO_WORLD
                && !self.black_hole_blocks(source, dest)
        };
        let wormhole = self.galaxy_events.wormholes.get(&destination);
        let supplied = |supplier: EmpireId, port: StarId| {
            (supplier == empire || self.allied(empire, supplier))
                && (port == destination
                    || direct(port, destination)
                    || wormhole.is_some_and(|exit| {
                        self.empires[&supplier].explored_stars.contains(exit) && direct(port, *exit)
                    }))
        };
        self.colonies
            .values()
            .any(|col| supplied(col.owner, col.star_id))
            || self
                .outposts
                .iter()
                .any(|(p, owner)| supplied(*owner, self.planets[p].star_id))
    }
    pub fn is_star_in_fuel_range(
        &self,
        content: &ContentRegistry,
        empire: EmpireId,
        fleet_id: FleetId,
        destination: StarId,
    ) -> bool {
        self.stars.contains_key(&destination)
            && self
                .owned_fleet(empire, fleet_id)
                .and_then(|f| self.fleet_stats(content, f))
                .is_ok_and(|(_, range)| self.in_range(empire, destination, range))
    }

    /// Remaining travel time from the current position, irrespective of refuelling rights.
    pub fn fleet_eta_turns(
        &self,
        content: &ContentRegistry,
        fleet_id: FleetId,
        destination: StarId,
    ) -> Option<u32> {
        let fleet = self.fleets.get(&fleet_id)?;
        let (speed, _) = self.fleet_stats(content, fleet).ok()?;
        Some(self.travel_turns(fleet, self.stars.get(&destination)?, speed))
    }

    pub(crate) fn advance_fleets(
        &mut self,
        content: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let moving: Vec<_> = self
            .fleets
            .values()
            .filter_map(|fleet| match fleet.location {
                FleetLocation::InTransit { destination, .. } => Some((fleet.id, destination)),
                FleetLocation::Orbiting(_) => None,
            })
            .collect();
        for (id, destination) in moving {
            let (speed, _) = self.fleet_stats(content, &self.fleets[&id])?;
            let fleet = &self.fleets[&id];
            let travel = self.travel(fleet, &self.stars[&destination], speed);
            let next = travel.next(fleet.position);
            if next == self.stars[&destination].position {
                self.arrive(content, id, destination, events)?;
            } else {
                let fleet = self.fleets.get_mut(&id).unwrap();
                fleet.jump_lane = travel.drive == crate::travel::RouteDrive::JumpLane;
                fleet.position = next;
            }
        }
        Ok(())
    }
    pub(crate) fn arrive(
        &mut self,
        content: &ContentRegistry,
        id: FleetId,
        destination: StarId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let dest = self.stars[&destination].position;
        let fleet = self
            .fleets
            .get_mut(&id)
            .ok_or(CommandError::UnknownFleet(id))?;
        fleet.returning = false;
        fleet.jump_lane = false;
        fleet.position = dest;
        fleet.location = FleetLocation::Orbiting(destination);
        if self
            .empires
            .get_mut(&fleet.owner)
            .unwrap()
            .explored_stars
            .insert(destination)
        {
            events.push(TurnEvent::StarExplored {
                empire: fleet.owner,
                star_id: destination,
            });
        }
        let owner = fleet.owner;
        self.record_system_survey(owner, destination);
        if self.guarded_by(destination).is_none() {
            self.discover_site(content, owner, destination, events)?;
            self.search_artifacts(content, owner, destination, events);
        }
        events.push(TurnEvent::FleetArrived {
            fleet_id: id,
            star_id: destination,
        });
        Ok(())
    }
}
