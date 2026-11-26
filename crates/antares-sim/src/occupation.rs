//! The victorious fleet gets one finite bombardment allowance and one landing decision.
use crate::*;
use serde::{Deserialize, Serialize};
mod bombardment;
pub(crate) use bombardment::SurfaceLoss;
mod governance;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Occupation {
    /// Facilities remain after the last resident is lost to purging or biological weapons.
    pub vacant: bool,
    pub marines: u32,
    pub armor: u32,
    training: [u8; 2],
    pub assimilation: u16,
    pub eradicate: bool,
}
impl Occupation {
    pub(crate) fn valid(&self) -> bool {
        self.assimilation < 240 && self.training.iter().all(|&n| n < 5)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbitOrder {
    Refrain,
    Bombard,
    DropAll,
    Halt,
    Invade,
    MindControl,
    Destroy,
    Continue,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandingReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<[GroundStats; 2]>,
    /// Samples at actual casualty boundaries for the optional landing playback.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exchanges: Vec<[[u32; 4]; 2]>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub transport_names: std::collections::BTreeMap<ShipId, String>,
    pub attackers: [u32; 4],
    pub defenders: [u32; 4],
    pub surviving_attackers: [u32; 4],
    pub surviving_defenders: [u32; 4],
    pub consumed: Vec<ShipId>,
    pub retained: Vec<ShipId>,
    pub spoils: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrbitalDecision {
    pub target: BattleTarget,
    pub name: String,
    pub colony: Option<ColonyId>,
    pub hits: u32,
    pub biological: u32,
    pub bombing: bool,
    pub lost_people: Vec<ResidentId>,
    pub lost_buildings: Vec<String>,
    pub lost_marines: u32,
    pub lost_armor: u32,
    pub result: Option<String>,
    pub landing: Option<LandingReport>,
}
impl OrbitalDecision {
    pub(crate) fn loss_alert(&self, game: &GameState) -> Option<OccupationAlert> {
        let old = self.target.defender;
        let planet = self.target.planet?;
        let owner = game.planets[&planet]
            .colony_id
            .and_then(|id| game.colonies.get(&id).map(|c| c.owner))
            .or_else(|| game.outposts.get(&planet).copied());
        (owner != Some(old)).then_some(OccupationAlert::ColonyLost(old))
    }

    pub(crate) fn valid(&self, g: &GameState) -> bool {
        (!self.bombing || self.hits > 0 || self.biological > 0)
            && self.target.planet.is_some()
            && (self.result.is_some()
                || !g.orbit_ships(self.target).is_empty()
                    && self.target.attacker == g.player_empire
                    && self.target.planet.is_some_and(|p| {
                        g.planets
                            .get(&p)
                            .is_some_and(|p| p.colony_id == self.colony)
                            && self.colony.map_or_else(
                                || g.outposts.get(&p) == Some(&self.target.defender),
                                |id| {
                                    g.colonies
                                        .get(&id)
                                        .is_some_and(|c| c.owner == self.target.defender)
                                },
                            )
                    }))
    }
    pub fn summary(&self, g: &GameState) -> String {
        let mut line = format!(
            "{} · {} · {} residents, {} marines, {} armor and {} structures lost to bombardment",
            self.name,
            self.result.as_deref().unwrap_or("Orbital decision"),
            self.lost_people.len(),
            self.lost_marines,
            self.lost_armor,
            self.lost_buildings.len()
        );
        if let Some(w) = g.conventional_winner() {
            line.push_str(&format!(" · {} wins by conquest", g.empires[&w].name));
        } else if g.empires[&self.target.defender].eliminated {
            line.push_str(&format!(
                " · {} eliminated",
                g.empires[&self.target.defender].name
            ));
        }
        line
    }
}
impl GameState {
    pub fn conventional_winner(&self) -> Option<EmpireId> {
        let mut alive = self.empires.values().filter(|e| !e.eliminated);
        let first = alive.next()?;
        (self.empires.len() > 1 && alive.next().is_none()).then_some(first.id)
    }
    fn orbit_ships(&self, t: BattleTarget) -> Vec<ShipId> {
        self.fleets
            .get(&t.fleet)
            .filter(|f| f.owner == t.attacker && f.location == FleetLocation::Orbiting(t.star))
            .map(|f| f.ships.clone())
            .unwrap_or_default()
    }
    pub fn landing_transports(&self, c: &ContentRegistry, t: BattleTarget) -> Vec<ShipId> {
        self.orbit_ships(t)
            .into_iter()
            .filter(|s| self.troops_aboard(c, *s) > 0)
            .collect()
    }
    pub fn troops_aboard(&self, c: &ContentRegistry, id: ShipId) -> u32 {
        self.ships
            .get(&id)
            .and_then(|s| c.hulls.get(&s.hull_id))
            .map_or(0, |h| u32::from(h.landing_troops))
    }
    pub fn empty_orbital_decision(&self, c: &ContentRegistry, o: &OrbitalDecision) -> bool {
        o.lost_people.is_empty()
            && o.lost_buildings.is_empty()
            && o.lost_marines == 0
            && o.lost_armor == 0
            && self.orbit_options(c, o) == [OrbitOrder::Refrain]
    }
    pub fn orbit_options(&self, c: &ContentRegistry, o: &OrbitalDecision) -> Vec<OrbitOrder> {
        use OrbitOrder::*;
        if o.result.is_some() {
            return vec![Continue];
        }
        if o.bombing {
            return vec![Bombard, DropAll, Halt];
        }
        let mut actions = vec![Refrain];
        if o.hits > 0 || o.biological > 0 {
            actions.extend([Bombard, DropAll]);
        }
        let t = o.target;
        if !self.landing_transports(c, t).is_empty() {
            actions.push(Invade);
        }
        let fits = self.orbit_ships(t);
        let mut cruiser = false;
        let mut converter = false;
        for id in fits {
            let s = &self.ships[&id];
            if let Some(f) = &s.fitted {
                cruiser |= c
                    .equipment
                    .classes
                    .iter()
                    .position(|h| h.id == f.fit.hull)
                    .is_some_and(|i| i >= 2);
                converter |= f.fit.banks.iter().enumerate().any(|(i, b)| {
                    b.weapon == "stellar_converter"
                        && b.count > s.battle_wear.banks.get(i).copied().unwrap_or(0)
                });
            }
        }
        if o.colony.is_some()
            && cruiser
            && self.empires[&t.attacker].race(c).trait_levels[25] == 1
            && self.empires[&t.defender].race(c).trait_levels[25] != 1
        {
            actions.push(MindControl);
        }
        if converter {
            actions.push(Destroy);
        }
        actions
    }
    pub(crate) fn monster_bombardment(
        &mut self,
        c: &ContentRegistry,
        t: BattleTarget,
        id: ColonyId,
    ) -> Result<OrbitalDecision, CommandError> {
        let (hits, biological) = self.bombardment_yield(c, t, Some(id))?;
        let mut outcome = OrbitalDecision {
            target: t,
            name: self.colonies[&id].name.clone(),
            colony: Some(id),
            hits,
            biological,
            bombing: false,
            lost_people: vec![],
            lost_buildings: vec![],
            lost_marines: 0,
            lost_armor: 0,
            result: None,
            landing: None,
        };
        while outcome.result.is_none() && (outcome.hits > 0 || outcome.biological > 0) {
            self.apply_bomb_hit(c, &mut outcome)?;
        }
        Ok(outcome)
    }
    pub(crate) fn open_orbit(
        &mut self,
        c: &ContentRegistry,
        r: &BattleReport,
    ) -> Result<Option<Box<OrbitalDecision>>, CommandError> {
        let t = r.target;
        if self.monster_target(t).is_some() {
            return Ok(None);
        }
        let Some(p) = t.planet else { return Ok(None) };
        if !r.attacker_won || self.orbit_ships(t).is_empty() {
            return Ok(None);
        }
        let col = self.planets[&p].colony_id;
        if !col.is_some_and(|id| self.colonies[&id].owner == t.defender)
            && self.outposts.get(&p) != Some(&t.defender)
        {
            return Ok(None);
        }
        if col.is_some_and(|id| self.colonies[&id].occupation.vacant) {
            return Ok(None);
        }
        let name = col.map_or_else(
            || format!("{} outpost", self.stars[&t.star].name),
            |id| self.colonies[&id].name.clone(),
        );
        let (hits, biological) = self.bombardment_yield(c, t, col)?;
        let mut o = OrbitalDecision {
            target: t,
            name,
            colony: col,
            hits,
            biological,
            bombing: false,
            lost_people: vec![],
            lost_buildings: vec![],
            lost_marines: 0,
            lost_armor: 0,
            result: None,
            landing: None,
        };
        let options = self.orbit_options(c, &o);
        if options == [OrbitOrder::Refrain] {
            return Ok(None);
        }
        if t.attacker != self.player_empire {
            let strength: u32 = self
                .landing_transports(c, t)
                .into_iter()
                .map(|ship| self.troops_aboard(c, ship))
                .sum();
            // Preserve a conquerable colony. With no landing force, or a larger
            // garrison, expend the available orbital fire before reconsidering.
            let garrison = col.map_or(0, |id| {
                self.colonies[&id].occupation.marines + 2 * self.colonies[&id].occupation.armor
            });
            if !options.contains(&OrbitOrder::MindControl)
                && options.contains(&OrbitOrder::Bombard)
                && (strength == 0 || strength < garrison)
            {
                self.orbit_order(c, &mut o, OrbitOrder::DropAll)?;
            }
            if o.result.is_some() {
                return Ok(Some(Box::new(o)));
            }
            let options = self.orbit_options(c, &o);
            let choice = [
                OrbitOrder::MindControl,
                OrbitOrder::Invade,
                OrbitOrder::Refrain,
            ]
            .into_iter()
            .find(|x| options.contains(x))
            .unwrap_or(OrbitOrder::Refrain);
            self.orbit_order(c, &mut o, choice)?;
        }
        Ok(Some(Box::new(o)))
    }
    pub(crate) fn orbit_order(
        &mut self,
        c: &ContentRegistry,
        o: &mut OrbitalDecision,
        order: OrbitOrder,
    ) -> Result<bool, CommandError> {
        use OrbitOrder::*;
        if !self.orbit_options(c, o).contains(&order) {
            return Err(CommandError::Order("That orbital order is unavailable"));
        }
        let t = o.target;
        let planet = t
            .planet
            .ok_or(CommandError::Order("No planet at this engagement"))?;
        match order {
            Continue => return Ok(true),
            Refrain => o.result = Some("Fleet refrained and holds orbit".into()),
            Halt => {
                o.bombing = false;
                o.hits = 0;
                o.biological = 0;
            }
            Bombard | DropAll => {
                o.bombing = true;
                loop {
                    self.apply_bomb_hit(c, o)?;
                    if o.result.is_some() || (o.hits == 0 && o.biological == 0) {
                        o.bombing = false;
                        break;
                    }
                    if order == Bombard {
                        break;
                    }
                }
            }
            Destroy => {
                if let Some(id) = o.colony {
                    self.destroy_settlement(id);
                }
                self.outposts.remove(&planet);
                self.planets.get_mut(&planet).unwrap().body = Body::AsteroidBelt;
                self.missions.retain(|_, t| *t != planet);
                o.result = Some("Stellar Converter destroyed the planet".into());
            }
            Invade | MindControl => {
                if let Some(id) = o.colony {
                    if order == MindControl {
                        self.transfer_colony(c, id, t.attacker)?;
                        o.result = Some("Mind control transferred the colony".into());
                    } else {
                        self.land(c, o, id)?;
                    }
                } else {
                    let ship = self.landing_transports(c, t)[0];
                    self.take_ship(ship);
                    self.outposts.insert(planet, t.attacker);
                    o.result = Some(format!("Transport #{} secured the outpost", ship.0));
                }
            }
        }
        self.credit_elimination(t.defender, t.attacker);
        self.refresh_blockades();
        Ok(false)
    }
    pub(crate) fn destroy_settlement(&mut self, id: ColonyId) {
        if let Some(col) = self.colonies.remove(&id) {
            self.planets.get_mut(&col.planet_id).unwrap().colony_id = None;
            self.redirect_settlers(id, col.owner);
        }
    }
    pub(crate) fn redirect_settlers(&mut self, id: ColonyId, old: EmpireId) {
        let fallback = self
            .colonies
            .values()
            .find(|c| c.owner == old && c.id != id && !c.outpost)
            .map(|c| c.id);
        self.settlers.retain_mut(|s| {
            if s.destination != id {
                return true;
            }
            let Some(to) = self
                .colonies
                .get(&s.source)
                .filter(|c| c.owner == s.owner && c.id != id)
                .map(|c| c.id)
                .or(fallback)
            else {
                return false;
            };
            s.destination = to;
            s.eta = s.eta.max(1);
            true
        });
    }
    pub(crate) fn check_elimination(&mut self, owner: EmpireId) {
        if self
            .colonies
            .values()
            .any(|c| c.owner == owner && !c.outpost)
        {
            return;
        }
        let empire = self.empires.get_mut(&owner).unwrap();
        empire.eliminated = true;
        empire.active_research = None;
        empire.research_progress = 0;
        empire.freight = 0;
        self.outposts.retain(|_, e| *e != owner);
        self.settlers.retain(|s| s.owner != owner);
        let ids: Vec<_> = self
            .ships
            .values()
            .filter(|s| s.owner == owner)
            .map(|s| s.id)
            .collect();
        for id in ids {
            self.take_ship(id);
        }
        let ghost: Vec<_> = self
            .colonies
            .values()
            .filter(|c| c.owner == owner)
            .map(|c| c.id)
            .collect();
        for id in ghost {
            self.destroy_settlement(id);
        }
    }
    fn land(
        &mut self,
        c: &ContentRegistry,
        o: &mut OrbitalDecision,
        id: ColonyId,
    ) -> Result<(), CommandError> {
        let t = o.target;
        let ships = self.landing_transports(c, t);
        let mut a = GroundForce {
            units: [
                0,
                ships
                    .iter()
                    .try_fold(0u32, |sum, id| sum.checked_add(self.troops_aboard(c, *id)))
                    .ok_or(CommandError::LimitReached)?,
                0,
                0,
            ],
            stats: GroundStats::new(c, &self.empires[&t.attacker], false),
        };
        a.stats.race += self.fleets[&t.fleet]
            .ships
            .iter()
            .map(|s| self.ground_officer(c, t.attacker, OfficerPost::Ship(*s)))
            .max()
            .unwrap_or(0);
        let mut d = self.defenders(c, id);
        let mut r = LandingReport {
            stats: Some([a.stats, d.stats]),
            exchanges: vec![],
            transport_names: ships
                .iter()
                .map(|&id| (id, self.ships[&id].name.clone()))
                .collect(),
            attackers: a.units,
            defenders: d.units,
            surviving_attackers: [0; 4],
            surviving_defenders: [0; 4],
            consumed: vec![],
            retained: vec![],
            spoils: vec![],
        };
        let total = |a: &GroundForce, d: &GroundForce| {
            a.units
                .iter()
                .chain(&d.units)
                .map(|n| u64::from(*n))
                .sum::<u64>()
        };
        let mut remaining = total(&a, &d);
        let step = remaining.div_ceil(12).max(1);
        observe_ground(&mut a, &mut d, &mut self.rng, |a, d| {
            let alive = total(a, d);
            if remaining - alive >= step {
                r.exchanges.push([a.units, d.units]);
                remaining = alive;
            }
        });
        r.surviving_attackers = a.units;
        r.surviving_defenders = d.units;
        if a.units[1] > 0 {
            self.transfer_colony(c, id, t.attacker)?;
            r.spoils = self.acquire_spoils(c, id, t.defender, t.attacker)?;
            let mut remaining = a.units[1] - 1;
            for ship in ships.into_iter().rev() {
                let cargo = self.troops_aboard(c, ship);
                if remaining >= cargo {
                    remaining -= cargo;
                    r.retained.push(ship);
                } else {
                    self.take_ship(ship);
                    r.consumed.push(ship);
                }
            }
            let cap = self.garrison_cap(c, id);
            self.colonies.get_mut(&id).unwrap().occupation.marines = (1 + remaining).min(cap);
            o.result = Some(format!(
                "{} captured the colony",
                self.empires[&t.attacker].name
            ));
        } else {
            for ship in ships {
                self.take_ship(ship);
                r.consumed.push(ship);
            }
            let troops = &mut self.colonies.get_mut(&id).unwrap().occupation;
            troops.armor = d.units[0];
            troops.marines = d.units[1];
            o.result = Some(format!(
                "{} repelled the landing",
                self.empires[&t.defender].name
            ));
        }
        o.landing = Some(r);
        Ok(())
    }
    fn defenders(&self, c: &ContentRegistry, id: ColonyId) -> GroundForce {
        let col = &self.colonies[&id];
        let loyal = col
            .residents
            .iter()
            .filter(|r| matches!(r.species, Species::Stock(_)) && !r.conquered)
            .count() as u32;
        GroundForce {
            units: [col.occupation.armor, col.occupation.marines, loyal / 5, 0],
            stats: {
                let mut s = GroundStats::new(c, &self.empires[&col.owner], true);
                s.race += self.ground_officer(c, col.owner, OfficerPost::System(col.star_id));
                s
            },
        }
    }
    pub(crate) fn garrison_cap(&self, c: &ContentRegistry, id: ColonyId) -> u32 {
        let col = &self.colonies[&id];
        let base = 5 * (1 + self.planets[&col.planet_id].size as u32);
        (base
            / if self.empires[&col.owner].race(c).warlord {
                1
            } else {
                2
            })
        .max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(c: &ContentRegistry) -> (GameState, OrbitalDecision) {
        let mut g = GameState::new_campaign(
            c,
            GalaxyConfig {
                seed: 6,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "bulrathi".into(),
            },
            Civilization::Advanced,
            ShipRules::Tactical,
        )
        .unwrap();
        let a = g.player_empire;
        let col = g.colonies.values().find(|col| col.owner != a).unwrap();
        let (defender, star, p) = (col.owner, col.star_id, col.planet_id);
        let fleet = g
            .fleets
            .values()
            .find(|f| f.owner == a && f.ships.iter().any(|id| g.ships[id].fitted.is_some()))
            .unwrap()
            .id;
        let f = g.fleets.get_mut(&fleet).unwrap();
        f.location = FleetLocation::Orbiting(star);
        f.position = g.stars[&star].position;
        g.add_ship(fleet, &c.hulls["transport"]).unwrap();
        let report = BattleReport {
            mutual_elimination: false,
            surface_losses: Default::default(),
            target: BattleTarget {
                fleet,
                attacker: a,
                defender,
                star,
                planet: Some(p),
            },
            attacker_won: true,
            rounds: 3,
            ships: vec![],
            lost_buildings: vec![],
        };
        let o = *g.open_orbit(c, &report).unwrap().unwrap();
        (g, o)
    }

    #[test]
    fn unequipped_visitors_skip_the_colony_decision() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, o) = fixture(&c);
        let fleet = g.fleets[&o.target.fleet].ships.clone();
        // A support hull without weapons or marines cannot issue an orbital order.
        g.add_ship(o.target.fleet, &c.hulls["colony_ship"]).unwrap();
        for id in fleet {
            g.take_ship(id);
        }
        let report = BattleReport {
            mutual_elimination: false,
            surface_losses: Default::default(),
            target: o.target,
            attacker_won: true,
            rounds: 0,
            ships: vec![],
            lost_buildings: vec![],
        };
        assert!(g.open_orbit(&c, &report).unwrap().is_none());
    }

    #[test]
    fn opposed_landing_loss_and_last_colony_cleanup() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, mut o) = fixture(&c);
        let id = o.colony.unwrap();
        let t = o.target;
        let transport = g.landing_transports(&c, t)[0];
        g.colonies.get_mut(&id).unwrap().occupation.armor = 80;
        let transport_name = g.ships[&transport].name.clone();
        let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let mut r = o.clone();
        g.orbit_order(&c, &mut o, OrbitOrder::Invade).unwrap();
        replay.orbit_order(&c, &mut r, OrbitOrder::Invade).unwrap();
        assert_eq!((g.clone(), o.clone()), (replay, r));
        assert_eq!(g.colonies[&id].owner, t.defender);
        assert!(!g.ships.contains_key(&transport));
        let result = o.landing.as_ref().unwrap();
        assert_eq!(result.attackers, [0, 4, 0, 0]);
        assert_eq!(result.surviving_attackers, [0; 4]);
        assert!(result.surviving_defenders[0] > 0);
        assert_eq!(result.consumed, [transport]);
        assert_eq!(
            result.transport_names.get(&transport),
            Some(&transport_name)
        );
        assert!(result.stats.is_some());
        let mut previous = [result.attackers, result.defenders];
        for sample in &result.exchanges {
            assert!(
                sample
                    .iter()
                    .flatten()
                    .zip(previous.iter().flatten())
                    .all(|(now, before)| now <= before)
            );
            assert_ne!(sample, &previous);
            previous = *sample;
        }

        let (mut g, mut o) = fixture(&c);
        let other: Vec<_> = g
            .colonies
            .values()
            .filter(|col| col.owner == t.defender && col.id != id)
            .map(|col| col.id)
            .collect();
        for col in other {
            g.destroy_settlement(col);
        }
        o.hits = 500;
        g.orbit_order(&c, &mut o, OrbitOrder::DropAll).unwrap();
        assert_eq!(g.conventional_winner(), Some(t.attacker));
        assert!(g.empires[&t.defender].eliminated);
        assert_eq!(
            g.credited_eliminations(t.attacker).collect::<Vec<_>>(),
            [(t.defender, Some(g.turn()))]
        );
        assert!(!g.colonies.contains_key(&id));
        assert!(g.ships.values().all(|s| s.owner != t.defender));
        assert!(g.outposts.values().all(|e| *e != t.defender));
        assert_eq!(g.orbit_options(&c, &o), [OrbitOrder::Continue]);
        assert_eq!(
            g,
            GameState::load_from_json(&g.save_to_json().unwrap()).unwrap()
        );
    }

