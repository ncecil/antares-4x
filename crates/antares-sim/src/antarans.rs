//! The Antaran reserves finance physical raids and replace destroyed home defenders.
//! Stock includes deployed raiders until their destruction, capture or return.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const CLASSES: usize = 5;
#[derive(Debug, Deserialize)]
pub(crate) struct AntaranRules {
    designs: [String; CLASSES],
    costs: [u32; CLASSES],
    offense: [u32; CLASSES],
    defense: [u32; CLASSES],
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntaranState {
    pub offensive_budget: u32,
    pub defensive_budget: u32,
    pub offense: [u32; CLASSES],
    pub defense: [u32; CLASSES],
    pub counter: u32,
    pub last_launch: Option<u32>,
    pub victor: Option<EmpireId>,
    pub raids: BTreeMap<EmpireId, AntaranRaid>,
    pub expedition: Option<ExpeditionDefense>,
    exhausted: [bool; 3],
    discounted: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntaranRaid {
    pub victim: EmpireId,
    pub launched: u32,
    pub ships: BTreeMap<ShipId, usize>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionDefense {
    pub defender: EmpireId,
    pub fleet: FleetId,
    pub ships: BTreeMap<ShipId, usize>,
    pub fortress: ShipId,
}
impl AntaranState {
    fn prices(&self, r: &AntaranRules) -> [u32; CLASSES] {
        r.costs.map(|p| {
            if self.discounted {
                (p * 9 / 10).max(1)
            } else {
                p
            }
        })
    }
    fn build(
        &mut self,
        r: &AntaranRules,
        age: u32,
        advanced: bool,
        difficulty: Difficulty,
        offense: bool,
    ) {
        let multiplier = match difficulty {
            Difficulty::Hard => 150,
            Difficulty::Impossible => 200,
            _ => 100,
        };
        let hard = multiplier > 100;
        let small_until = if hard { 12500 / multiplier } else { 100 };
        let medium_until = if hard { 20000 / multiplier } else { 199 };
        loop {
            let prices = self.prices(r);
            let (budget, stock, caps) = if offense {
                (&mut self.offensive_budget, &mut self.offense, &r.offense)
            } else {
                (&mut self.defensive_budget, &mut self.defense, &r.defense)
            };
            let Some(i) = (usize::from(advanced)..CLASSES).find(|&i| {
                !(i == 0 && age > small_until
                    || i == 1 && age > medium_until
                    || offense && self.exhausted.get(i) == Some(&true))
                    && prices[i] > 0
                    && prices[i] <= *budget
                    && stock[i] < caps[i]
            }) else {
                break;
            };
            stock[i] += 1;
            *budget -= prices[i];
            if i < 3 && stock[i] == r.offense[i] {
                self.exhausted[i] = true;
            }
            if i == 4 && hard {
                self.discounted = true;
            }
        }
    }
    fn available(&self) -> [u32; CLASSES] {
        let mut n = self.offense;
        for raid in self.raids.values() {
            for &i in raid.ships.values() {
                n[i] = n[i].saturating_sub(1);
            }
        }
        n
    }
}
impl GameState {
    pub fn antarans(&self) -> &AntaranState {
        &self.antarans
    }
    fn raid_target(&mut self, c: &ContentRegistry) -> Option<(EmpireId, StarId)> {
        let mut candidates = self
            .empires
            .values()
            .filter(|e| !e.eliminated)
            .filter_map(|e| {
                let pop = self
                    .colonies
                    .values()
                    .filter(|col| col.owner == e.id)
                    .map(|col| i64::from(col.population()))
                    .sum::<i64>();
                if pop == 0 {
                    return None;
                }
                let mut weight = if e.is_human {
                    match self.difficulty {
                        Difficulty::Tutor => pop / 10,
                        Difficulty::Easy => pop / 5,
                        Difficulty::Hard => pop + pop / 2,
                        Difficulty::Impossible => pop * 3,
                        _ => pop,
                    }
                } else {
                    pop
                };
                if e.race(c).trait_levels[26] > 0 {
                    weight /= 3;
                }
                Some((e.id, pop, weight))
            })
            .collect::<Vec<_>>();
        let &(weakest, minimum, _) = candidates.iter().min_by_key(|(id, p, _)| (*p, *id))?;
        if candidates.len() > 1 {
            candidates.retain(|(id, _, _)| *id != weakest);
        }
        for (_, _, w) in &mut candidates {
            *w = i64::from(w.abs_diff(minimum).wrapping_pow(2) as u16);
        }
        let mut sum: i64 = candidates.iter().map(|x| x.2).sum();
        while sum >= 512 {
            for x in &mut candidates {
                x.2 /= 2;
            }
            sum = candidates.iter().map(|x| x.2).sum();
        }
        let mut draw = if sum > 0 {
            self.rng.index(sum as usize) as i64 + 1
        } else {
            0
        };
        let owner = candidates
            .iter()
            .find(|x| {
                draw -= x.2;
                draw <= 0
            })?
            .0;
        let mut stars: Vec<_> = self
            .stars
            .keys()
            .copied()
            .filter(|star| {
                self.colonies
                    .values()
                    .any(|col| col.owner == owner && col.star_id == *star)
            })
            .collect();
        for _ in 0..stars.len() / 2 {
            let a = self.rng.index(stars.len());
            let b = self.rng.index(stars.len());
            stars.swap(a, b);
        }
        let mut target = None;
        for (i, star) in stars.into_iter().enumerate() {
            if self.rng.index(i + 1) == 0 {
                target = Some(star);
            }
        }
        Some((owner, target?))
    }
    pub(crate) fn antaran_turn(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        if !self.galaxy_events.options.antaran_attacks || self.antarans.victor.is_some() {
            return Ok(());
        }
        let delay = match self.civilization {
            Civilization::PreWarp => 200,
            Civilization::Average => 100,
            Civilization::Advanced => 0,
        };
        let age = self.turn.saturating_sub(1 + delay);
        let r = &c.antarans;
        if age > 0 && age.is_multiple_of(25) {
            let bonus = match self.difficulty {
                Difficulty::Hard => 150,
                Difficulty::Impossible => 200,
                _ => 100,
            };
            let earned = (age / 25 * bonus).div_ceil(100);
            self.antarans.offensive_budget = self.antarans.offensive_budget.saturating_add(earned);
            let full = self
                .antarans
                .defense
                .iter()
                .zip(r.defense)
                .all(|(&n, cap)| n >= cap);
            let b = if full {
                &mut self.antarans.offensive_budget
            } else {
                &mut self.antarans.defensive_budget
            };
            *b = b.saturating_add(earned);
        }
        for offensive in [true, false] {
            self.antarans.build(
                r,
                age,
                self.civilization == Civilization::Advanced,
                self.difficulty,
                offensive,
            );
        }
        let prices = self.antarans.prices(r);
        let strength = |n: [u32; CLASSES]| {
            n.into_iter()
                .zip(prices)
                .map(|(a, b)| u64::from(a) * u64::from(b))
                .sum::<u64>()
        };
        let offense = strength(self.antarans.offense);
        if 4 * offense
            < offense
                + strength(self.antarans.defense)
                + u64::from(self.antarans.offensive_budget)
                + u64::from(self.antarans.defensive_budget)
        {
            return Ok(());
        }
        let available = self.antarans.available();
        if available.iter().any(|&n| n > 0) {
            self.antarans.counter = self.antarans.counter.saturating_add(1);
        }
        if self.antarans.counter == 0 || self.rng.index(200) as u32 > self.antarans.counter {
            return Ok(());
        }
        self.antarans.counter = 0;
        let Some((victim, star)) = self.raid_target(c) else {
            return Ok(());
        };
        let hulls: Vec<_> = (0..CLASSES)
            .rev()
            .flat_map(|i| std::iter::repeat_n(i, available[i] as usize))
            .take(6)
            .collect();
        if hulls.is_empty() {
            return Ok(());
        }
        let (owner, ships) = self.antaran_fleet(c, star, &hulls, true)?;
        let f = &self.monsters.forces[&owner];
        let message = format!(
            "Antaran incursion approaching {} · {} ship(s), ETA {} turn(s). Reinforce the system before arrival.",
            self.stars[&star].name,
            ships.len(),
            f.eta
        );
        self.antarans.raids.insert(
            owner,
            AntaranRaid {
                victim,
                ships,
                launched: self.turn,
            },
        );
        let returning = self.antarans.last_launch.replace(self.turn).is_some();
        // Presentation uses a copy of the random state so it cannot alter the raid.
        let mut presentation = self.rng;
        let scene = if presentation.index(10) < 4 {
            NewsScene::RaidRoom {
                returning,
                variant: presentation.index(4) as u8,
            }
        } else {
            NewsScene::RaidMovie
        };
        self.broadcast(Some(victim), Some(star), message, Some(scene), events);
        Ok(())
    }
    fn antaran_fleet(
        &mut self,
        c: &ContentRegistry,
        star: StarId,
        hulls: &[usize],
        raid: bool,
    ) -> Result<(EmpireId, BTreeMap<ShipId, usize>), CommandError> {
        let first = *hulls
            .first()
            .ok_or(CommandError::Order("The Antaran fleet has no defenders"))?;
        let designs = &c.antarans.designs;
        let steps = if raid {
            self.rng.index(5) as u32 + 2
        } else {
            0
        };
        self.spawn_monster(c, &designs[first], star, raid, steps)?;
        let owner = *self.monsters.forces.keys().next_back().unwrap();
        let mut force = self.monsters.forces.remove(&owner).unwrap();
        force.kind = if raid {
            "antaran_raid"
        } else {
            "antares_defense"
        }
        .into();
        force.name = if raid {
            "Antaran raiders"
        } else {
            "Antares home defense"
        }
        .into();
        let fleet = force.fleet.id;
        self.fleets.insert(fleet, force.fleet);
        let first_id = self.fleets[&fleet].ships[0];
        self.ships.append(&mut force.ships);
        let mut rows = BTreeMap::new();
        for (n, &class) in hulls.iter().enumerate() {
            let rule = c
                .encounter_designs
                .get(&designs[class])
                .ok_or_else(|| missing("Antaran design", &designs[class]))?;
            let mut fit = rule.fit(c, raid)?;
            let difficulty = self.difficulty as usize;
            let jammer = match (class, difficulty) {
                (0, 3..) | (1, 3) | (2, 2) | (3, 1) | (4, 0) => Some("ecm_jammer"),
                (1, 4) | (2, 3) | (3, 2) | (4, 1) => Some("multi_wave_ecm_jammer"),
                (2, 4) | (3, 3..) | (4, 2..) => Some("wide_area_jammer"),
                _ => None,
            };
            if let Some(j) = jammer {
                fit.fit.specials.push(j.into());
                fit.quote.missile_defense += match j {
                    "ecm_jammer" => 70,
                    "multi_wave_ecm_jammer" => 100,
                    _ => 130,
                };
            }
            let id = if n == 0 {
                first_id
            } else {
                self.add_ship(fleet, &c.hulls[&fit.fit.hull])?
            };
            let s = self.ships.get_mut(&id).unwrap();
            s.encounter_picture = Some(class);
            s.name = fit.fit.name.clone();
            s.crew_experience = 500;
            s.recorded_price = fit.original_price;
            s.fitted = Some(fit);
            rows.insert(id, class);
        }
        force.fleet = self.fleets.remove(&fleet).unwrap();
        for id in &force.fleet.ships {
            force.ships.insert(*id, self.ships.remove(id).unwrap());
        }
        self.monsters.forces.insert(owner, force);
        Ok((owner, rows))
    }
    pub(crate) fn raid_return(&mut self, owner: EmpireId, report: Option<&BattleReport>) {
        if let Some(raid) = self.antarans.raids.remove(&owner) {
            for (id, class) in raid.ships {
                if report.is_some_and(|r| {
                    r.ships.iter().any(|s| {
                        s.id == id
                            && (s.fate == ShipFate::Destroyed || s.captured_from == Some(owner))
                    })
                }) {
                    self.antarans.offense[class] = self.antarans.offense[class].saturating_sub(1);
                }
            }
            let force = self.monsters.forces.get_mut(&owner).unwrap();
            force.ships.clear();
            force.fleet.ships.clear();
        }
    }
}

impl GameState {
    pub fn is_antares(&self, t: BattleTarget) -> bool {
        self.monsters
            .forces
            .get(&t.defender)
            .is_some_and(|f| f.kind == "antares_defense")
    }
    pub fn battle_system(&self, t: BattleTarget) -> &str {
        if self.is_antares(t) {
            "Antares"
        } else {
            &self.stars[&t.star].name
        }
    }
    pub fn encounter_picture(&self, ship: &Ship) -> Option<usize> {
        if let Some(picture) = ship.encounter_picture {
            return Some(picture);
        }
        let maker = ship.builder.unwrap_or(ship.owner);
        let force = self.monsters.forces.get(&maker)?;
        Some(force.picture)
    }
    pub fn portal_departure(
        &self,
        owner: EmpireId,
        fleet: FleetId,
    ) -> Result<StarId, CommandError> {
        if !self.galaxy_events.options.antaran_attacks {
            return Err(CommandError::Order(
                "Antaran Attacks was disabled when this campaign began",
            ));
        }
        if self.antarans.victor.is_some() {
            return Err(CommandError::Order("Antares has fallen"));
        }
        let f = self
            .fleets
            .get(&fleet)
            .ok_or(CommandError::Order("Choose a fleet"))?;
        if f.owner != owner {
            return Err(CommandError::NotOwner);
        }
        let FleetLocation::Orbiting(star) = f.location else {
            return Err(CommandError::Order(
                "A fleet must be in orbit to enter the portal",
            ));
        };
        if !self.colonies.values().any(|c| {
            c.owner == owner && c.star_id == star && c.buildings.contains("dimensional_portal")
        }) {
            return Err(CommandError::Order(
                "Research and build a Dimensional Portal in this system first",
            ));
        }
        if !f.ships.iter().any(|id| self.ships[id].fitted.is_some()) {
            return Err(CommandError::Order("Select a fleet with a warship"));
        }
        Ok(star)
    }
    pub(crate) fn launch_portal(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        fleet: FleetId,
        include_local_warships: bool,
    ) -> Result<BattleTarget, CommandError> {
        let star = self.portal_departure(owner, fleet)?;
        if include_local_warships {
            let escorts: Vec<_> = self
                .fleets
                .values()
                .filter(|f| {
                    f.owner == owner && f.id != fleet && f.location == FleetLocation::Orbiting(star)
                })
                .map(|f| f.id)
                .collect();
            for id in escorts {
                let mut group = Vec::new();
                self.fleets.get_mut(&id).unwrap().ships.retain(|s| {
                    if self.ships[s].fitted.is_some() && !self.missions.contains_key(s) {
                        group.push(*s);
                        false
                    } else {
                        true
                    }
                });
                if self.fleets[&id].ships.is_empty() {
                    self.fleets.remove(&id);
                }
                self.fleets.get_mut(&fleet).unwrap().ships.extend(group);
            }
        }
        self.antarans.defense[4] = self.antarans.defense[4].max(1);
        let hulls: Vec<_> = self
            .antarans
            .defense
            .iter()
            .enumerate()
            .flat_map(|(i, &n)| std::iter::repeat_n(i, n as usize))
            .collect();
        let (defender, ships) = self.antaran_fleet(c, star, &hulls, false)?;
        let force = self.monsters.forces.get_mut(&defender).unwrap();
        let fid = force.fleet.id;
        self.fleets.insert(fid, force.fleet.clone());
        let rule = c
            .encounter_designs
            .get("antares_fortress")
            .ok_or_else(|| missing("encounter", "antares_fortress"))?;
        let fit = rule.fit(c, false)?;
        let id = self.add_ship(fid, &c.hulls[&fit.fit.hull])?;
        let mut ship = self.ships.remove(&id).unwrap();
        ship.encounter_picture = Some(5);
        ship.name = fit.fit.name.clone();
        ship.crew_experience = 500;
        ship.fitted = Some(fit);
        ship.battle_wear.crew = rule.crew;
        let force = self.monsters.forces.get_mut(&defender).unwrap();
        force.ships.insert(id, ship);
        force.fleet = self.fleets.remove(&fid).unwrap();
        self.antarans.expedition = Some(ExpeditionDefense {
            defender,
            fleet,
            ships,
            fortress: id,
        });
        Ok(BattleTarget {
            fleet,
            star,
            attacker: owner,
            defender,
            planet: None,
        })
    }
    pub(crate) fn close_expedition(&mut self) {
        if let Some(e) = self.antarans.expedition.take() {
            let f = self.monsters.forces.get_mut(&e.defender).unwrap();
            f.fleet.ships.clear();
            f.ships.clear();
        }
    }
    pub(crate) fn expedition_return(
        &mut self,
        report: &BattleReport,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let e = self.antarans.expedition.as_ref().unwrap().clone();
        for s in &report.ships {
            if s.fate == ShipFate::Destroyed
                && let Some(&i) = e.ships.get(&s.id)
            {
                self.antarans.defense[i] = self.antarans.defense[i].saturating_sub(1);
                if self.antarans.offense[i] > 0 {
                    self.antarans.offense[i] -= 1;
                    self.antarans.defense[i] += 1;
                }
            }
            if (s.id == e.fortress || e.ships.contains_key(&s.id)) && self.ships.contains_key(&s.id)
            {
                self.take_ship(s.id);
            }
        }
        let owner = report.target.attacker;
        let mut portal = None;
        let mut count = 0;
        for &star in self.stars.keys().rev() {
            if self.colonies.values().any(|c| {
                c.owner == owner && c.star_id == star && c.buildings.contains("dimensional_portal")
            }) {
                count += 1;
                if self.rng.index(count) == 0 {
                    portal = Some(star);
                }
            }
        }
        if let Some(star) = portal {
            let fleets: std::collections::BTreeSet<_> = report
                .ships
                .iter()
                .filter(|s| s.owner == owner)
                .filter_map(|s| self.fleet_of(s.id).map(|f| f.id))
                .collect();
            for id in fleets {
                let f = self.fleets.get_mut(&id).unwrap();
                f.location = FleetLocation::Orbiting(star);
                f.position = self.stars[&star].position;
                f.returning = false;
            }
        }
        let result = if report.attacker_won {
            self.antarans.victor = Some(owner);
            "Antares has fallen. Your expedition defeated the Antaran home defense."
        } else {
            "Antares held. Surviving expedition ships returned through a Dimensional Portal."
        };
        self.close_expedition();
        self.broadcast(
            Some(owner),
            Some(report.target.star),
            result.into(),
            report.attacker_won.then(|| {
                self.bulletin(
                    140,
                    Some(owner),
                    Some(report.target.star),
                    Default::default(),
                )
            }),
            events,
        );
        Ok(())
    }
}

impl GameState {
    pub(crate) fn validate_antarans(&self) -> Result<(), SaveError> {
        let bad = || SaveError::InvalidState("Invalid Antaran reserves or expedition".into());
        if self
            .antarans
            .victor
            .is_some_and(|a| !self.empires.contains_key(&a))
            || self
                .antarans
                .defense
                .iter()
                .chain(&self.antarans.offense)
                .any(|&n| n > u16::MAX as u32)
        {
            return Err(bad());
        }
        for (owner, r) in &self.antarans.raids {
            let f = self.monsters.forces.get(owner).ok_or_else(bad)?;
            if f.kind != "antaran_raid"
                || !f.roaming
                || r.launched > self.turn
                || !self.empires.contains_key(&r.victim)
                || r.ships.is_empty()
                || r.ships.len() > 6
                || r.ships
                    .iter()
                    .any(|(s, &size)| size >= CLASSES || s.0 >= self.next_ship_id)
                || !f.fleet.ships.iter().all(|s| r.ships.contains_key(s))
            {
                return Err(bad());
            }
        }
        if let Some(e) = &self.antarans.expedition {
            let f = self.monsters.forces.get(&e.defender).ok_or_else(bad)?;
            if f.kind != "antares_defense"
                || f.roaming
                || e.ships.is_empty()
                || e.ships.contains_key(&e.fortress)
                || e.fleet.0 >= self.next_fleet_id
                || e.fortress.0 >= self.next_ship_id
                || e.ships
                    .iter()
                    .any(|(s, &n)| s.0 >= self.next_ship_id || n >= CLASSES)
                || !f
                    .fleet
                    .ships
                    .iter()
                    .all(|s| *s == e.fortress || e.ships.contains_key(s))
            {
                return Err(bad());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(c: &ContentRegistry, enabled: bool) -> GameState {
        GameState::new_campaign_with_options(
            c,
            GalaxyConfig {
                seed: 2,
                size_id: "small".into(),
                empire_count: 1,
                player_race_id: "silicoid".into(),
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions {
                random_events: false,
                antaran_attacks: enabled,
            },
        )
        .unwrap()
    }
    #[test]
    fn budgets_respect_delay_and_shared_class_limits() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, true);
        g.civilization = Civilization::Average;
        let mut events = vec![];
        for turn in [26, 51, 76, 101, 125] {
            g.turn = turn;
            g.antaran_turn(&c, &mut events).unwrap();
        }
        assert_eq!(g.antarans, AntaranState::default());
        g.turn = 126;
        g.antaran_turn(&c, &mut events).unwrap();
        assert_eq!(
            (g.antarans.offensive_budget, g.antarans.defensive_budget),
            (1, 1)
        );
        let mut reserves = AntaranState {
            defensive_budget: 36,
            ..Default::default()
        };
        reserves.build(&c.antarans, 150, true, Difficulty::Average, false);
        assert_eq!(reserves.defense, [0, 0, 3, 0, 0]);
        reserves.offensive_budget = 75;
        reserves.build(&c.antarans, 230, true, Difficulty::Hard, true);
        assert_eq!(reserves.offense, [0, 0, 0, 2, 0]);
        assert_eq!(reserves.offensive_budget, 15);
    }
    #[test]
    fn withdrawing_and_destroyed_raid_ships_have_different_stock_effects() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, true);
        let a = g.player_empire;
        let star = g.colonies.values().next().unwrap().star_id;
        let (owner, ships) = g.antaran_fleet(&c, star, &[1, 1, 0], true).unwrap();
        let ids: Vec<_> = ships.keys().copied().collect();
        let f = &g.monsters.forces[&owner];
        let t = BattleTarget {
            attacker: owner,
            defender: a,
            fleet: f.fleet.id,
            star,
            planet: None,
        };
        g.antarans.offense = [1, 2, 0, 0, 0];
        g.antarans.raids.insert(
            owner,
            AntaranRaid {
                victim: a,
                ships,
                launched: g.turn,
            },
        );
        assert_eq!(g.antarans.available(), [0; 5]);
        let report = BattleReport {
            mutual_elimination: false,
            surface_losses: Default::default(),
            target: t,
            attacker_won: false,
            rounds: 2,
            ships: ids
                .iter()
                .enumerate()
                .map(|(i, &id)| ShipOutcome {
                    hull_id: None,
                    id,
                    name: String::new(),
                    owner: if i == 1 { a } else { owner },
                    captured_from: (i == 1).then_some(owner),
                    fate: if i == 0 {
                        ShipFate::Destroyed
                    } else {
                        ShipFate::Holding
                    },
                    structure_damage: 0,
                    armor_damage: 0,
                })
                .collect(),
            lost_buildings: vec![],
        };
        g.raid_return(owner, Some(&report));
        assert_eq!(g.antarans.available(), [1, 0, 0, 0, 0]);
        assert!(g.antarans.raids.is_empty());
    }
    #[test]
    fn portal_requires_installation_and_raids_and_preserves_tactical_continuation() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, false);
        let a = g.player_empire;
        let fleet = g.fleets.values().find(|f| f.owner == a).unwrap().id;
        let cmd = PlayerCommand::LaunchPortal {
            fleet,
            include_local_warships: false,
        };
        assert!(g.apply_command(&c, a, cmd.clone()).is_err());
        g.galaxy_events.options.antaran_attacks = true;
        assert!(g.apply_command(&c, a, cmd.clone()).is_err());
        let FleetLocation::Orbiting(star) = g.fleets[&fleet].location else {
            unreachable!()
        };
        g.colonies
            .values_mut()
            .find(|col| col.star_id == star)
            .unwrap()
            .buildings
            .insert("dimensional_portal".into());
        g.apply_command(&c, a, cmd).unwrap();
        let Some(Encounter::Targets(ts)) = g.encounter() else {
            panic!("Missing portal target")
        };
        let t = ts[0];
        g.apply_command(
            &c,
            a,
            PlayerCommand::DecideBattle {
                target: t,
                engage: true,
            },
        )
        .unwrap();
        let Some(Encounter::Tactical(b)) = g.encounter() else {
            panic!("Missing Antares battle")
        };
        let planet = b.antares_planet.unwrap();
        assert!(!b.open_cell(planet));
        assert!(!b.nebula);
        let d = g.antarans.expedition.as_ref().unwrap();
        let fortress = b
            .ships
            .iter()
            .find(|s| s.ship.ship_id() == Some(d.fortress))
            .unwrap();
        assert_eq!(
            (
                fortress.speed,
                fortress.crew,
                fortress.structure_max,
                fortress.armor_max
            ),
            (0, 80, 3600, 3600)
        );
        assert_eq!(fortress.banks.len(), 4);
        let titan = b
            .ships
            .iter()
            .find(|s| s.owner == t.defender && s.speed > 0)
            .unwrap();
        assert!(
            titan
                .banks
                .iter()
                .any(|w| w.fit.weapon == "black_hole_generator")
        );
        assert!(
            titan
                .banks
                .iter()
                .any(|w| w.fit.weapon == "spatial_compressor")
        );
        let mut reload = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for cmd in [
            PlayerCommand::Tactical(TacticalCommand::Finish),
            PlayerCommand::AcknowledgeBattle,
        ] {
            assert_eq!(
                g.apply_command(&c, a, cmd.clone()).unwrap(),
                reload.apply_command(&c, a, cmd).unwrap()
            );
        }
        assert_eq!(g, reload);
        assert!(g.antarans.expedition.is_none());
    }
}
