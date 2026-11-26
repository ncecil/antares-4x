//! Non-government combatants have stable identities but never participate in budgets,
//! Council elections or ordinary diplomacy. Combat uses their actual saved equipment.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize)]
pub(crate) struct EncounterDesign {
    pub id: String,
    name: String,
    hulls: [String; 2],
    structure: [i32; 2],
    speed: [i32; 2],
    armor: String,
    drive: String,
    computer: String,
    shield: String,
    price: i32,
    plating: Option<i32>,
    pub(crate) crew: Option<u16>,
    picture: [usize; 2],
    specials: Vec<String>,
    stationary: Vec<WeaponBank>,
    roaming: Vec<WeaponBank>,
}
impl EncounterDesign {
    pub(crate) fn fit(
        &self,
        c: &ContentRegistry,
        roaming: bool,
    ) -> Result<FittedShip, CommandError> {
        let eq = &c.equipment;
        let i = usize::from(roaming);
        let h = eq
            .classes
            .iter()
            .find(|h| h.id == self.hulls[i])
            .ok_or_else(|| missing("encounter hull", &self.hulls[i]))?;
        let armor = eq
            .armor
            .iter()
            .find(|a| a.tech == self.armor)
            .ok_or_else(|| missing("armor", &self.armor))?;
        let shield = eq
            .shields
            .iter()
            .find(|a| a.tech == self.shield)
            .ok_or_else(|| missing("shield", &self.shield))?;
        let computer = eq
            .computers
            .iter()
            .find(|a| a.tech == self.computer)
            .ok_or_else(|| missing("computer", &self.computer))?;
        let drive = eq
            .drives
            .iter()
            .find(|a| a.tech == self.drive)
            .ok_or_else(|| missing("drive", &self.drive))?;
        let banks = if roaming {
            &self.roaming
        } else {
            &self.stationary
        };
        let has = |id: &str| self.specials.iter().any(|s| s == id);
        let speed = self.speed[i];
        Ok(FittedShip {
            origin: None,
            original_price: self.price,
            fit: Blueprint {
                picture_variant: 0,
                name: self.name.clone(),
                hull: h.id.clone(),
                shield: Some(self.shield.clone()),
                computer: Some(self.computer.clone()),
                specials: self.specials.clone(),
                banks: banks.clone(),
            },
            quote: ShipQuote {
                price: self.price,
                site_adjustment: 0,
                capacity: h.space,
                used: h.space,
                range: FuelRange::Unlimited,
                warp: drive.warp,
                combat_speed: speed,
                attack: computer.value + 50 * i32::from(has("battle_scanner")),
                defense: 5 * speed + 50 * i32::from(has("inertial_stabilizer")),
                missile_defense: 100 * i32::from(has("multi_wave_ecm_jammer"))
                    + 25 * i32::from(has("inertial_stabilizer")),
                structure: if self.structure[i] > 0 {
                    self.structure[i]
                } else {
                    h.structure * (100 + armor.protection) / 100
                },
                plating: self
                    .plating
                    .unwrap_or(h.armor * (100 + armor.protection) / 100),
                absorption: shield.value,
                drive: self.drive.clone(),
                armor: self.armor.clone(),
                shield: self.shield.clone(),
                computer: self.computer.clone(),
                fuel: "none".into(),
            },
        })
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MonsterForces {
    pub orion: Option<StarId>,
    pub victor: Option<EmpireId>,
    pub forces: BTreeMap<EmpireId, MonsterForce>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterForce {
    pub kind: String,
    pub picture: usize,
    pub name: String,
    pub fleet: Fleet,
    pub ships: BTreeMap<ShipId, Ship>,
    pub star: StarId,
    pub roaming: bool,
    pub eta: u32,
    #[serde(default)]
    pub age: u32,
}
impl MonsterForce {
    pub(crate) fn stationary_guard(&self) -> bool {
        !self.roaming && !matches!(self.kind.as_str(), "antaran_raid" | "antares_defense")
    }
}

impl GameState {
    pub(crate) fn validate_monsters(&self) -> Result<(), SaveError> {
        let mut fleets: BTreeSet<_> = self.fleets.keys().copied().collect();
        let mut ships: BTreeSet<_> = self.ships.keys().copied().collect();
        if self
            .monsters
            .orion
            .is_some_and(|s| !self.stars.contains_key(&s))
            || self
                .monsters
                .victor
                .is_some_and(|a| self.monsters.orion.is_none() || !self.empires.contains_key(&a))
        {
            return Err(SaveError::InvalidState(
                "Invalid Orion system or victor".into(),
            ));
        }
        for (&owner, force) in &self.monsters.forces {
            let fleet = &force.fleet;
            if owner.0 >= self.next_empire_id
                || self.empires.contains_key(&owner)
                || !self.stars.contains_key(&force.star)
                || force.kind.is_empty()
                || fleet.owner != owner
                || fleet.id.0 >= self.next_fleet_id
                || !fleets.insert(fleet.id)
                || fleet.location != FleetLocation::Orbiting(force.star)
                || force.ships.len() != fleet.ships.len()
                || fleet.ships.iter().any(|id| {
                    !ships.insert(*id)
                        || id.0 >= self.next_ship_id
                        || force
                            .ships
                            .get(id)
                            .is_none_or(|s| s.owner != owner || s.id != *id || s.fitted.is_none())
                })
            {
                return Err(SaveError::InvalidState(format!(
                    "Invalid encounter fleet for {owner:?}"
                )));
            }
        }
        Ok(())
    }

    pub fn monsters(&self) -> &MonsterForces {
        &self.monsters
    }
    pub fn guarded_by(&self, star: StarId) -> Option<&MonsterForce> {
        self.monsters.forces.values().find(|f| {
            f.star == star
                && !f.ships.is_empty()
                && f.eta == 0
                && !matches!(f.kind.as_str(), "antares_defense" | "antaran_raid")
        })
    }
    pub fn orion_score(&self, owner: EmpireId) -> u32 {
        100 * u32::from(self.monsters.victor == Some(owner))
    }
    pub fn combatant_name(&self, owner: EmpireId) -> &str {
        self.empires
            .get(&owner)
            .map(|e| e.name.as_str())
            .or_else(|| self.monsters.forces.get(&owner).map(|f| f.name.as_str()))
            .unwrap_or("Unknown")
    }
    pub fn combat_ship(&self, id: ShipId) -> Option<&Ship> {
        self.ships
            .get(&id)
            .or_else(|| self.monsters.forces.values().find_map(|f| f.ships.get(&id)))
    }
    pub fn combat_fleet(&self, id: FleetId) -> Option<&Fleet> {
        self.fleets.get(&id).or_else(|| {
            self.monsters
                .forces
                .values()
                .find(|f| f.fleet.id == id)
                .map(|f| &f.fleet)
        })
    }
    pub(crate) fn spawn_monster(
        &mut self,
        c: &ContentRegistry,
        kind: &str,
        star: StarId,
        roaming: bool,
        eta: u32,
    ) -> Result<(), CommandError> {
        let rule = c
            .encounter_designs
            .get(kind)
            .ok_or_else(|| missing("encounter design", kind))?;
        let fit = rule.fit(c, roaming)?;
        let owner = EmpireId(crate::galaxy::next_id(&mut self.next_empire_id)?);
        let fleet_id = self.orbiting_fleet(owner, star)?;
        let id = self.add_ship(fleet_id, &c.hulls[&fit.fit.hull])?;
        let mut s = self.ships.remove(&id).unwrap();
        s.name = rule.name.clone();
        s.recorded_price = fit.original_price;
        s.fitted = Some(fit);
        let mut fleet = self.fleets.remove(&fleet_id).unwrap();
        let mut eta = eta;
        if roaming && eta > 0 {
            let end = self.stars[&star].position;
            let mut pos = end;
            for (axis, limit) in [self.galaxy_width, self.galaxy_height]
                .into_iter()
                .enumerate()
            {
                let margin = crate::galaxy::MARGIN;
                let clearance = (eta as f32 + 0.33) * PARSECS_TO_WORLD;
                let negative = pos[axis] - clearance >= margin;
                let positive = pos[axis] + clearance <= limit - margin;
                let dir = match (negative, positive) {
                    (true, true) => {
                        if self.galaxy_events.draw(2) == 1 {
                            -1.
                        } else {
                            1.
                        }
                    }
                    (true, false) => -1.,
                    (false, true) => 1.,
                    (false, false) => 0.,
                };
                let mut offset = PARSECS_TO_WORLD;
                for _ in 1..eta {
                    offset += self.galaxy_events.draw(PARSECS_TO_WORLD as usize) as f32;
                }
                pos[axis] = (pos[axis] + dir * offset).clamp(margin, limit - margin);
            }
            fleet.position = pos;
            eta = (distance(pos, end) / PARSECS_TO_WORLD).ceil().max(1.) as u32;
        }
        self.monsters.forces.insert(
            owner,
            MonsterForce {
                kind: kind.into(),
                picture: rule.picture[usize::from(roaming)],
                name: rule.name.clone(),
                fleet,
                ships: BTreeMap::from([(id, s)]),
                star,
                roaming,
                eta,
                age: 0,
            },
        );
        Ok(())
    }
    pub(crate) fn reserve_orion(
        &mut self,
        homes: &[StarId],
        seed: u64,
    ) -> Result<(Vec<StarId>, SimRng), GalaxyError> {
        let mut rng = SimRng::new(seed ^ 0x4f72696f6e);
        let mut excluded: BTreeSet<_> = self.colonies.values().map(|c| c.star_id).collect();
        for home in homes {
            if let Some(s) = self
                .stars
                .values()
                .filter(|s| s.id != *home)
                .min_by(|a, b| {
                    distance(self.stars[home].position, a.position)
                        .total_cmp(&distance(self.stars[home].position, b.position))
                })
            {
                excluded.insert(s.id);
            }
        }
        let center = [self.galaxy_width * 0.5, self.galaxy_height * 0.5];
        let pool: Vec<_> = self
            .stars
            .keys()
            .copied()
            .filter(|s| !excluded.contains(s))
            .collect();
        if pool.is_empty() {
            return Err(GalaxyError::NoOrionSite {
                stars: self.stars.len(),
                empires: homes.len(),
            });
        }
        let mut near = vec![];
        for radius in 4..8 {
            near = pool
                .iter()
                .copied()
                .filter(|s| {
                    distance(center, self.stars[s].position) < radius as f32 * PARSECS_TO_WORLD
                })
                .collect();
            if near.len() >= 4 {
                break;
            }
        }
        let choices = if near.len() > 1 { &near } else { &pool };
        let star = choices[rng.index(choices.len())];
        self.monsters.orion = Some(star);
        Ok((pool, rng))
    }
    pub(crate) fn populate_monsters(
        &mut self,
        c: &ContentRegistry,
        mut pool: Vec<StarId>,
        mut rng: SimRng,
    ) -> Result<(), CommandError> {
        let star = self
            .monsters
            .orion
            .ok_or(CommandError::Order("Orion placement missing"))?;
        let settled: BTreeSet<_> = self.colonies.values().map(|col| col.star_id).collect();
        pool.retain(|s| !settled.contains(s));
        let system = self.stars.get_mut(&star).unwrap();
        system.name = "Orion".into();
        let orbit = 2 + rng.index(3) as u8;
        let existing = system
            .planets
            .iter()
            .find(|p| self.planets[p].orbit == orbit)
            .copied();
        for id in &system.planets {
            let p = self.planets.get_mut(id).unwrap();
            p.body = Body::AsteroidBelt;
            p.special = Special::None;
        }
        let planet = if let Some(id) = existing {
            id
        } else {
            let id = PlanetId(crate::galaxy::next_id(&mut self.next_planet_id)?);
            system.planets.push(id);
            id
        };
        self.planets.insert(
            planet,
            Planet {
                id: planet,
                star_id: star,
                orbit,
                climate: PlanetClimate::Gaia,
                size: PlanetSize::Huge,
                richness: MineralRichness::UltraRich,
                variant: 0,
                gravity: Gravity::Normal,
                body: Body::Planet,
                special: Special::Orion,
                soil_enriched: false,
                terraform_count: 0,
                colony_id: None,
            },
        );
        if let Some(Discovery::Stranded(id)) = self.galaxy_events.discoveries.remove(&star) {
            self.officers.people.get_mut(&id).unwrap().service = Service::Free;
        }
        if let Some(exit) = self.galaxy_events.wormholes.remove(&star) {
            self.galaxy_events.wormholes.remove(&exit);
        }
        self.spawn_monster(c, "guardian", star, false, 0)?;
        pool.retain(|s| *s != star && !self.stars[s].planets.is_empty());
        let chance = match self.difficulty {
            Difficulty::Hard => 8,
            Difficulty::Impossible => 12,
            _ => 5,
        };
        let wanted = (0..self.stars.len())
            .filter(|_| rng.index(100) < chance)
            .count();
        let kinds = [
            "space_amoeba",
            "space_crystal",
            "space_dragon",
            "space_eel",
            "space_hydra",
        ];
        let mut placed = vec![];
        for _ in 0..wanted.min(pool.len()) {
            let spacing = (self.galaxy_width.hypot(self.galaxy_height))
                / ((2 * placed.len().max(1)) as f32).sqrt();
            let Some(i) = (0..251).map(|_| rng.index(pool.len())).find(|&i| {
                placed.iter().all(|s| {
                    distance(self.stars[s].position, self.stars[&pool[i]].position) >= spacing
                })
            }) else {
                break;
            };
            let star = pool.swap_remove(i);
            placed.push(star);
            let kind = kinds[rng.index(kinds.len())];
            self.spawn_monster(c, kind, star, false, 0)?;
            let ps = &self.stars[&star].planets;
            let p = self.planets.get_mut(&ps[rng.index(ps.len())]).unwrap();
            let was_planet = p.body == Body::Planet;
            p.body = Body::Planet;
            let lower = if matches!(kind, "space_amoeba" | "space_dragon") {
                2
            } else {
                3
            };
            p.size = PlanetSize::ALL[(p.size as usize).max(lower + rng.index(5 - lower))];
            p.richness = MineralRichness::ALL[(p.richness as usize).max(3 + rng.index(2))];
            if !matches!(kind, "space_amoeba" | "space_eel") {
                p.climate = PlanetClimate::ALL[(p.climate as usize).max(8 + rng.index(2))];
            } else if !was_planet {
                p.climate = PlanetClimate::ALL[rng.index(10)];
            }
        }
        Ok(())
    }
}

impl GameState {
    pub(crate) fn monster_target(&self, t: BattleTarget) -> Option<EmpireId> {
        [t.attacker, t.defender]
            .into_iter()
            .find(|id| self.monsters.forces.contains_key(id))
    }
    pub(crate) fn incoming_monster_targets(&self, fleet: FleetId) -> Vec<BattleTarget> {
        let Some(f) = self.monsters.forces.values().find(|f| {
            f.fleet.id == fleet
                && f.roaming
                && f.kind != "space_eel"
                && f.eta == 0
                && !f.ships.is_empty()
        }) else {
            return vec![];
        };
        self.colonies
            .values()
            .filter(|c| {
                c.star_id == f.star
                    && self
                        .antarans
                        .raids
                        .get(&f.fleet.owner)
                        .is_none_or(|r| r.victim == c.owner)
            })
            .map(|c| BattleTarget {
                fleet,
                attacker: f.fleet.owner,
                defender: c.owner,
                star: f.star,
                planet: Some(c.planet_id),
            })
            .collect()
    }
    // Only the combat operation sees the physical non-government roster. The turn's
    // ordinary economy, foreign office and empire-elimination rules never see it.
    pub(crate) fn with_combat_roster<R>(
        &mut self,
        t: BattleTarget,
        run: impl FnOnce(&mut Self) -> Result<R, CommandError>,
    ) -> Result<R, CommandError> {
        let Some(id) = self.monster_target(t) else {
            return run(self);
        };
        let f = self.monsters.forces.get_mut(&id).unwrap();
        let actor = Empire {
            id,
            name: f.name.clone(),
            ruler_name: None,
            race_id: self.empires[&self.player_empire].race_id.clone(),
            custom_race: None,
            evolved_traits: Some([0; 31]),
            color_rgb: [160, 160, 160],
            ship_rules: self.empires[&self.player_empire].ship_rules,
            is_human: false,
            eliminated: false,
            treasury: 0,
            freight: 0,
            tax_percent: 0,
            research_seed: 0,
            research_progress: 0,
            active_research: None,
            research_fields: Some(Default::default()),
            known_techs: Default::default(),
            hyper_levels: Default::default(),
            explored_stars: Default::default(),
            visible_empires: Default::default(),
            intel: Default::default(),
            library: Default::default(),
            surveys: Default::default(),
            government_plan: None,
            last_income: 0,
        };
        self.empires.insert(id, actor);
        self.ships.append(&mut f.ships);
        self.fleets.insert(f.fleet.id, f.fleet.clone());
        let result = run(self);
        self.empires.remove(&id);
        let f = self.monsters.forces.get_mut(&id).unwrap();
        if let Some(fleet) = self.fleets.remove(&f.fleet.id) {
            f.fleet = fleet;
            for &s in &f.fleet.ships {
                if let Some(ship) = self.ships.remove(&s) {
                    f.ships.insert(s, ship);
                }
            }
        } else {
            f.fleet.ships.clear();
        }
        result
    }
    pub(crate) fn monster_route(&mut self, owner: EmpireId, star: StarId) {
        let end = self.stars[&star].position;
        let f = self.monsters.forces.get_mut(&owner).unwrap();
        f.eta = (distance(f.fleet.position, end) / PARSECS_TO_WORLD)
            .ceil()
            .max(1.) as u32;
        f.star = star;
        f.fleet.location = FleetLocation::Orbiting(star);
    }

    fn monster_destination(&mut self, c: &ContentRegistry, owner: EmpireId) -> Option<StarId> {
        let from = self.monsters.forces[&owner].star;
        let reserved: BTreeSet<_> = self
            .monsters
            .forces
            .values()
            .filter(|f| f.roaming && f.eta > 0 && !f.ships.is_empty())
            .map(|f| f.star)
            .collect();
        let mut sites = BTreeMap::<StarId, (bool, bool, u32, u32)>::new();
        for empire in self.empires.values().filter(|e| !e.eliminated) {
            let lucky = empire.race(c).trait_levels[26] > 0;
            let weight: u32 = self
                .ships
                .values()
                .filter(|s| s.owner == empire.id)
                .filter_map(|s| c.equipment.classes.iter().position(|h| h.id == s.hull_id))
                .map(|i| i as u32 + 1)
                .sum();
            let rating = empire.treasury.max(0).cast_unsigned().isqrt().isqrt()
                + weight
                + empire
                    .research_fields
                    .as_ref()
                    .map_or(0, |f| f.len() as u32 / 4)
                + 4 * self
                    .colonies
                    .values()
                    .filter(|p| p.owner == empire.id && p.population() >= 10)
                    .count() as u32;
            for world in self.colonies.values().filter(|p| {
                p.owner == empire.id && p.star_id != from && !reserved.contains(&p.star_id)
            }) {
                let group = sites.entry(world.star_id).or_default();
                if lucky {
                    group.0 = true;
                    group.3 = group.3.max(rating);
                } else {
                    group.1 = true;
                    group.2 = group.2.max(rating);
                }
            }
        }
        let mut choices: Vec<_> = sites
            .into_iter()
            .filter_map(|(s, (lucky, ordinary, r1, r2))| {
                let d = (distance(self.stars[&from].position, self.stars[&s].position)
                    / PARSECS_TO_WORLD)
                    .ceil() as u32;
                (1..15).contains(&d).then_some((
                    i32::from(lucky) - i32::from(ordinary),
                    d / 8,
                    std::cmp::Reverse(r1),
                    std::cmp::Reverse(r2),
                    d,
                    s,
                ))
            })
            .collect();
        choices.sort();
        let mut selected = None;
        for (i, choice) in choices.iter().take(7).enumerate() {
            if self.galaxy_events.draw(i + 1) == 1 {
                selected = Some(choice.5);
            }
        }
        selected
    }

    fn depart_monster(&mut self, c: &ContentRegistry, owner: EmpireId) {
        if let Some(star) = self.monster_destination(c, owner) {
            self.monster_route(owner, star);
        } else {
            let f = self.monsters.forces.get_mut(&owner).unwrap();
            f.ships.clear();
            f.fleet.ships.clear();
            let kind = f.kind.clone();
            if !self
                .monsters
                .forces
                .values()
                .any(|f| f.roaming && f.kind == kind && !f.ships.is_empty())
            {
                self.galaxy_events.active.remove(&kind);
            }
        }
    }
    pub(crate) fn monsters_advance(&mut self, c: &ContentRegistry) -> Result<(), CommandError> {
        let mut vacant = vec![];
        let mut brood = vec![];
        for (&owner, f) in &mut self.monsters.forces {
            if !f.roaming
                || f.ships.is_empty()
                || self
                    .antarans
                    .raids
                    .get(&owner)
                    .is_some_and(|r| r.launched == self.turn)
            {
                continue;
            }
            if f.eta > 0 {
                let end = self.stars[&f.star].position;
                let fraction = 1. / f.eta as f32;
                for (i, value) in end.into_iter().enumerate() {
                    f.fleet.position[i] += (value - f.fleet.position[i]) * fraction;
                }
                f.eta -= 1;
                if f.eta == 0 {
                    f.fleet.position = end;
                }
            }
            if f.eta != 0 {
                continue;
            }
            if f.kind == "space_eel" {
                f.age += 1;
                if f.age == 30 {
                    f.age = 0;
                    brood.push(owner);
                }
            } else if !self.colonies.values().any(|col| {
                col.star_id == f.star
                    && self
                        .antarans
                        .raids
                        .get(&owner)
                        .is_none_or(|r| r.victim == col.owner)
            }) {
                vacant.push(owner);
            }
        }
        for owner in vacant {
            if self.antarans.raids.contains_key(&owner) {
                self.raid_return(owner, None);
            } else {
                self.depart_monster(c, owner);
            }
        }
        for parent in brood {
            if self
                .monsters
                .forces
                .values()
                .filter(|f| f.kind == "space_eel" && f.roaming && !f.ships.is_empty())
                .count()
                >= 4
            {
                break;
            }
            if let Some(target) = self.monster_destination(c, parent) {
                self.spawn_monster(c, "space_eel", self.monsters.forces[&parent].star, true, 0)?;
                let owner = *self.monsters.forces.keys().next_back().unwrap();
                self.monster_route(owner, target);
            }
        }
        Ok(())
    }
    pub(crate) fn monster_aftermath(
        &mut self,
        c: &ContentRegistry,
        r: &BattleReport,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let Some(owner) = self.monster_target(r.target) else {
            return Ok(());
        };
        if self
            .antarans
            .expedition
            .as_ref()
            .is_some_and(|e| e.defender == owner)
        {
            return self.expedition_return(r, events);
        }
        let t = r.target;
        let victor = if r.attacker_won {
            t.attacker
        } else {
            t.defender
        };
        let f = &self.monsters.forces[&owner];
        let kind = f.kind.clone();
        let roaming = f.roaming;
        if victor != owner && f.ships.is_empty() {
            if kind == "guardian" && self.monsters.victor.is_none() {
                self.monsters.victor = Some(victor);
                self.orion_reward(c, victor, t.star, events)?;
            }
            if !roaming && self.guarded_by(t.star).is_none() {
                self.discover_site(c, victor, t.star, events)?;
                self.search_artifacts(c, victor, t.star, events);
            }
        } else if f.roaming && t.attacker == owner && r.attacker_won {
            if let Some(col) = t.planet.and_then(|p| self.planets[&p].colony_id) {
                let victim = self.colonies[&col].owner;
                let report = self.with_combat_roster(t, |g| g.monster_bombardment(c, t, col))?;
                if victim == self.player_empire
                    && kind == "space_amoeba"
                    && self.colonies.contains_key(&col)
                    && (!report.lost_people.is_empty()
                        || !report.lost_buildings.is_empty()
                        || report.lost_marines + report.lost_armor > 0)
                {
                    self.planets.get_mut(&t.planet.unwrap()).unwrap().climate =
                        PlanetClimate::Toxic;
                }
                let lost = report.summary(self);
                self.check_elimination(victim);
                self.dated_news(
                    Some(victim),
                    Some(t.star),
                    format!(
                        "{} attacked {} · {lost}",
                        self.monsters.forces[&owner].name, self.stars[&t.star].name
                    ),
                    events,
                );
            }
            if !self.antarans.raids.contains_key(&owner) {
                self.depart_monster(c, owner);
            }
        }
        if self.antarans.raids.contains_key(&owner) {
            self.raid_return(owner, Some(r));
        }
        if roaming && self.monsters.forces[&owner].ships.is_empty() {
            self.galaxy_events.active.remove(&kind);
        }
        Ok(())
    }
    fn orion_reward(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        star: StarId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let rule = c
            .encounter_designs
            .get("avenger")
            .ok_or_else(|| missing("encounter design", "avenger"))?;
        let fit = rule.fit(c, false)?;
        let f = if let Some(f) = self
            .fleets
            .values()
            .find(|f| f.owner == a && f.location == FleetLocation::Orbiting(star))
        {
            f.id
        } else {
            self.orbiting_fleet(a, star)?
        };
        let ship = self.add_ship(f, &c.hulls[&fit.fit.hull])?;
        let s = self.ships.get_mut(&ship).unwrap();
        s.name = rule.name.clone();
        s.recorded_price = fit.original_price;
        s.fitted = Some(fit);
        let loknar = LeaderId(65);
        let mut grants = vec![];
        let occupied = self
            .officers
            .people
            .values()
            .filter(|o| {
                o.owner == Some(a)
                    && o.profession == Profession::Captain
                    && (o.service.hired() || matches!(o.service, Service::Waiting(_)))
            })
            .count();
        let joined = occupied < c.officers.slots[Profession::Captain as usize]
            && self.officers.people.contains_key(&loknar)
            && self.rescue_officer(c, a, loknar);
        if !joined && let Some(o) = self.officers.people.get_mut(&loknar) {
            o.owner = None;
            o.service = Service::Lost;
        }
        if joined {
            let o = self.officers.people.get_mut(&loknar).unwrap();
            o.service = Service::Posted {
                post: OfficerPost::Ship(ship),
                eta: 0,
            };
            for app in o.gifts.clone() {
                if let Some(t) = c
                    .techs
                    .values()
                    .find(|t| t.application == Some(u16::from(app)))
                    && self.empires[&a].receives_outside(c, t)
                {
                    self.grant_application(c, a, &t.id)?;
                    grants.push(t.name.clone());
                }
            }
        }
        if let Some(t) = c.techs.get("death_ray")
            && self.empires[&a].receives_outside(c, t)
        {
            self.grant_application(c, a, &t.id)?;
            grants.push(t.name.clone());
        }
        let mut pool: Vec<_> = c
            .fields
            .values()
            .filter(|f| f.original == 74)
            .flat_map(|f| f.grants.iter())
            .filter_map(|id| c.techs.get(id))
            .filter(|t| self.empires[&a].receives_outside(c, t))
            .collect();
        pool.sort_by_key(|t| t.application);
        for _ in 0..3.min(pool.len()) {
            let t = pool.swap_remove(self.rng.index(pool.len()));
            self.grant_application(c, a, &t.id)?;
            grants.push(t.name.clone());
        }
        let officer = if joined {
            "Loknar took command"
        } else {
            "Captain roster full"
        };
        self.broadcast(
            Some(a),
            Some(star),
            format!(
                "Guardian defeated · 100 score points earned. Avenger #{} joined. {officer}. Technologies gained: {}",
                ship.0,
                if grants.is_empty() {
                    "none".into()
                } else {
                    grants.join(", ")
                }
            ),
            Some(self.bulletin(136,Some(a),Some(star),Default::default())),
            events,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orion_reservation_respects_homes_sizes_options_and_historical_maps() {
        let mut c = ContentRegistry::vanilla().unwrap();
        c.sizes.get_mut("small").unwrap().max_empires = 24;
        let game = |count, era| {
            GameState::new_campaign_with_options(
                &c,
                GalaxyConfig {
                    size_id: "small".into(),
                    seed: 8,
                    empire_count: count,
                    player_race_id: "human".into(),
                },
                era,
                ShipRules::Strategic,
                Difficulty::Average,
                CampaignOptions {
                    random_events: false,
                    antaran_attacks: false,
                },
            )
        };
        assert!(matches!(
            game(24, Civilization::Average),
            Err(GalaxyError::NoOrionSite {
                stars: 24,
                empires: 24
            })
        ));
        for era in [Civilization::Average, Civilization::Advanced] {
            let g = game(6, era).unwrap();
            let o = g.monsters.orion.unwrap();
            assert!(g.colonies.values().all(|c| c.star_id != o));
            assert_eq!(g.guarded_by(o).unwrap().kind, "guardian");
            let mut old: serde_json::Value =
                serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
            old["save_version"] = 12.into();
            old["state"].as_object_mut().unwrap().remove("monsters");
            let loaded = GameState::load_from_json(&old.to_string()).unwrap();
            assert!(loaded.monsters.orion.is_none());
            assert_eq!(g.stars, loaded.stars);
            assert_eq!(g.planets, loaded.planets);
        }
    }
    #[test]
    fn known_orion_grants_and_full_captain_roster_pay_once() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                size_id: "small".into(),
                seed: 2,
                empire_count: 1,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let a = g.player_empire;
        let star = g.monsters.orion.unwrap();
        let owner = g.guarded_by(star).unwrap().fleet.owner;
        let other_fleet = *g.fleets.keys().next_back().unwrap();
        let other = g.fleets.get_mut(&other_fleet).unwrap();
        other.location = FleetLocation::Orbiting(star);
        other.position = g.stars[&star].position;
        assert_eq!(g.battle_targets(other_fleet)[0].defender, owner);
        let unrelated = g
            .monsters
            .forces
            .iter()
            .filter(|(id, _)| **id != owner)
            .map(|(&k, v)| (k, v.clone()))
            .collect::<BTreeMap<_, _>>();
        let fleet = *g.fleets.keys().next().unwrap();
        for key in &c.fields["xenon_technology"].grants {
            let tech = &c.techs[key];
            if key != "particle_beam" && g.empires[&a].receives_outside(&c, tech) {
                g.grant_application(&c, a, key).unwrap();
            }
        }
        let captains: Vec<_> = g
            .officers
            .people
            .values()
            .filter(|o| o.profession == Profession::Captain && o.id != LeaderId(65))
            .take(c.officers.slots[Profession::Captain as usize])
            .map(|o| o.id)
            .collect();
        for captain in captains {
            assert!(g.rescue_officer(&c, a, captain));
        }
        let f = g.monsters.forces.get_mut(&owner).unwrap();
        f.fleet.ships.clear();
        f.ships.clear();
        let report = BattleReport {
            mutual_elimination: false,
            surface_losses: Default::default(),
            target: BattleTarget {
                fleet,
                attacker: a,
                star,
                defender: owner,
                planet: None,
            },
            attacker_won: true,
            rounds: 2,
            ships: vec![],
            lost_buildings: vec![],
        };
        g.monster_aftermath(&c, &report, &mut vec![]).unwrap();
        assert_eq!(g.orion_score(a), 100);
        assert!(g.battle_targets(other_fleet).is_empty());
        assert_eq!(g.monsters.victor, Some(a));
        assert!(g.empires[&a].known_techs.contains("particle_beam"));
        assert_ne!(g.officers.people[&LeaderId(65)].owner, Some(a));
        let avenger = g.ships.values().find(|s| s.name == "Avenger").unwrap();
        assert_eq!(avenger.fitted.as_ref().unwrap().fit.banks.len(), 6);
        let ships = g.ships.clone();
        let news = g.galaxy_events.news.clone();
        g.monster_aftermath(&c, &report, &mut vec![]).unwrap();
        assert_eq!(g.ships, ships);
        assert_eq!(g.galaxy_events.news, news);
        for (id, force) in unrelated {
            assert_eq!(g.monsters.forces[&id], force);
        }
        assert!(g.guarded_by(star).is_none());
    }
}