    #[test]
    fn dictator_integrates_one_person_after_eight_turns_or_two_with_control_center() {
        let c = ContentRegistry::vanilla().unwrap();
        for (center, turns) in [(false, 8), (true, 2)] {
            let (mut g, o) = fixture(&c);
            let id = o.colony.unwrap();
            let a = o.target.attacker;
            let old = o.target.defender;
            g.transfer_colony(&c, id, a).unwrap();
            // An eliminated original empire cannot sponsor a revolt.
            g.empires.get_mut(&old).unwrap().eliminated = true;
            let col = g.colonies.get_mut(&id).unwrap();
            if center {
                col.buildings.insert("alien_control_center".into());
            }
            let occupied = col.residents.iter().filter(|r| r.conquered).count();
            assert!(occupied > 0);
            let mut events = vec![];
            for n in 1..=turns {
                g.advance_occupation(&c, &mut events).unwrap();
                assert_eq!(
                    g.colonies[&id]
                        .residents
                        .iter()
                        .filter(|r| r.conquered)
                        .count(),
                    occupied - usize::from(n == turns)
                );
            }
            assert!(
                g.colonies[&id]
                    .residents
                    .iter()
                    .any(|r| r.origin == Some(old) && !r.conquered && r.allegiance == a)
            );
            g.empires.get_mut(&a).unwrap().race_id = "human".into();
            assert!(g.set_eradication(&c, a, id, true).is_err());
        }
    }

