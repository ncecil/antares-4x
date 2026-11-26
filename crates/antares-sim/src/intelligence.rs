use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    Officer(LeaderId),
    Government(EmpireId),
    Approach(FleetId, StarId),
    Ship(ShipId, StarId),
    System(StarId),
    Fleet(FleetId, StarId),
    Colony(ColonyId),
    Research,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewsScene {
    Rescue(LeaderId),
    Event(String),
    /// Installed EVENTMSG record and its substitutions, frozen when the event happens.
    Bulletin {
        entry: usize,
        fields: std::collections::BTreeMap<u8, String>,
    },
    Cache(i32),
    Splinter,
    Expansion,
    AntaranVictory,
    Orion,
    RaidRoom {
        returning: bool,
        variant: u8,
    },
    RaidMovie,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub incursion: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<NewsScene>,
    pub turn: u32,
    pub message: String,
    pub target: Destination,
}

impl Report {
    /// Resolve the original structured officer label at display time, including archived reports.
    pub fn display_message<'a>(&'a self, c: &ContentRegistry) -> std::borrow::Cow<'a, str> {
        if let Destination::Officer(id) = self.target
            && let Some(template) = c.officers.template(id)
            && let Some(name) = &template.name
            && let Some(detail) = self
                .message
                .strip_prefix(&format!("{:?} #{} ", template.profession, id.0))
        {
            return format!("{:?} {name} {detail}", template.profession).into();
        }
        self.message.as_str().into()
    }
    pub fn from_event(
        g: &GameState,
        c: &ContentRegistry,
        player: EmpireId,
        event: &TurnEvent,
    ) -> Option<Self> {
        let (message, target) = match event {
            TurnEvent::News { observer, report } if *observer == player => {
                return Some(report.clone());
            }
            TurnEvent::Officer { owner, id, message } if *owner == player => {
                (message.clone(), Destination::Officer(*id))
            }
            TurnEvent::CrisisUpdate {
                observer,
                message,
                target,
                ..
            } if *observer == player => (message.clone(), *target),
            TurnEvent::BeastActivity {
                observer, message, ..
            } if *observer == player => (message.clone(), Destination::Government(player)),
            TurnEvent::FirstContact { observer, other } if *observer == player => (
                format!("First contact with {}.", g.empires()[other].race(c).name),
                Destination::Government(*other),
            ),
            TurnEvent::Diplomatic {
                observer,
                other,
                message,
                ..
            } if *observer == player => (message.clone(), Destination::Government(*other)),
            TurnEvent::Occupation {
                colony,
                star,
                owner,
                previous,
                message,
                ..
            } if *owner == player || *previous == player => (
                message.clone(),
                colony
                    .filter(|id| g.colonies().get(id).is_some_and(|col| col.owner == player))
                    .map_or(Destination::System(*star), Destination::Colony),
            ),
            TurnEvent::Incoming {
                observer,
                fleet,
                star,
                eta,
                seen,
            } if *observer == player => (
                format!(
                    "Fleet approaching {} · {} ships detected · ETA {} turn{}",
                    g.stars()[star].name,
                    seen,
                    eta,
                    if *eta == 1 { "" } else { "s" }
                ),
                Destination::Approach(*fleet, *star),
            ),
            TurnEvent::ObservedBattle { observer, star } if *observer == player => (
                format!("Space battle observed at {}.", g.stars()[star].name),
                Destination::System(*star),
            ),
            TurnEvent::Battle(r) if r.target.attacker == player || r.target.defender == player => (
                format!(
                    "Battle of {} · {} holds orbit after {} rounds",
                    g.battle_system(r.target),
                    g.combatant_name(if r.attacker_won {
                        r.target.attacker
                    } else {
                        r.target.defender
                    }),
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
                    // The original birth routine updates the workforce without posting a turn message.
                    ColonyReport::Birth(_) => return None,
                    ColonyReport::Loss(_) => "lost one million population to starvation".into(),
                    ColonyReport::Arrival(_) => "one million colonists arrived".into(),
                    ColonyReport::TransitLoss(_) => "a colony transport was lost on arrival".into(),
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
                    "Outpost established at {}. Fleet supply extended.",
                    g.planet_name(*planet, false)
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
                        "Your fleet has arrived at {}.",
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
        Some(Self {
            incursion: false,
            scene: None,
            turn: g.turn(),
            message,
            target,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySample {
    pub turn: u32,
    pub values: [u64; 4],
}
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intelligence {
    pub history: VecDeque<HistorySample>,
    pub reports: VecDeque<Report>,
    pub(crate) past_contacts: BTreeSet<EmpireId>,
    routes: BTreeSet<(FleetId, StarId)>,
}

impl GameState {
    pub fn lore(&self, c: &ContentRegistry, owner: EmpireId) -> bool {
        let e = &self.empires[&owner];
        self.officers.lore.contains(&owner)
            || e.race(c).trait_levels[27] > 0
            || e.known_techs.contains("galactic_lore")
    }
    pub fn history_roster(&self, c: &ContentRegistry, owner: EmpireId) -> Vec<EmpireId> {
        let e = &self.empires[&owner];
        let all = self.lore(c, owner);
        std::iter::once(owner)
            .chain(
                self.empires
                    .values()
                    .filter(|v| {
                        v.id != owner && !v.eliminated && (e.visible_empires.contains(&v.id) || all)
                    })
                    .map(|e| e.id),
            )
            .collect()
    }
    pub fn statistics_roster(&self, c: &ContentRegistry, owner: EmpireId) -> Vec<EmpireId> {
        let e = &self.empires[&owner];
        let all = self.lore(c, owner);
        let mut rows = vec![owner];
        rows.extend(
            self.empires
                .values()
                .filter(|v| v.id != owner && !v.eliminated && e.visible_empires.contains(&v.id))
                .map(|v| v.id),
        );
        rows.extend(
            self.empires
                .values()
                .filter(|v| {
                    v.id != owner
                        && !v.eliminated
                        && !e.visible_empires.contains(&v.id)
                        && e.intel.past_contacts.contains(&v.id)
                })
                .map(|v| v.id),
        );
        for other in self.empires.values() {
            if (other.eliminated || all) && !rows.contains(&other.id) {
                rows.push(other.id);
            }
        }
        rows
    }
    pub(crate) fn record_history(&mut self, c: &ContentRegistry) {
        for e in self.empires.values_mut() {
            let mut values = [0; 4];
            for col in self
                .colonies
                .values()
                .filter(|col| col.owner == e.id && !col.outpost)
            {
                values[0] += u64::from(col.population());
                values[1] += col
                    .buildings
                    .iter()
                    .filter_map(|k| c.buildings.get(k))
                    .map(|b| b.cost.max(0) as u64)
                    .sum::<u64>();
            }
            for ship in self.ships.values().filter(|s| s.owner == e.id) {
                let class = c
                    .equipment
                    .classes
                    .iter()
                    .position(|h| {
                        h.id.eq_ignore_ascii_case(&c.hulls[&ship.hull_id].hull_class)
                    })
                    .unwrap_or(0);
                values[2] += 20u64.checked_shl(class.min(31) as u32).unwrap_or(0);
            }
            for f in c.fields.values() {
                if f.kind == FieldKind::Repeatable {
                    if let Some(level) = e
                        .hyper_levels
                        .get(&f.id)
                        .or_else(|| f.members.iter().find_map(|k| e.hyper_levels.get(k)))
                        && *level > 0
                    {
                        values[3] += f.cost.max(0) as u64 + 10000 * u64::from(*level - 1);
                    }
                } else {
                    let members = f.members.iter().filter(|k| {
                        c.techs
                            .get(*k)
                            .is_some_and(|t| t.application.is_some_and(|i| i > 0))
                    });
                    let count = 1 + members.clone().count() as u64;
                    let known = u64::from(
                        e.research_fields
                            .as_ref()
                            .is_some_and(|fields| fields.contains(&f.id)),
                    ) + members.filter(|k| e.known_techs.contains(*k)).count() as u64;
                    values[3] += f.cost.max(0) as u64 * known / count;
                }
            }
            e.intel.history.push_back(HistorySample {
                turn: self.turn,
                values,
            });
            if e.intel.history.len() > 350 {
                e.intel.history.pop_front();
            }
        }
    }
    pub(crate) fn approach_warnings(&mut self, c: &ContentRegistry, events: &mut Vec<TurnEvent>) {
        for owner in self.empires.keys().copied().collect::<Vec<_>>() {
            if self.empires[&owner].eliminated {
                continue;
            }
            let supply = self.supply_stars(owner);
            let mut routes = BTreeSet::new();
            for fleet in self.fleets.values().filter(|f| f.owner != owner) {
                let FleetLocation::InTransit { destination, .. } = fleet.location else {
                    continue;
                };
                if fleet.returning || !supply.contains(&destination) {
                    continue;
                }
                let seen = self.detected_ships(c, owner, fleet);
                if seen.is_empty() {
                    continue;
                }
                routes.insert((fleet.id, destination));
                if !self.empires[&owner]
                    .intel
                    .routes
                    .contains(&(fleet.id, destination))
                {
                    events.push(TurnEvent::Incoming {
                        observer: owner,
                        fleet: fleet.id,
                        star: destination,
                        eta: self.observed_eta(c, owner, fleet, destination).unwrap_or(1),
                        seen: seen.len() as u32,
                    });
                }
            }
            self.empires.get_mut(&owner).unwrap().intel.routes = routes;
        }
    }
    pub fn observed_eta(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        f: &Fleet,
        star: StarId,
    ) -> Option<u32> {
        if f.owner == owner {
            return self.fleet_eta_turns(c, f.id, star);
        }
        let visible = self.detected_ships(c, owner, f);
        let speed = visible
            .iter()
            .filter_map(|s| self.ship_movement(c, *s).ok().map(|v| v.0))
            .reduce(f32::min)?;
        let dest = self.stars.get(&star)?;
        if self.charted(owner, star) {
            Some(self.travel_turns(f, dest, speed))
        } else {
            Some((distance(f.position, dest.position) / (speed * PARSECS_TO_WORLD)).ceil() as u32)
        }
    }
    pub fn known_route(&self, c: &ContentRegistry, owner: EmpireId, f: &Fleet) -> Option<StarId> {
        let FleetLocation::InTransit { destination, .. } = f.location else {
            return None;
        };
        if f.owner == owner {
            return Some(destination);
        }
        (!f.returning
            && !self.detected_ships(c, owner, f).is_empty()
            && (self.supply_stars(owner).contains(&destination)
                || self.stars[&destination].planets.iter().any(|p| {
                    self.outposts.contains_key(p)
                        && self.empires[&owner]
                            .surveys
                            .get(p)
                            .is_some_and(|s| s.outpost)
                })))
        .then_some(destination)
    }
    pub(crate) fn archive_reports(&mut self, c: &ContentRegistry, events: &[TurnEvent]) {
        for owner in self.empires.keys().copied().collect::<Vec<_>>() {
            let reports: Vec<_> = events
                .iter()
                .filter_map(|ev| Report::from_event(self, c, owner, ev))
                .collect();
            let log = &mut self.empires.get_mut(&owner).unwrap().intel.reports;
            log.extend(reports);
            while log.len() > 100 {
                log.pop_front();
            }
        }
    }
    pub fn incoming_eta(&self, c: &ContentRegistry, owner: EmpireId, star: StarId) -> Option<u32> {
        self.empires
            .get(&owner)?
            .intel
            .routes
            .iter()
            .filter(|(_, s)| *s == star)
            .filter_map(|(id, _)| self.fleets.get(id))
            .filter(|f| self.known_route(c, owner, f) == Some(star))
            .filter_map(|f| self.observed_eta(c, owner, f, star))
            .min()
    }
    pub fn actionable(&self, c: &ContentRegistry, owner: EmpireId, target: Destination) -> bool {
        match target {
            Destination::Government(id) => self.relationship(owner, id).is_some(),
            Destination::Officer(id) => self
                .officers
                .people
                .get(&id)
                .is_some_and(|o| o.owner == Some(owner)),
            Destination::Research => true,
            Destination::Colony(id) => self.colonies.get(&id).is_some_and(|v| v.owner == owner),
            Destination::Ship(id, _) => self.ships.get(&id).is_some_and(|s| s.owner == owner),
            Destination::System(s) => {
                self.empires[&owner].explored_stars.contains(&s) || self.observes_system(owner, s)
            }
            Destination::Fleet(id, _) => self.fleets.get(&id).is_some_and(|f| f.owner == owner),
            Destination::Approach(id, star) => self.fleets.get(&id).is_some_and(|f| {
                self.known_route(c, owner, f) == Some(star)
                    && self.supply_stars(owner).contains(&star)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn galaxy(c: &ContentRegistry) -> GameState {
        GameState::found_empire(
            c,
            GalaxyConfig {
                seed: 10,
                size_id: "small".into(),
                empire_count: 3,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap()
    }
    #[test]
    fn star_name_disclosure_does_not_grant_a_survey() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = galaxy(&c);
        let a = g.player_empire();
        let orion = g.monsters.orion.unwrap();
        let name = g.stars[&orion].name.clone();
        assert_eq!(g.star_name(&c, a, orion), None);
        g.empires
            .get_mut(&a)
            .unwrap()
            .known_techs
            .insert("galactic_lore".into());
        assert_eq!(g.star_name(&c, a, orion), Some(name.as_str()));
        g.empires
            .get_mut(&a)
            .unwrap()
            .known_techs
            .remove("galactic_lore");
        g.empires.get_mut(&a).unwrap().explored_stars.insert(orion);
        assert_eq!(g.star_name(&c, a, orion), Some(name.as_str()));
        let other = EmpireId(1);
        let at = g
            .colonies
            .values()
            .find(|col| col.owner == other)
            .unwrap()
            .star_id;
        let e = g.empires.get_mut(&a).unwrap();
        e.explored_stars.remove(&at);
        e.surveys.retain(|_, s| s.planet.star_id != at);
        e.visible_empires.clear();
        assert_eq!(g.star_name(&c, a, at), None);
        assert_eq!(g.visible_star_banners(&c, a, &g.stars[&at]).count(), 0);
        g.empires.get_mut(&a).unwrap().visible_empires.insert(other);
        assert_eq!(g.star_name(&c, a, at), Some(g.stars[&at].name.as_str()));
        assert!(
            g.visible_star_banners(&c, a, &g.stars[&at])
                .any(|(owner, _)| owner == other)
        );
        assert!(!g.charted(a, at));
    }
    #[test]
    fn filtered_routes_and_stale_reports_never_resolve_an_unseen_ship() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = galaxy(&c);
        let a = g.player_empire();
        let b = EmpireId(1);
        let target = g.colonies.values().find(|v| v.owner == a).unwrap().star_id;
        let f = g
            .fleets
            .values()
            .find(|f| f.owner == b && f.ships.len() > 1)
            .unwrap()
            .id;
        let ships = g.fleets[&f].ships.clone();
        let pos = g.stars[&target].position;
        g.fleets.get_mut(&f).unwrap().location = FleetLocation::InTransit {
            origin: StarId(2),
            destination: target,
        };
        g.fleets.get_mut(&f).unwrap().position = [pos[0] + 7., pos[1]];
        g.ships
            .get_mut(&ships[0])
            .unwrap()
            .fitted
            .as_mut()
            .unwrap()
            .fit
            .specials
            .push("cloaking_device".into());
        let visible = g.detected_ships(&c, a, &g.fleets[&f]);
        assert!(!visible.contains(&ships[0]));
        assert!(!visible.is_empty());
        let mut ev = vec![];
        g.approach_warnings(&c, &mut ev);
        g.archive_reports(&c, &ev);
        let report = g.empires[&a].intel.reports.back().unwrap().clone();
        assert!(matches!(report.target,Destination::Approach(id,s) if id==f && s==target));
        assert!(g.actionable(&c, a, report.target));
        ev.clear();
        g.approach_warnings(&c, &mut ev);
        assert!(ev.is_empty());
        g.fleets.get_mut(&f).unwrap().returning = true;
        assert!(!g.actionable(&c, a, report.target));
        assert_eq!(g.known_route(&c, a, &g.fleets[&f]), None);
        let unknown = g
            .stars
            .keys()
            .copied()
            .find(|s| !g.supply_stars(a).contains(s))
            .unwrap();
        let foreign = g.fleets.get_mut(&f).unwrap();
        foreign.returning = false;
        foreign.location = FleetLocation::InTransit {
            origin: target,
            destination: unknown,
        };
        g.empires
            .get_mut(&a)
            .unwrap()
            .known_techs
            .insert("galactic_lore".into());
        assert_eq!(g.known_route(&c, a, &g.fleets[&f]), None);
        for s in ships {
            g.take_ship(s);
        }
        assert!(!g.actionable(&c, a, report.target));
        assert_eq!(g.empires[&a].intel.reports.back(), Some(&report));
    }
    #[test]
    fn original_scanner_steps_and_installed_station_bonus_use_rounded_distance() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = galaxy(&c);
        let a = g.player_empire();
        let f = g
            .fleets
            .values()
            .find(|v| v.owner == EmpireId(1))
            .unwrap()
            .id;
        for v in g.stars.values_mut() {
            v.position = [0., 0.];
        }
        for v in g.fleets.values_mut() {
            v.position = [0., 0.];
        }
        for col in g.colonies.values_mut().filter(|v| v.owner == a) {
            col.buildings.clear();
        }
        for e in g.empires.values_mut() {
            e.known_techs.retain(|t| {
                !matches!(
                    t.as_str(),
                    "tachyon_scanner" | "neutron_scanner" | "sensors"
                )
            });
        }
        for ship in g.ships.values_mut() {
            if let Some(fit) = &mut ship.fitted {
                fit.fit.specials.clear();
            }
        }
        for (tech, pc) in [
            (None, 2.),
            (Some("tachyon_scanner"), 4.),
            (Some("neutron_scanner"), 6.),
            (Some("sensors"), 9.),
        ] {
            if let Some(t) = tech {
                g.empires.get_mut(&a).unwrap().known_techs.insert(t.into());
            }
            g.fleets.get_mut(&f).unwrap().position = [pc * PARSECS_TO_WORLD, 0.];
            assert!(!g.detected_ships(&c, a, &g.fleets[&f]).is_empty());
            g.fleets.get_mut(&f).unwrap().position[0] += 1.;
            assert!(g.detected_ships(&c, a, &g.fleets[&f]).is_empty());
        }
        g.colonies
            .values_mut()
            .find(|v| v.owner == a)
            .unwrap()
            .buildings
            .insert("star_base".into());
        g.fleets.get_mut(&f).unwrap().position = [11. * PARSECS_TO_WORLD, 0.];
        assert!(!g.detected_ships(&c, a, &g.fleets[&f]).is_empty());
    }
    #[test]
    fn statistics_and_history_use_distinct_rosters_and_legacy_samples_start_here() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = galaxy(&c);
        let a = g.player_empire();
        let b = EmpireId(1);
        let d = EmpireId(2);
        {
            let e = g.empires.get_mut(&a).unwrap();
            e.visible_empires.clear();
            e.intel.past_contacts.clear();
            e.intel.past_contacts.insert(b);
        }
        assert_eq!(g.statistics_roster(&c, a), vec![a, b]);
        assert_eq!(g.history_roster(&c, a), vec![a]);
        g.empires.get_mut(&d).unwrap().eliminated = true;
        assert_eq!(g.statistics_roster(&c, a), vec![a, b, d]);
        assert_eq!(g.history_roster(&c, a), vec![a]);
        g.empires
            .get_mut(&a)
            .unwrap()
            .known_techs
            .insert("galactic_lore".into());
        assert_eq!(g.history_roster(&c, a), vec![a, b]);
        let mut value: serde_json::Value =
            serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
        value["save_version"] = 8.into();
        value["state"]["turn"] = 200.into();
        for e in value["state"]["empires"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            e.as_object_mut().unwrap().remove("intel");
        }
        let mut migrated = GameState::load_from_json(&value.to_string()).unwrap();
        assert!(migrated.empires[&a].intel.history.is_empty());
        migrated.record_history(&c);
        let samples = &migrated.empires[&a].intel.history;
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].turn, 200);
        assert_eq!(
            samples[0].values[0],
            u64::from(
                migrated
                    .colonies
                    .values()
                    .filter(|v| v.owner == a)
                    .map(Colony::population)
                    .sum::<u32>()
            )
        );
    }
}
