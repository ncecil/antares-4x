//! Galactic event selection and ongoing effects. References: turn_event_gate.c,
//! turn_events.c and colgrowth.c in the local original-game reference.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignOptions {
    pub random_events: bool,
    pub antaran_attacks: bool,
}
impl Default for CampaignOptions {
    fn default() -> Self {
        Self {
            random_events: true,
            antaran_attacks: true,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct EventRule {
    pub slot: usize,
    pub id: String,
    pub name: String,
    pub good: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crisis {
    pub id: String,
    pub owner: Option<EmpireId>,
    pub star: Option<StarId>,
    pub colony: Option<ColonyId>,
    pub remaining: i32,
    pub initial: i32,
    pub turns: i32,
    pub age: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalacticEvents {
    pub options: CampaignOptions,
    rng: SimRng,
    last: u32,
    cooldown: u8,
    lucky: BTreeMap<EmpireId, u32>,
    completed: BTreeSet<String>,
    pub active: BTreeMap<String, Crisis>,
    pub(crate) news: VecDeque<Report>,
    expansion_stage: u8,
    pub(crate) wormholes: BTreeMap<StarId, StarId>,
    pub(crate) discoveries: BTreeMap<StarId, Discovery>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Discovery {
    Cache(i32),
    Splinter(PlanetId),
    Stranded(LeaderId),
}

impl Default for GalacticEvents {
    fn default() -> Self {
        Self::new(Default::default(), 0)
    }
}
impl GalacticEvents {
    pub(crate) fn new(options: CampaignOptions, seed: u64) -> Self {
        Self {
            options,
            rng: SimRng::new(seed ^ 0x656e746572707269),
            last: 0,
            cooldown: 0,
            lucky: BTreeMap::new(),
            completed: Default::default(),
            active: Default::default(),
            news: Default::default(),
            expansion_stage: 0,
            wormholes: Default::default(),
            discoveries: Default::default(),
        }
    }
    pub(crate) fn migrated(turn: u32, mut rng: SimRng) -> Self {
        Self {
            last: turn.saturating_sub(1),
            ..Self::new(Default::default(), rng.next_u64())
        }
    }
    pub(crate) fn retire_legacy_monster_warnings(&mut self) {
        // Version 12 recorded the broadcast but had no fleet to continue its flight.
        self.active.retain(|id, _| {
            !matches!(
                id.as_str(),
                "space_amoeba" | "space_crystal" | "space_dragon" | "space_eel" | "space_hydra"
            )
        });
    }
    pub(crate) fn draw(&mut self, n: usize) -> i32 {
        1 + self.rng.index(n) as i32
    }
    pub(crate) fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        if items.is_empty() {
            None
        } else {
            Some(items[self.rng.index(items.len())])
        }
    }
}

impl GameState {
    pub fn galactic_events(&self) -> &GalacticEvents {
        &self.galaxy_events
    }
    pub fn pending_news(&self) -> Option<&Report> {
        self.galaxy_events
            .news
            .iter()
            .find(|r| r.incursion)
            .or_else(|| self.galaxy_events.news.front())
    }
    pub fn queued_news(&self) -> &VecDeque<Report> {
        &self.galaxy_events.news
    }
    pub fn flux(&self) -> bool {
        self.galaxy_events.active.contains_key("hyperspace_flux")
    }
    pub fn known_wormhole(&self, owner: EmpireId, star: StarId) -> Option<StarId> {
        self.empires
            .get(&owner)?
            .explored_stars
            .contains(&star)
            .then(|| self.galaxy_events.wormholes.get(&star).copied())
            .flatten()
    }
    pub fn visible_wormholes(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> impl Iterator<Item = (StarId, StarId)> + '_ {
        let empire = self.empires.get(&owner);
        let lore = empire.is_some() && self.lore(c, owner);
        self.galaxy_events
            .wormholes
            .iter()
            .filter_map(move |(&a, &b)| {
                (a < b
                    && empire.is_some_and(|e| {
                        lore || e.explored_stars.contains(&a) || e.explored_stars.contains(&b)
                    }))
                .then_some((a, b))
            })
    }
    pub(crate) fn colony_crisis(&self, tag: &str, col: &Colony) -> bool {
        self.galaxy_events.active.get(tag).is_some_and(|e| {
            e.colony
                .map_or(e.star == Some(col.star_id), |id| id == col.id)
        })
    }
    pub(crate) fn validate_galactic_events(&self) -> Result<(), SaveError> {
        let e = &self.galaxy_events;
        if e.last > self.turn
            || e.wormholes.iter().any(|(a, b)| {
                a == b || !self.stars.contains_key(a) || e.wormholes.get(b) != Some(a)
            })
            || e.discoveries.iter().any(|(star, site)| {
                !self.stars.contains_key(star)
                    || match site {
                        Discovery::Cache(bc) => *bc < 0,
                        Discovery::Splinter(p) => {
                            self.planets.get(p).is_none_or(|p| p.star_id != *star)
                        }
                        Discovery::Stranded(id) => self
                            .officers
                            .people
                            .get(id)
                            .is_none_or(|o| o.service != Service::Stranded(*star)),
                    }
            })
            || e.active.iter().any(|(k, v)| {
                *k != v.id
                    || (matches!(
                        k.as_str(),
                        "comet"
                            | "pirate_activity"
                            | "plague"
                            | "supernova"
                            | "time_anomaly"
                            | "population_boom"
                    ) && v.star.is_none())
                    || (matches!(k.as_str(), "comet" | "plague" | "population_boom")
                        && v.colony.is_none())
                    || v.turns < 0
                    || v.initial < 0
                    || v.star.is_some_and(|s| !self.stars.contains_key(&s))
                    || v.owner.is_some_and(|a| !self.empires.contains_key(&a))
            })
        {
            return Err(SaveError::InvalidState(
                "Invalid galactic event or wormhole target".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn bulletin(
        &self,
        entry: usize,
        owner: Option<EmpireId>,
        star: Option<StarId>,
        mut fields: BTreeMap<u8, String>,
    ) -> NewsScene {
        if let Some(empire) = owner.and_then(|id| self.empires.get(&id)) {
            fields.insert(0x85, empire.name.clone());
            fields.insert(0x90, empire.name.clone());
        }
        if let Some(star) = star.and_then(|id| self.stars.get(&id)) {
            fields.insert(0x8b, star.name.clone());
        }
        NewsScene::Bulletin { entry, fields }
    }
    pub(crate) fn dated_news(
        &mut self,
        owner: Option<EmpireId>,
        star: Option<StarId>,
        message: String,
        events: &mut Vec<TurnEvent>,
    ) {
        self.broadcast(owner, star, message, None, events);
    }
    pub(crate) fn broadcast(
        &mut self,
        owner: Option<EmpireId>,
        star: Option<StarId>,
        message: String,
        scene: Option<NewsScene>,
        events: &mut Vec<TurnEvent>,
    ) {
        for (&id, empire) in &self.empires {
            if owner != Some(id)
                && (matches!(scene, Some(NewsScene::Cache(_)))
                    || owner.is_some_and(|a| !empire.visible_empires.contains(&a))
                    || star.is_some_and(|s| !empire.explored_stars.contains(&s)))
            {
                continue;
            }
            let target = star
                .map(Destination::System)
                .unwrap_or_else(|| Destination::Government(owner.unwrap_or(id)));
            let report = Report {
                incursion: matches!(
                    scene,
                    Some(NewsScene::RaidRoom { .. } | NewsScene::RaidMovie)
                ),
                scene: if matches!(scene, Some(NewsScene::RaidRoom { .. }))
                    && owner != Some(id)
                    && !self
                        .colonies
                        .values()
                        .any(|col| col.owner == id && Some(col.star_id) == star)
                {
                    Some(NewsScene::RaidMovie)
                } else {
                    scene.clone()
                },
                turn: self.turn,
                message: message.clone(),
                target,
            };
            if id == self.player_empire {
                self.galaxy_events.news.push_back(report.clone());
            }
            events.push(TurnEvent::News {
                observer: id,
                report,
            });
        }
    }
    fn event_gate(&mut self, c: &ContentRegistry) -> Option<Option<EmpireId>> {
        let age = self.turn - 1;
        let clock = &mut self.galaxy_events;
        let lucky: Vec<_> = self
            .empires
            .values()
            .filter(|e| !e.eliminated && e.race(c).trait_levels[26] > 0)
            .map(|e| e.id)
            .collect();
        let divisor = match (clock.options.random_events, clock.options.antaran_attacks) {
            (true, true) => 8,
            (true, false) => 6,
            (false, true) => 12,
            (false, false) => 10,
        };
        for &id in &lucky {
            let ticks = clock.lucky.entry(id).or_default();
            *ticks = ticks.saturating_add(1);
        }
        for id in lucky {
            if clock.draw(1000) as u32 <= clock.lucky[&id] / divisor {
                clock.lucky.insert(id, 0);
                if age >= 50 {
                    return Some(Some(id));
                }
                break;
            }
        }
        if !clock.options.random_events {
            return None;
        }
        let mut interval = age.saturating_sub(clock.last);
        if clock.cooldown < 5 {
            clock.cooldown += 1;
            interval = 0;
        }
        let d = self.difficulty as u64 + 1;
        (clock.draw(512) as u64 <= u64::from(interval) * d / (d + 1) && age >= 50).then_some(None)
    }
    fn event_recipient(&mut self, c: &ContentRegistry, good: bool) -> Option<EmpireId> {
        let mut candidates: Vec<_> = self
            .empires
            .values()
            .filter(|e| {
                !e.eliminated
                    && (good
                        || !self.galaxy_events.active.values().any(|a| {
                            a.owner == Some(e.id)
                                && c.events.iter().any(|r| r.id == a.id && !r.good)
                        }))
            })
            .map(|e| {
                let pop = self
                    .colonies
                    .values()
                    .filter(|col| col.owner == e.id)
                    .map(|col| i64::from(col.population()))
                    .sum::<i64>();
                (e.id, pop)
            })
            .collect();
        let &(extreme_id, extreme) = candidates
            .iter()
            .min_by_key(|(id, pop)| (if good { -pop } else { *pop }, *id))?;
        let id = if candidates.len() == 1 {
            extreme_id
        } else {
            candidates.retain(|(id, _)| *id != extreme_id);
            for (_, v) in &mut candidates {
                *v = i64::from((v.abs_diff(extreme).wrapping_pow(2) as u16) as u32);
            }
            while candidates.iter().map(|x| x.1).sum::<i64>() >= 512 {
                for (_, v) in &mut candidates {
                    *v /= 2;
                }
            }
            let total = candidates.iter().map(|x| x.1).sum::<i64>();
            if total == 0 {
                candidates[0].0
            } else {
                let mut pick = i64::from(self.galaxy_events.draw(total as usize));
                candidates
                    .iter()
                    .find(|(_, w)| {
                        pick -= *w;
                        pick <= 0
                    })?
                    .0
            }
        };
        (good || self.empires[&id].race(c).trait_levels[26] == 0).then_some(id)
    }
    pub(crate) fn advance_galactic_events(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        for id in self
            .galaxy_events
            .active
            .keys()
            .cloned()
            .collect::<Vec<_>>()
        {
            let mut crisis = self.galaxy_events.active[&id].clone();
            let vanished = crisis.owner.is_some_and(|a| self.empires[&a].eliminated)
                || crisis.colony.is_some_and(|col| {
                    self.colonies
                        .get(&col)
                        .is_none_or(|t| Some(t.owner) != crisis.owner)
                });
            if vanished || self.progress_crisis(c, &mut crisis, events)? {
                self.galaxy_events.active.remove(&id);
                self.galaxy_events.completed.insert(id);
            } else {
                self.crisis_update(c, &crisis, events)?;
                self.galaxy_events.active.insert(id, crisis);
            }
        }
        if let Some(lucky) = self.event_gate(c) {
            for _ in 0..5 {
                let rule = &c.events[self.galaxy_events.rng.index(c.events.len())];
                if self.galaxy_events.completed.contains(&rule.id)
                    || self.galaxy_events.active.contains_key(&rule.id)
                    || (!rule.good && (self.difficulty == Difficulty::Tutor || lucky.is_some()))
                {
                    continue;
                }
                let owner = if let Some(a) = lucky {
                    Some(a)
                } else if matches!(rule.slot, 9 | 24) {
                    None
                } else {
                    let Some(a) = self.event_recipient(c, rule.good) else {
                        continue;
                    };
                    Some(a)
                };
                if self.start_event(c, rule, owner, events)? {
                    self.galaxy_events.last = self.turn - 1;
                    self.galaxy_events.cooldown = 0;
                    break;
                }
            }
        }
        self.expansion_news(events);
        Ok(())
    }
    fn crisis_update(
        &self,
        c: &ContentRegistry,
        crisis: &Crisis,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let name = c
            .events
            .iter()
            .find(|r| r.id == crisis.id)
            .map_or(crisis.id.as_str(), |r| &r.name);
        for &observer in self.empires.keys() {
            let (target, detail) = match crisis.id.as_str() {
                "hyperspace_flux" => (
                    Destination::Government(observer),
                    "New departures remain suspended".into(),
                ),
                "time_anomaly"
                    if let Some(star) = crisis.star
                        && self.empires[&observer].explored_stars.contains(&star) =>
                {
                    (
                        Destination::System(star),
                        format!("{} remains suspended", self.stars[&star].name),
                    )
                }
                "plague" | "population_boom" | "comet"
                    if let Some(colony) = crisis.colony
                        && self
                            .colonies
                            .get(&colony)
                            .is_some_and(|v| v.owner == observer) =>
                {
                    (
                        Destination::Colony(colony),
                        format!(
                            "{} · {}",
                            self.colonies[&colony].name,
                            self.crisis_forecast(c, crisis)?
                        ),
                    )
                }
                _ => continue,
            };
            events.push(TurnEvent::CrisisUpdate {
                observer,
                event_id: crisis.id.clone(),
                target,
                message: format!("{name} · {detail}"),
            });
        }
        Ok(())
    }
    fn expansion_news(&mut self, events: &mut Vec<TurnEvent>) {
        let stage = self.galaxy_events.expansion_stage;
        if stage >= 3 {
            return;
        }
        let mut owners: BTreeMap<StarId, BTreeSet<EmpireId>> = BTreeMap::new();
        for col in self.colonies.values() {
            owners.entry(col.star_id).or_default().insert(col.owner);
        }
        for (p, a) in &self.outposts {
            owners
                .entry(self.planets[p].star_id)
                .or_default()
                .insert(*a);
        }
        let mut totals: BTreeMap<EmpireId, usize> = BTreeMap::new();
        for (s, emp) in owners {
            if emp.len() == 1 && self.colonies.values().any(|c| c.star_id == s && !c.outpost) {
                *totals.entry(*emp.first().unwrap()).or_default() += 1;
            }
        }
        if let Some((&owner, &n)) = totals
            .iter()
            .max_by_key(|(id, n)| (**n, std::cmp::Reverse(**id)))
        {
            let half = self.stars.len() / 2;
            if n >= (usize::from(stage) + 2) * half / 4 || stage == 2 && n >= half.saturating_sub(2)
            {
                self.galaxy_events.expansion_stage += 1;
                self.broadcast(
                    Some(owner),
                    None,
                    format!(
                        "{} now controls {n} settled systems",
                        self.empires[&owner].name
                    ),
                    Some(self.bulletin(
                        128 + usize::from(stage),
                        Some(owner),
                        None,
                        BTreeMap::from([(0x81, n.to_string())]),
                    )),
                    events,
                );
            }
        }
    }
    fn ship_points(&self, c: &ContentRegistry, star: StarId) -> i32 {
        self.fleets
            .values()
            .filter(|f| f.location == FleetLocation::Orbiting(star))
            .flat_map(|f| &f.ships)
            .map(|id| {
                let ship = &self.ships[id];
                let hull = ship
                    .fitted
                    .as_ref()
                    .map(|f| &f.fit.hull)
                    .unwrap_or(&ship.hull_id);
                c.equipment
                    .classes
                    .iter()
                    .position(|h| &h.id == hull)
                    .unwrap_or(0) as i32
                    + 1
            })
            .sum()
    }
    fn crisis_research(&self, c: &ContentRegistry, e: &Crisis) -> Result<i32, CommandError> {
        self.colonies
            .values()
            .filter(|col| {
                !col.outpost
                    && !col.occupation.vacant
                    && Some(col.star_id) == e.star
                    && e.colony.is_none_or(|id| col.id == id)
            })
            .try_fold(0_i32, |sum, col| {
                sum.checked_add(self.local_yields(c, col.id)?.research)
                    .ok_or(CommandError::LimitReached)
            })
    }
    pub fn crisis_forecast(&self, c: &ContentRegistry, e: &Crisis) -> Result<String, CommandError> {
        Ok(match e.id.as_str() {
            "supernova" | "plague" => format!(
                "{} RP still needed · {} RP/turn from local scientists{}. Assign scientists at the affected colonies.",
                e.remaining,
                self.crisis_research(c, e)?,
                if e.id == "supernova" {
                    format!(" · {} turns until detonation", e.turns)
                } else {
                    String::new()
                }
            ),
            "comet" | "pirate_activity" => format!(
                "{} defense points needed · {} points/turn from ships in orbit{}.",
                e.remaining,
                e.star.map_or(0, |s| self.ship_points(c, s)),
                if e.id == "comet" {
                    format!(" · {} turns until impact", e.turns)
                } else {
                    String::new()
                }
            ),
            _ => format!("Active for {} turns", e.age),
        })
    }
    fn progress_crisis(
        &mut self,
        c: &ContentRegistry,
        e: &mut Crisis,
        events: &mut Vec<TurnEvent>,
    ) -> Result<bool, CommandError> {
        let mut outcome = String::new();
        let star = e.star;
        let fields = e
            .colony
            .and_then(|id| self.colonies.get(&id))
            .map(|col| BTreeMap::from([(0x80, col.name.clone())]))
            .unwrap_or_default();
        match e.id.as_str() {
            "supernova" | "plague" | "comet" | "pirate_activity" => {
                if e.id == "pirate_activity"
                    && i64::from(self.galaxy_events.draw(100))
                        <= i64::from(e.remaining) * 100 / i64::from(e.initial.max(1))
                {
                    let owners: BTreeSet<_> = self
                        .colonies
                        .values()
                        .filter(|col| Some(col.star_id) == star)
                        .map(|col| col.owner)
                        .collect();
                    for a in owners {
                        let f = &mut self.empires.get_mut(&a).unwrap().freight;
                        *f = f.saturating_sub(1);
                    }
                }
                let gain = if matches!(e.id.as_str(), "comet" | "pirate_activity") {
                    self.ship_points(c, star.unwrap())
                } else {
                    self.crisis_research(c, e)?
                };
                e.remaining = e.remaining.saturating_sub(gain);
                if e.remaining <= 0 {
                    outcome = "Countermeasures succeeded".into();
                } else if matches!(e.id.as_str(), "supernova" | "comet") {
                    e.turns -= 1;
                    if e.turns <= 0 {
                        if e.id == "comet" {
                            outcome = self.event_damage(c, e.colony.unwrap(), false, true)?;
                        } else {
                            let s = star.unwrap();
                            let planets = self.stars[&s].planets.clone();
                            let mut lost = 0;
                            for p in planets {
                                self.planets.get_mut(&p).unwrap().climate = PlanetClimate::Radiated;
                                self.outposts.remove(&p);
                                if let Some(col) = self.planets[&p].colony_id {
                                    let a = self.colonies[&col].owner;
                                    self.destroy_settlement(col);
                                    self.check_elimination(a);
                                    lost += 1;
                                }
                            }
                            let noun = if lost == 1 { "colony" } else { "colonies" };
                            outcome = format!("{lost} {noun} destroyed. Planets irradiated.");
                        }
                    }
                }
            }
            "hyperspace_beast" | "hyperspace_flux" | "time_anomaly" | "population_boom" => {
                if (e.age > 4 && self.galaxy_events.draw(20) == 1) || e.age > 20 {
                    outcome = "Normal conditions restored".into();
                } else if e.id == "hyperspace_beast" {
                    self.warp_beast(c, e, events);
                    e.owner = self.event_recipient(c, false);
                }
            }
            _ => return Ok(false),
        }
        e.age = e.age.saturating_add(1);
        if outcome.is_empty() {
            return Ok(false);
        }
        let name = c
            .events
            .iter()
            .find(|r| r.id == e.id)
            .map_or(e.id.as_str(), |r| &r.name);
        let location = star
            .map(|id| format!(" · {}", self.stars[&id].name))
            .unwrap_or_default();
        self.broadcast(
            e.owner,
            star,
            format!("{name}{location} · {outcome}"),
            c.events.iter().find(|rule| rule.id == e.id).map(|r| {
                self.bulletin(
                    8 + 4 * r.slot
                        + if matches!(r.slot, 2 | 24) && e.remaining > 0 {
                            3
                        } else {
                            2
                        },
                    e.owner,
                    star,
                    fields,
                )
            }),
            events,
        );
        Ok(true)
    }
}

impl GameState {
    pub(crate) fn event_damage(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        industrial: bool,
        comet: bool,
    ) -> Result<String, CommandError> {
        let col = &self.colonies[&id];
        let a = col.owner;
        let pop = col.population();
        let buildings = col.buildings.len();
        let targets = pop + buildings as u32 + col.occupation.marines + col.occupation.armor;
        let factor = (self.galaxy_events.draw(3)
            + self
                .galaxy_events
                .draw(if industrial || comet { 3 } else { 2 })) as u32;
        let mut hits = if industrial {
            1
        } else {
            (targets * factor / 10).max(1)
        };
        if industrial {
            for _ in 0..pop * factor / 10 {
                self.biological_hit(id);
            }
        }
        while hits > 0
            && self
                .colonies
                .get(&id)
                .is_some_and(|col| !col.residents.is_empty())
        {
            self.conventional_hit(c, id, &mut hits)?;
            if self.colonies[&id].residents.is_empty() {
                self.destroy_settlement(id);
            }
        }
        let after = self.colonies.get(&id);
        let losses = pop - after.map_or(0, Colony::population);
        let destroyed = buildings - after.map_or(0, |col| col.buildings.len());
        self.check_elimination(a);
        Ok(format!(
            "{losses} population lost and {destroyed} buildings destroyed"
        ))
    }
    fn warp_beast(&mut self, c: &ContentRegistry, e: &mut Crisis, events: &mut Vec<TurnEvent>) {
        let ships: Vec<_> = self
            .fleets
            .values()
            .filter(|f| {
                Some(f.owner) == e.owner && matches!(f.location, FleetLocation::InTransit { .. })
            })
            .flat_map(|f| f.ships.iter().copied())
            .collect();
        let victim = if let Some(ship) = self.galaxy_events.pick(&ships) {
            let fleet = self.fleet_of(ship).unwrap();
            let owner = fleet.owner;
            let companion = fleet.ships.iter().any(|id| *id != ship);
            if companion && self.empires[&owner].known_techs.contains("survival_pods") {
                let occupied: BTreeSet<_> = self
                    .officers
                    .people
                    .values()
                    .filter_map(|o| match o.service {
                        Service::Posted {
                            post: OfficerPost::Ship(id),
                            ..
                        } => Some(id),
                        _ => None,
                    })
                    .collect();
                let rescue = fleet
                    .ships
                    .iter()
                    .filter(|id| **id != ship && !occupied.contains(id))
                    .filter_map(|id| {
                        let fit = self.ships[id].fitted.as_ref()?;
                        let size = c
                            .equipment
                            .classes
                            .iter()
                            .position(|h| h.id == fit.fit.hull)?;
                        Some((size, *id))
                    })
                    .max()
                    .map(|(_, id)| id);
                for officer in self.officers.people.values_mut() {
                    if officer.service
                        == (Service::Posted {
                            post: OfficerPost::Ship(ship),
                            eta: 0,
                        })
                    {
                        officer.service = rescue.map_or(Service::Reserve, |id| Service::Posted {
                            post: OfficerPost::Ship(id),
                            eta: 0,
                        });
                    }
                }
            }
            let s = self.take_ship(ship);
            Some((owner, ship, s.name))
        } else {
            None
        };
        for &observer in self.empires.keys() {
            let message = match &victim {
                Some((owner, _, name)) if *owner == observer => {
                    format!("Hyperspace beast destroyed {name} in transit")
                }
                Some(_) => "A hyperspace beast destroyed a foreign ship".into(),
                None => "A hyperspace beast is searching for ships".into(),
            };
            events.push(TurnEvent::BeastActivity {
                observer,
                victim: victim.as_ref().map(|(a, s, _)| (*a, *s)),
                message,
            });
        }
    }
    fn event_colony(
        &mut self,
        c: &ContentRegistry,
        slot: usize,
        a: Option<EmpireId>,
    ) -> Option<ColonyId> {
        let eligible: Vec<_> = self
            .colonies
            .values()
            .filter(|col| {
                let p = &self.planets[&col.planet_id];
                if col.outpost
                    || col.occupation.vacant
                    || a.is_some_and(|a| a != col.owner)
                    || matches!(slot, 2 | 7 | 11 | 16 | 24) && col.buildings.contains("capitol")
                {
                    return false;
                }
                match slot {
                    1 => (p.climate as usize) < PlanetClimate::Terran as usize,
                    10 => !self.empires[&col.owner].race(c).tolerant && p.climate as usize > 1,
                    11 => p.richness == MineralRichness::UltraRich,
                    12 => p.richness != MineralRichness::UltraRich,
                    17 => self
                        .local_yields(c, col.id)
                        .is_ok_and(|y| y.max_population != col.population()),
                    _ => true,
                }
            })
            .map(|col| col.id)
            .collect();
        self.galaxy_events.pick(&eligible)
    }
    fn derelict_grants(&self, c: &ContentRegistry, a: EmpireId) -> Vec<String> {
        let learned = |key: &str| self.empires.values().any(|e| e.known_techs.contains(key));
        let shield = c.equipment.shields.iter().rev().find(|s| learned(&s.tech));
        let eligible = |id: &str| {
            c.techs
                .get(id)
                .is_some_and(|t| self.empires[&a].receives_outside(c, t))
        };
        let beams: Vec<_> = c
            .equipment
            .weapons
            .iter()
            .filter(|w| {
                w.kind == WeaponKind::Beam
                    && c.research_field(&w.id).is_some_and(|f| f.original != 74)
            })
            .collect();
        let damage = beams
            .iter()
            .filter(|w| learned(&w.id))
            .map(|w| w.damage)
            .max()
            .unwrap_or(1);
        let next = beams
            .iter()
            .filter(|w| eligible(&w.id) && (damage..=damage + 50).contains(&w.damage))
            .min_by_key(|w| w.damage);
        next.map(|w| w.id.clone())
            .into_iter()
            .chain(shield.filter(|s| eligible(&s.tech)).map(|s| s.tech.clone()))
            .collect()
    }
    fn start_event(
        &mut self,
        c: &ContentRegistry,
        r: &EventRule,
        owner: Option<EmpireId>,
        events: &mut Vec<TurnEvent>,
    ) -> Result<bool, CommandError> {
        let slot = r.slot;
        let age = self.turn - 1;
        let difficulty = self.difficulty as i32;
        if slot == 13 || matches!(slot, 2 | 24) && age < 200 || slot == 2 && !self.flux() {
            return Ok(false);
        }
        if (19..=23).contains(&slot) && !self.flux() && age < [100, 200, 300, 150, 250][slot - 19] {
            return Ok(false);
        }
        let mut e = Crisis {
            id: r.id.clone(),
            owner,
            star: None,
            colony: None,
            initial: 0,
            remaining: 0,
            turns: 0,
            age: 0,
        };
        let colony_target = matches!(slot,1|2|7|10..=12|14..=17|19..=25);
        let colony = if colony_target {
            self.event_colony(c, slot, owner)
        } else {
            None
        };
        if colony_target && colony.is_none() {
            return Ok(matches!(slot, 2 | 7 | 14 | 15 | 19..=25));
        }
        e.star = colony.map(|id| self.colonies[&id].star_id);
        if matches!(slot, 2 | 16 | 17) {
            e.colony = colony;
        }
        if matches!(slot, 2 | 14 | 16 | 17 | 24 | 25)
            && self.galaxy_events.active.values().any(|other| {
                other.star == e.star
                    && (e.colony.is_none() || other.colony.is_none() || other.colony == e.colony)
            })
        {
            return Ok(!matches!(slot, 16 | 17));
        }
        let mut fields = BTreeMap::new();
        if let Some(col) = colony.map(|id| &self.colonies[&id]) {
            fields.insert(0x80, col.name.clone());
        }
        let mut variant = usize::from(matches!(slot, 9 | 25 | 26)) * 3;
        let mut detail = String::new();
        let mut active = false;
        match slot {
            0 => {
                let a = owner.unwrap();
                let grants = self.derelict_grants(c, a);
                if grants.is_empty() {
                    return Ok(false);
                }
                for (token, id) in [0x8d, 0x8e].into_iter().zip(&grants) {
                    fields.insert(token, c.techs[id].name.clone());
                }
                variant = usize::from(grants.len() > 1);
                for k in &grants {
                    self.empires
                        .get_mut(&a)
                        .unwrap()
                        .grant_outside(c, &c.techs[k]);
                }
                self.refresh_equipment(c, a)?;
                detail = format!(
                    "Recovered {}",
                    grants
                        .iter()
                        .map(|k| c.techs[k].name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            1 | 11 | 12 => {
                let col = self.colonies.get_mut(&colony.unwrap()).unwrap();
                let p = self.planets.get_mut(&col.planet_id).unwrap();
                if slot == 1 {
                    p.climate = PlanetClimate::Terran;
                    col.build_queue
                        .retain(|o| !matches!(o,BuildItem::Project(s) if s=="terraforming"));
                    detail = "Climate improved to Terran".into();
                } else {
                    let old = p.richness as usize;
                    p.richness = MineralRichness::ALL[if slot == 11 {
                        old.saturating_sub(1)
                    } else {
                        (old + 2).min(4)
                    }];
                    fields.insert(0x8c, format!("{:?}", p.richness));
                    detail = format!("Minerals are now {:?}", p.richness);
                }
            }
            2 => {
                e.remaining = 10 * (self.galaxy_events.draw(5) + 10 + difficulty);
                e.turns = self.galaxy_events.draw(5) + 10 - difficulty;
                active = true;
            }
            3 => {
                let p = self.empires.get_mut(&owner.unwrap()).unwrap();
                if p.research_progress < 10 {
                    return Ok(true);
                }
                let loss = p.research_progress.min(50 + self.galaxy_events.draw(50));
                fields.insert(0x81, loss.to_string());
                if let Some(tech) = p.active_research.as_ref().and_then(|k| c.techs.get(k)) {
                    fields.insert(0x86, tech.name.clone());
                }
                p.research_progress -= loss;
                detail = format!("{loss} RP lost");
            }
            4 | 5 => {
                let a = owner.unwrap();
                let contacts: Vec<_> = self
                    .empires
                    .keys()
                    .filter(|&&b| {
                        b != a
                            && !self.empires[&b].eliminated
                            && self.relationship(a, b).is_some()
                            && !self.at_war(a, b)
                    })
                    .copied()
                    .collect();
                let Some(b) = self.galaxy_events.pick(&contacts) else {
                    return Ok(false);
                };
                fields.insert(0x92, self.empires[&b].name.clone());
                let delta = if slot == 4 { -100 } else { 100 };
                for (i, j) in [(a, b), (b, a)] {
                    let rel = self.foreign_office(i, j);
                    rel.disposition = (rel.disposition + delta).clamp(-100, 100);
                }
                detail = format!(
                    "Relations with {} {}",
                    self.empires[&b].name,
                    if delta > 0 {
                        "improved"
                    } else {
                        "deteriorated"
                    }
                );
            }
            6 => {
                let gift = crate::economy::amount(i64::from(age / 20 + 1) * 100)?;
                let p = self.empires.get_mut(&owner.unwrap()).unwrap();
                p.treasury = p
                    .treasury
                    .checked_add(gift)
                    .ok_or(CommandError::LimitReached)?;
                fields.insert(0x81, gift.to_string());
                detail = format!("Received {gift} BC");
            }
            7 | 10 => {
                let id = colony.unwrap();
                let col = &self.colonies[&id];
                let before = (col.population(), col.buildings.len());
                detail = self.event_damage(c, id, slot == 10, false)?;
                let after = self.colonies.get(&id);
                let killed = before.0 - after.map_or(0, |col| col.population());
                let lost = before.1 - after.map_or(0, |col| col.buildings.len());
                fields.insert(0x81, killed.to_string());
                fields.insert(0x82, lost.to_string());
                if slot == 7 && killed == 0 {
                    variant = 1;
                    fields.insert(0x81, lost.to_string());
                }
            }
            8 | 26 | 27 => {
                let a = owner.unwrap();
                let ships: Vec<_> = self
                    .ships
                    .values()
                    .filter(|s| s.owner == a)
                    .map(|s| s.id)
                    .collect();
                let Some(id) = self.galaxy_events.pick(&ships) else {
                    return Ok(false);
                };
                if slot == 27 {
                    self.galaxy_events.completed.insert(r.id.clone());
                    return Ok(true);
                }
                if slot == 8 {
                    e.star = self.fleet_of(id).and_then(|f| match f.location {
                        FleetLocation::Orbiting(s) => Some(s),
                        _ => None,
                    });
                    let ship = self.take_ship(id);
                    detail = format!("{} destroyed", ship.name);
                } else {
                    active = true;
                }
            }
            9 | 17 | 25 => {
                active = true;
            }
            14 => {
                if self.empires[&owner.unwrap()].freight < 4 {
                    return Ok(false);
                }
                let owners: BTreeSet<_> = self
                    .colonies
                    .values()
                    .filter(|c| Some(c.star_id) == e.star)
                    .map(|c| c.owner)
                    .collect();
                let mut total = 0;
                for a in owners {
                    total += self.command_account(c, a)?.1;
                }
                e.remaining = total * [1, 2, 3, 5, 4][difficulty as usize] / 5;
                if e.remaining < 5 {
                    return Ok(true);
                }
                active = true;
            }
            15 => {
                let p = self.empires.get_mut(&owner.unwrap()).unwrap();
                if p.treasury < 100 {
                    return Ok(false);
                }
                let loss = crate::economy::amount(
                    i64::from(p.treasury) * i64::from(29 + self.galaxy_events.draw(21)) / 100,
                )?;
                fields.insert(0x81, loss.to_string());
                p.treasury -= loss;
                detail = format!("{loss} BC stolen");
            }
            16 => {
                e.remaining = self
                    .crisis_research(c, &e)?
                    .saturating_mul(2 * difficulty + self.galaxy_events.draw(8));
                if e.remaining <= 0 {
                    return Ok(true);
                }
                active = true;
            }
            18 => {
                let a = owner.unwrap();
                let p = self.empires.get_mut(&a).unwrap();
                let Some(k) = p.active_research.take() else {
                    return Ok(true);
                };
                let grants = p.grant_selected(c, k.clone());
                p.research_progress = 0;
                for tech_id in grants {
                    events.push(TurnEvent::TechResearched { empire: a, tech_id });
                }
                fields.insert(0x86, c.techs[&k].name.clone());
                detail = format!("Completed {}", c.techs[&k].name);
                self.refresh_equipment(c, a)?;
            }
            19..=23 => {
                let eta = self.galaxy_events.draw(5) as u32 + 1;
                self.spawn_monster(c, &r.id, e.star.unwrap(), true, eta)?;
                active = true;
            }
            24 => {
                e.turns = self.galaxy_events.draw(5) + 10 - difficulty;
                e.remaining = self.crisis_research(c, &e)?.saturating_mul(e.turns);
                active = true;
            }
            28 => {
                let fleets: Vec<_> = self
                    .fleets
                    .values()
                    .filter_map(|f| match f.location {
                        FleetLocation::InTransit { destination, .. }
                            if Some(f.owner) == owner
                                && self
                                    .fleet_eta_turns(c, f.id, destination)
                                    .is_some_and(|n| n > 1) =>
                        {
                            Some((f.id, destination))
                        }
                        _ => None,
                    })
                    .collect();
                let Some((f, s)) = self.galaxy_events.pick(&fleets) else {
                    return Ok(false);
                };
                fields.insert(0x81, self.fleets[&f].ships.len().to_string());
                self.arrive(c, f, s, events)?;
                e.star = Some(s);
                detail = format!("Fleet #{} delivered to {}", f.0, self.stars[&s].name);
            }
            _ => return Ok(false),
        }
        if matches!(slot, 2 | 24) {
            fields.insert(0x81, e.turns.to_string());
        }
        let subject = e
            .star
            .map(|s| self.stars[&s].name.as_str())
            .or_else(|| owner.map(|a| self.empires[&a].name.as_str()))
            .unwrap_or("Galaxy");
        let title = format!("{} · {subject}", r.name);
        if active {
            e.initial = e.remaining;
            detail = match slot {
                2 | 14 | 16 | 24 => self.crisis_forecast(c, &e)?,
                9 => "New fleet departures are suspended".into(),
                17 => "Population growth accelerated".into(),
                25 => "Colony production and growth suspended".into(),
                26 => "Ships in hyperspace are at risk".into(),
                _ => self
                    .monsters
                    .forces
                    .values()
                    .rev()
                    .find(|f| f.kind == r.id && f.roaming && !f.ships.is_empty())
                    .map_or_else(
                        || "Roaming creature approaching".into(),
                        |f| format!("Approaching in {} turns", f.eta),
                    ),
            };
            self.galaxy_events.active.insert(e.id.clone(), e.clone());
        } else {
            self.galaxy_events.completed.insert(r.id.clone());
        }
        self.broadcast(
            owner,
            e.star,
            format!("{title} · {detail}"),
            Some(self.bulletin(8 + 4 * slot + variant, owner, e.star, fields)),
            events,
        );
        Ok(true)
    }
}

impl GameState {
    pub(crate) fn flux_blocks(&self, c: &ContentRegistry, a: EmpireId) -> bool {
        self.flux() && self.empires[&a].race(c).trait_levels[29] == 0
    }
    pub(crate) fn populate_discoveries(&mut self, c: &ContentRegistry, draws: &[(StarId, usize)]) {
        let settled: BTreeSet<_> = self.colonies.values().map(|c| c.star_id).collect();
        let sites = &mut self.galaxy_events.discoveries;
        for &(star, kind) in draws.iter().filter(|(s, _)| !settled.contains(s)) {
            let site = match kind {
                2 => Discovery::Cache(50),
                3 => Discovery::Cache(100),
                7 => {
                    let planets: Vec<_> = self.stars[&star]
                        .planets
                        .iter()
                        .filter(|id| {
                            let p = &self.planets[id];
                            p.body == Body::Planet
                                && p.climate.supports_farming()
                                && p.size as u8 >= PlanetSize::Medium as u8
                        })
                        .copied()
                        .collect();
                    if planets.is_empty() {
                        continue;
                    }
                    Discovery::Splinter(planets[self.galaxy_events.rng.index(planets.len())])
                }
                8 => {
                    let pool: Vec<_> = c
                        .officers
                        .roster
                        .iter()
                        .filter(|t| {
                            t.id.0 < 38
                                && self
                                    .officers
                                    .people
                                    .get(&t.id)
                                    .is_some_and(|o| o.service == Service::Free)
                        })
                        .map(|t| t.id)
                        .collect();
                    if pool.is_empty() {
                        continue;
                    }
                    let id = pool[self.galaxy_events.rng.index(pool.len())];
                    self.officers.people.get_mut(&id).unwrap().service = Service::Stranded(star);
                    Discovery::Stranded(id)
                }
                _ => continue,
            };
            sites.insert(star, site);
        }
    }
    // Earlier public scenario seeds use this placement and draw sequence.
    pub(crate) fn place_legacy_wormholes(&mut self, requests: usize, size_rank: usize) {
        let settled: BTreeSet<_> = self.colonies.values().map(|c| c.star_id).collect();
        let mut pool: Vec<_> = self
            .stars
            .values()
            .filter(|s| {
                !settled.contains(&s.id)
                    && !self.galaxy_events.discoveries.contains_key(&s.id)
                    && s.planets
                        .iter()
                        .any(|p| self.planets[p].body == Body::Planet)
                    && s.planets
                        .iter()
                        .all(|p| self.planets[p].special == Special::None)
            })
            .map(|s| s.id)
            .collect();
        let scale = size_rank - 1;
        for _ in 0..requests.min(4 * (scale + 1)) {
            if pool.len() < 2 {
                break;
            }
            let i = self.galaxy_events.rng.index(pool.len());
            let a = pool.swap_remove(i);
            let ends: Vec<_> = pool
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    distance(self.stars[&a].position, self.stars[s].position)
                        > (3 + scale) as f32 * PARSECS_TO_WORLD
                })
                .map(|(i, _)| i)
                .collect();
            if let Some(i) = self.galaxy_events.pick(&ends) {
                let b = pool.swap_remove(i);
                self.galaxy_events.wormholes.insert(a, b);
                self.galaxy_events.wormholes.insert(b, a);
            }
        }
    }
    pub(crate) fn discover_site(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        star: StarId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let Some(site) = self.galaxy_events.discoveries.remove(&star) else {
            return Ok(());
        };
        let (scene, message) = match site {
            Discovery::Cache(bc) => {
                let e = self.empires.get_mut(&owner).unwrap();
                e.treasury = e
                    .treasury
                    .checked_add(bc)
                    .ok_or(CommandError::LimitReached)?;
                (NewsScene::Cache(bc), format!("Recovered {bc} BC"))
            }
            Discovery::Splinter(p) => {
                if self.planets[&p].colony_id.is_some() {
                    return Ok(());
                }
                let id = self.found_colony(c, owner, p)?;
                let limit = self.local_yields(c, id)?.max_population.min(3);
                let race = self.empires[&owner].race(c);
                let species = Species::Stock(race.id.clone());
                let col = self.colonies.get_mut(&id).unwrap();
                while col.population() < limit {
                    col.residents.push(crate::galaxy::make_resident(
                        &mut self.next_resident_id,
                        owner,
                        species.clone(),
                        Job::Farmer,
                    )?);
                }
                for (i, r) in col.residents.iter_mut().enumerate() {
                    r.job = if race.diet == Diet::Lithovore {
                        Job::ALL[1 + self.rng.index(2)]
                    } else if i == 0 && race.diet == Diet::Cybernetic {
                        Job::Worker
                    } else {
                        Job::Farmer
                    };
                }
                events.push(TurnEvent::ColonyFounded {
                    colony_id: id,
                    planet_id: p,
                    star_id: star,
                });
                (
                    NewsScene::Splinter,
                    format!(
                        "Splinter colony joined with {} population",
                        col.population()
                    ),
                )
            }
            Discovery::Stranded(id) => {
                if !self.rescue_officer(c, owner, id) {
                    self.galaxy_events.discoveries.insert(star, site);
                    return Ok(());
                }
                let profession = self.officers.people[&id].profession;
                self.broadcast(
                    Some(owner),
                    Some(star),
                    format!(
                        "Explorers at {} rescued a stranded {profession:?}.",
                        self.stars[&star].name
                    ),
                    Some(NewsScene::Rescue(id)),
                    events,
                );
                return Ok(());
            }
        };
        self.broadcast(
            Some(owner),
            Some(star),
            format!("{} · {message}", self.stars[&star].name),
            Some(scene),
            events,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(c: &ContentRegistry, seed: u64, options: CampaignOptions) -> GameState {
        GameState::new_campaign_with_options(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 1,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            options,
        )
        .unwrap()
    }
    #[test]
    fn only_the_fleet_that_finds_a_cache_reports_it_to_its_empire() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 2,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let player = g.player_empire;
        let rival = *g.empires.keys().find(|&&id| id != player).unwrap();
        let star = g
            .colonies
            .values()
            .find(|col| col.owner == player)
            .unwrap()
            .star_id;
        for (finder, observer, bc) in [(rival, player, 50), (player, rival, 100)] {
            let spectator = g.empires.get_mut(&observer).unwrap();
            spectator.visible_empires.insert(finder);
            spectator.explored_stars.insert(star);
            g.galaxy_events
                .discoveries
                .insert(star, Discovery::Cache(bc));
            let fleet = g.fleets.values().find(|f| f.owner == finder).unwrap().id;
            let treasury = g.empires[&finder].treasury;
            let mut events = vec![];
            g.arrive(&c, fleet, star, &mut events).unwrap();
            assert_eq!(g.empires[&finder].treasury, treasury + bc);
            let recipients: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    TurnEvent::News { observer, report }
                        if report.scene == Some(NewsScene::Cache(bc)) =>
                    {
                        Some(*observer)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(recipients, [finder]);
            assert_eq!(
                g.pending_news().and_then(|r| r.scene.as_ref()),
                (finder == player).then_some(&NewsScene::Cache(bc))
            );
        }
    }
    #[test]
    fn disabled_events_and_lucky_have_independent_gates() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(
            &c,
            1,
            CampaignOptions {
                random_events: false,
                antaran_attacks: true,
            },
        );
        g.turn = 121;
        let rng = g.galaxy_events.rng;
        assert_eq!(g.event_gate(&c), None);
        assert_eq!(g.galaxy_events.rng, rng);
        let a = g.player_empire;
        let mut traits = g.empires[&a].race(&c).trait_levels;
        traits[26] = 1;
        g.empires.get_mut(&a).unwrap().evolved_traits = Some(traits);
        g.galaxy_events.lucky.insert(a, 12000);
        assert_eq!(g.event_gate(&c), Some(Some(a)));
        assert_eq!(g.galaxy_events.lucky[&a], 0);
        assert_eq!(g.event_recipient(&c, false), None);
        g.galaxy_events.options.random_events = true;
        g.turn = 49;
        g.galaxy_events.lucky.insert(a, 12000);
        assert_eq!(g.event_gate(&c), None);
        assert!(
            !g.start_event(&c, &c.events[13], Some(a), &mut vec![])
                .unwrap()
        );
        assert!(g.galaxy_events.completed.is_empty());
    }
    #[test]
    fn generated_orbits_and_wormhole_endpoints_follow_the_galaxy_rules() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut empty = false;
        let mut gaps = false;
        let mut pairs = 0;
        for seed in 0..8 {
            let g = GameState::found_empire(
                &c,
                GalaxyConfig {
                    seed,
                    size_id: "large".into(),
                    empire_count: 8,
                    player_race_id: "psilon".into(),
                },
                Civilization::Average,
                ShipRules::Tactical,
                Difficulty::Average,
                CampaignOptions::default(),
                &Founding::default(),
            )
            .unwrap();
            for s in g.stars.values() {
                empty |= s.planets.is_empty();
                let occupied: BTreeSet<_> = s.planets.iter().map(|p| g.planets[p].orbit).collect();
                assert_eq!(occupied.len(), s.planets.len());
                gaps |= occupied.iter().copied().ne(0..occupied.len() as u8);
            }
            for (&a, &b) in &g.galaxy_events.wormholes {
                assert_eq!(g.galaxy_events.wormholes[&b], a);
                assert!(!g.stars[&a].planets.is_empty());
                assert!(g.guarded_by(a).is_none());
                assert!(g.colonies.values().all(|col| col.star_id != a));
                assert!(
                    distance(g.stars[&a].position, g.stars[&b].position) > 5. * PARSECS_TO_WORLD
                );
            }
            pairs += g.galaxy_events.wormholes.len() / 2;
            assert!(g.galaxy_events.wormholes.len() / 2 <= 12);
        }
        assert!(empty && gaps && pairs > 0);
    }
    #[test]
    fn one_turn_wormhole_uses_the_same_preview_and_physical_arrival() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, 2, CampaignOptions::default());
        let a = g.player_empire;
        let fleet = g.fleets.values().find(|f| f.owner == a).unwrap().clone();
        let FleetLocation::Orbiting(from) = fleet.location else {
            unreachable!()
        };
        let to = g
            .stars
            .values()
            .max_by_key(|s| distance(s.position, g.stars[&from].position) as i32)
            .unwrap()
            .id;
        // Explicit distant pair, including a yet-unexplored exit.
        g.galaxy_events.wormholes = BTreeMap::from([(from, to), (to, from)]);
        assert_eq!(g.known_wormhole(a, from), Some(to));
        assert_eq!(g.fleet_eta_turns(&c, fleet.id, to), Some(1));
        g.apply_command(
            &c,
            a,
            PlayerCommand::MoveFleet {
                fleet_id: fleet.id,
                destination: to,
            },
        )
        .unwrap();
        assert_eq!(g.fleet_eta_turns(&c, fleet.id, to), Some(1));
        let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let command = PlayerCommand::EndTurn;
        assert_eq!(
            g.apply_command(&c, a, command.clone()).unwrap(),
            replay.apply_command(&c, a, command).unwrap()
        );
        assert_eq!(g, replay);
        assert_eq!(g.fleets[&fleet.id].location, FleetLocation::Orbiting(to));
    }
    #[test]
    fn raid_precedes_a_batch_and_acknowledgment_only_consumes_reports() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, 8, CampaignOptions::default());
        let a = g.player_empire;
        let historic =
            r#"{"incursion":false,"turn":10,"message":"Old story","target":{"Government":0}}"#;
        g.galaxy_events
            .news
            .push_back(serde_json::from_str(historic).unwrap());
        g.broadcast(
            Some(a),
            None,
            "Second story".into(),
            Some(NewsScene::Expansion),
            &mut vec![],
        );
        g.broadcast(
            Some(a),
            None,
            "Incoming".into(),
            Some(NewsScene::RaidRoom {
                returning: false,
                variant: 0,
            }),
            &mut vec![],
        );
        let mut expected = g.clone();
        assert!(g.pending_news().unwrap().incursion);
        assert!(
            g.apply_command(&c, a, PlayerCommand::AcknowledgeBroadcast)
                .is_err()
        );
        assert_eq!(g, expected);
        g.apply_command(&c, a, PlayerCommand::AcknowledgeNews)
            .unwrap();
        assert_eq!(g.pending_news().unwrap().message, "Old story");
        let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        assert_eq!(loaded.queued_news(), g.queued_news());
        loaded
            .apply_command(&c, a, PlayerCommand::AcknowledgeBroadcast)
            .unwrap();
        expected.galaxy_events.news.clear();
        assert_eq!(loaded, expected);
        assert!(
            loaded
                .apply_command(&c, a, PlayerCommand::AcknowledgeBroadcast)
                .is_err()
        );
    }
    #[test]
    fn simultaneous_crises_and_news_survive_ack_and_lost_recipient() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, 8, CampaignOptions::default());
        let a = g.player_empire;
        g.turn = 220;
        assert!(g.start_event(&c, &c.events[9], None, &mut vec![]).unwrap());
        assert!(
            g.start_event(&c, &c.events[25], Some(a), &mut vec![])
                .unwrap()
        );
        let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let total = g.galaxy_events.news.len();
        let state = g.galaxy_events.rng;
        g.apply_command(&c, a, PlayerCommand::AcknowledgeNews)
            .unwrap();
        replay
            .apply_command(&c, a, PlayerCommand::AcknowledgeNews)
            .unwrap();
        assert_eq!(g, replay);
        assert_eq!(total - 1, g.galaxy_events.news.len());
        assert_eq!(g.galaxy_events.rng, state);
        let crisis = g.galaxy_events.active["time_anomaly"].clone();
        let id = g
            .colonies
            .values()
            .find(|col| Some(col.star_id) == crisis.star)
            .unwrap()
            .id;
        assert_eq!(g.colony_yields(&c, id).unwrap().research, 0);
        let fleet = g.fleets.values().find(|f| f.owner == a).unwrap().id;
        assert!(
            g.apply_command(
                &c,
                a,
                PlayerCommand::MoveFleet {
                    fleet_id: fleet,
                    destination: StarId(0)
                }
            )
            .is_err()
        );
        g.empires.get_mut(&a).unwrap().eliminated = true;
        g.galaxy_events.options.random_events = false;
        g.advance_galactic_events(&c, &mut vec![]).unwrap();
        assert!(!g.galaxy_events.active.contains_key("time_anomaly"));
        assert!(g.flux());
    }
}