    #[test]
    fn mind_control_and_converter_require_surviving_hardware_and_preserve_final_result() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, mut o) = fixture(&c);
        let t = o.target;
        let id = o.colony.unwrap();
        let ship = g
            .orbit_ships(t)
            .into_iter()
            .find(|id| g.ships[id].fitted.is_some())
            .unwrap();
        assert!(!g.orbit_options(&c, &o).contains(&OrbitOrder::MindControl));
        g.empires.get_mut(&t.attacker).unwrap().race_id = "elerian".into();
        assert!(g.orbit_options(&c, &o).contains(&OrbitOrder::MindControl));
        let mut resistant = g.clone();
        resistant.empires.get_mut(&t.defender).unwrap().race_id = "elerian".into();
        assert!(
            !resistant
                .orbit_options(&c, &o)
                .contains(&OrbitOrder::MindControl)
        );
        let weapon = c
            .equipment
            .weapons
            .iter()
            .find(|w| w.id == "stellar_converter")
            .unwrap();
        let s = g.ships.get_mut(&ship).unwrap();
        s.fitted.as_mut().unwrap().fit.banks = vec![WeaponBank::standard(weapon, 1)];
        s.battle_wear.banks = vec![1];
        assert!(!g.orbit_options(&c, &o).contains(&OrbitOrder::Destroy));
        g.ships.get_mut(&ship).unwrap().battle_wear.banks[0] = 0;
        let mut destroyed = g.clone();
        destroyed
            .orbit_order(&c, &mut o.clone(), OrbitOrder::Destroy)
            .unwrap();
        assert_eq!(
            destroyed.planets[&t.planet.unwrap()].body,
            Body::AsteroidBelt
        );
        assert!(!destroyed.colonies.contains_key(&id));
        let others: Vec<_> = g
            .colonies
            .values()
            .filter(|col| col.owner == t.defender && col.id != id)
            .map(|col| col.id)
            .collect();
        for other in others {
            g.destroy_settlement(other);
        }
        let before = g.colonies[&id].residents.clone();
        let carried = g.landing_transports(&c, t);
        g.orbit_order(&c, &mut o, OrbitOrder::MindControl).unwrap();
        assert_eq!(g.conventional_winner(), Some(t.attacker));
        assert_eq!(g.landing_transports(&c, t), carried);
        for (old, new) in before.iter().zip(&g.colonies[&id].residents) {
            assert_eq!((old.id, &old.species), (new.id, &new.species));
            assert_eq!(new.origin, Some(t.defender));
            assert_eq!(new.allegiance, t.attacker);
            assert!(!new.conquered);
        }
    }

    #[test]
    fn eradication_rebellion_and_species_allegiance_follow_the_colony() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, o) = fixture(&c);
        let id = o.colony.unwrap();
        let t = o.target;
        g.transfer_colony(&c, id, t.attacker).unwrap();
        let people = g.colonies[&id].residents.len();
        g.set_eradication(&c, t.attacker, id, true).unwrap();
        g.advance_occupation(&c, &mut vec![]).unwrap();
        assert_eq!(g.colonies[&id].residents.len(), people - 1);
        let mut rebel = None;
        for seed in 0..1000 {
            let mut replay = g.clone();
            replay.rng = SimRng::new(seed);
            replay.colonies.get_mut(&id).unwrap().occupation.marines = 0;
            let mut events = vec![];
            replay.rebellion(&c, id, &mut events).unwrap();
            if replay.colonies[&id].owner == t.defender {
                rebel = Some(replay);
                break;
            }
        }
        let rebel = rebel.expect("unopposed conquered citizens can restore their original empire");
        assert!((1..=4).contains(&rebel.colonies[&id].occupation.marines));
        assert!(
            rebel.colonies[&id]
                .residents
                .iter()
                .all(|r| !r.conquered && r.allegiance == t.defender)
        );
    }

    #[test]
    fn last_purge_preserves_facilities_and_incoming_settlers_can_repopulate() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, o) = fixture(&c);
        let id = o.colony.unwrap();
        let a = o.target.attacker;
        g.transfer_colony(&c, id, a).unwrap();
        let col = g.colonies.get_mut(&id).unwrap();
        col.residents.truncate(1);
        col.buildings.insert("hydroponic_farm".into());
        g.set_eradication(&c, a, id, true).unwrap();
        g.advance_occupation(&c, &mut vec![]).unwrap();
        let col = &g.colonies[&id];
        assert!(col.occupation.vacant && col.residents.is_empty());
        assert!(col.buildings.contains("hydroponic_farm"));
        assert!(!g.forecast(&c, a).unwrap().colonies.contains_key(&id));
        assert_eq!(
            GameState::load_from_json(&g.save_to_json().unwrap()).unwrap(),
            g
        );
        let source = g
            .colonies
            .values()
            .find(|col| col.id != id && col.owner == a && col.population() > 1)
            .unwrap()
            .id;
        let resident = g
            .colonies
            .get_mut(&source)
            .unwrap()
            .residents
            .pop()
            .unwrap();
        g.land_settler(
            &c,
            Settler {
                source,
                destination: id,
                owner: a,
                resident,
                eta: 1,
            },
            &mut vec![],
        )
        .unwrap();
        assert!(!g.colonies[&id].occupation.vacant);
        assert_eq!(g.colonies[&id].population(), 1);
    }

    #[test]
    fn bombardment_modes_use_separate_rounds_and_per_hit_planetary_shields() {
        let c = ContentRegistry::vanilla().unwrap();
        let (mut g, o) = fixture(&c);
        let t = o.target;
        let ids = g.orbit_ships(t);
        let mut fitted = false;
        for id in ids {
            let s = g.ships.get_mut(&id).unwrap();
            let Some(f) = &mut s.fitted else { continue };
            f.fit.banks.clear();
            f.fit.specials.clear();
            s.battle_wear.banks.clear();
            if !fitted {
                fitted = true;
                f.fit.banks.push(WeaponBank {
                    weapon: "nuclear_missile".into(),
                    count: 10,
                    ammunition: 2,
                    modifications: 0,
                    arc: FiringArc::All,
                });
            }
        }
        let id = o.colony.unwrap();
        g.colonies.get_mut(&id).unwrap().buildings.clear();
        // Each 8-point missile fires twice in Tactical (160/100), three times in Quick (240/40).
        assert_eq!(g.bombardment_yield(&c, t, Some(id)).unwrap(), (1, 0));
        g.empires.get_mut(&t.attacker).unwrap().ship_rules = ShipRules::Strategic;
        assert_eq!(g.bombardment_yield(&c, t, Some(id)).unwrap(), (6, 0));
        g.colonies
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert("barrier_shield".into());
        assert_eq!(g.bombardment_yield(&c, t, Some(id)).unwrap(), (0, 0));
    }
}
