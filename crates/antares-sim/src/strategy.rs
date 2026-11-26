//! Military decisions reference the same mobile ships and local shipyards as player orders.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invasion {
    pub defender: EmpireId,
    pub target: PlanetId,
    pub rally: StarId,
    pub fleet: Option<FleetId>,
}

impl GameState {
    fn target_owner(&self, planet: PlanetId) -> Option<EmpireId> {
        self.planets
            .get(&planet)?
            .colony_id
            .and_then(|id| self.colonies.get(&id))
            .map(|col| col.owner)
    }

    fn combat_strength(&self, c: &ContentRegistry, ship: ShipId, enemy: EmpireId) -> i32 {
        let s = &self.ships[&ship];
        s.fitted.as_ref().map_or(0, |fit| {
            crate::strength::normal_strength(
                c,
                &self.empires[&s.owner],
                s,
                fit,
                &self.empires[&enemy],
            )
        })
    }

    fn opposition(&self, c: &ContentRegistry, actor: EmpireId, col: &Colony) -> i32 {
        self.installation_firepower(c, col)
            + self
                .fleets
                .values()
                .filter(|f| {
                    f.owner == col.owner && f.location == FleetLocation::Orbiting(col.star_id)
                })
                .flat_map(|f| self.detected_ships(c, actor, f))
                .map(|s| self.combat_strength(c, s, actor))
                .sum::<i32>()
    }

    pub(crate) fn stage_invasion(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        planet: PlanetId,
        rally: StarId,
    ) -> Result<(), CommandError> {
        let defender = self
            .target_owner(planet)
            .ok_or(CommandError::Order("Choose an occupied world"))?;
        if self.empires[&owner].is_human
            && self
                .planet_survey(owner, planet)
                .is_none_or(|s| s.owner != Some(defender))
        {
            return Err(CommandError::Order("No observed colony at this orbit"));
        }
        if self.protected(owner, defender)
            || defender == owner
            || self.empires[&defender].eliminated
            || !self.empires[&owner].visible_empires.contains(&defender)
            || !self.colonies.values().any(|col| {
                col.owner == owner
                    && col.star_id == rally
                    && !col.blockaded
                    && !col.occupation.vacant
            })
            || self.invasions.contains_key(&owner)
        {
            return Err(CommandError::Order(
                "No staging colony or hostile objective available",
            ));
        }
        let range = self.hull_movement(c, owner, &c.hulls["transport"])?.1;
        if !self.in_range(owner, self.planets[&planet].star_id, range) {
            return Err(CommandError::OutOfRange);
        }
        self.invasions.insert(
            owner,
            Invasion {
                defender,
                target: planet,
                rally,
                fleet: None,
            },
        );
        Ok(())
    }

    pub(crate) fn launch_invasion(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        ships: &BTreeSet<ShipId>,
    ) -> Result<(), CommandError> {
        let mission = self
            .invasions
            .get(&owner)
            .cloned()
            .ok_or(CommandError::Order("No invasion staged"))?;
        if self.protected(owner, mission.defender)
            || mission.fleet.is_some()
            || self.target_owner(mission.target) != Some(mission.defender)
            || !self.supply_stars(owner).contains(&mission.rally)
        {
            return Err(CommandError::Order("Objective or rally point has changed"));
        }
        let star = self.planets[&mission.target].star_id;
        let mut groups = BTreeMap::<FleetId, Vec<ShipId>>::new();
        let mut power = 0;
        let mut troops = 0;
        for &ship in ships {
            let f = self
                .fleet_of(ship)
                .ok_or(CommandError::Order("Ship unavailable"))?;
            if f.owner != owner {
                return Err(CommandError::NotOwner);
            }
            if f.location != FleetLocation::Orbiting(mission.rally)
                || self.missions.contains_key(&ship)
            {
                return Err(CommandError::Order("Ship cannot join this approach"));
            }
            groups.entry(f.id).or_default().push(ship);
            power += self.combat_strength(c, ship, mission.defender);
            troops += self.troops_aboard(c, ship);
        }
        if power == 0 || troops == 0 {
            return Err(CommandError::Order(
                "An invasion needs armed escorts and embarked troops",
            ));
        }
        if star != mission.rally {
            let mut assault = self.fleets[groups.first_key_value().unwrap().0].clone();
            assault.ships = ships.iter().copied().collect();
            self.course(c, &assault, star)?;
        }
        let fleet = self.orbiting_fleet(owner, mission.rally)?;
        for (old, selected) in groups {
            let f = self.fleets.get_mut(&old).unwrap();
            f.ships.retain(|s| !ships.contains(s));
            if f.ships.is_empty() {
                self.fleets.remove(&old);
            }
            self.fleets.get_mut(&fleet).unwrap().ships.extend(selected);
        }
        let f = self.fleets.get_mut(&fleet).unwrap();
        if star != mission.rally {
            f.location = FleetLocation::InTransit {
                origin: mission.rally,
                destination: star,
            };
        }
        for ship in ships {
            self.ships.get_mut(ship).unwrap().ai_mission = 6;
        }
        self.invasions.get_mut(&owner).unwrap().fleet = Some(fleet);
        self.declare_war(owner, mission.defender);
        Ok(())
    }

    pub(crate) fn retire_invasions(&mut self) {
        let stale: Vec<_> = self
            .invasions
            .iter()
            .filter(|(owner, m)| {
                self.empires[owner].eliminated
                    || self.protected(**owner,m.defender) || self.empires[&m.defender].eliminated
                    || self.target_owner(m.target) != Some(m.defender)
                    || !self.supply_stars(**owner).contains(&m.rally)
                    || m.fleet.is_some_and(|id| {
                        self.fleets.get(&id).is_none_or(|f| {
                            f.owner != **owner || !matches!(f.location, FleetLocation::InTransit { destination, .. } if destination == self.planets[&m.target].star_id)
                        })
                    })
            })
            .map(|(e, _)| *e)
            .collect();
        for owner in stale {
            self.cancel_invasion(owner);
        }
    }

    pub(crate) fn cancel_invasion(&mut self, owner: EmpireId) {
        self.invasions.remove(&owner);
        for ship in self
            .ships
            .values_mut()
            .filter(|s| s.owner == owner && s.ai_mission == 6)
        {
            ship.ai_mission = 0;
        }
    }

    pub(crate) fn plan_offense(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<(), CommandError> {
        let e = &self.empires[&owner];
        if e.government_plan.is_none() {
            return Ok(());
        }
        if !e.known_techs.contains("transport") {
            return Ok(());
        }
        if !self.invasions.contains_key(&owner) {
            let range = self.hull_movement(c, owner, &c.hulls["transport"])?.1;
            let mut best = None;
            for col in self.colonies.values().filter(|v| {
                v.owner != owner
                    && !v.occupation.vacant
                    && !v.outpost
                    && e.visible_empires.contains(&v.owner)
                    && !self.empires[&v.owner].eliminated
                    && self.at_war(owner, v.owner)
                    && self.in_range(owner, v.star_id, range)
            }) {
                let Some(yard) = self
                    .colonies
                    .values()
                    .filter(|v| {
                        v.owner == owner && !v.blockaded && !v.occupation.vacant && !v.outpost
                    })
                    .min_by_key(|v| {
                        (
                            !v.buildings.contains("marine_barracks"),
                            (distance(
                                self.stars[&v.star_id].position,
                                self.stars[&col.star_id].position,
                            ) as u32),
                            v.id,
                        )
                    })
                else {
                    continue;
                };
                let travel = (distance(
                    self.stars[&yard.star_id].position,
                    self.stars[&col.star_id].position,
                ) / PARSECS_TO_WORLD)
                    .ceil() as i32;
                let defense = self.opposition(c, owner, col);
                let value =
                    (col.population() as i32 + self.planets[&col.planet_id].size as i32 + 1) * 1000
                        / (1 + defense + travel);
                let candidate = (value, std::cmp::Reverse(col.planet_id), yard.star_id);
                if best.is_none_or(|b| candidate > b) {
                    best = Some(candidate);
                }
            }
            if let Some((_, std::cmp::Reverse(planet), rally)) = best {
                self.apply_command(c, owner, PlayerCommand::StageInvasion { planet, rally })?;
            }
        }
        let Some(m) = self.invasions.get(&owner).cloned() else {
            return Ok(());
        };
        if m.fleet.is_some() {
            return Ok(());
        }
        let Some(col) = self.planets[&m.target]
            .colony_id
            .and_then(|id| self.colonies.get(&id))
        else {
            return Ok(());
        };
        if col.owner != m.defender {
            return Ok(());
        }
        let defense = self.opposition(c, owner, col);
        let ground = col.occupation.marines + col.occupation.armor * 2;
        let target = col.star_id;
        let mut ready = BTreeSet::new();
        let mut power = 0;
        let mut troops = 0;
        let available: Vec<_> = self
            .fleets
            .values()
            .filter(|f| f.owner == owner && matches!(f.location, FleetLocation::Orbiting(_)))
            .flat_map(|f| f.ships.iter().map(move |s| (*s, f.location)))
            .collect();
        for (s, loc) in available {
            let ship = &self.ships[&s];
            if self.missions.contains_key(&s) || ship.ai_mission == 5 || ship.hull_id == "scout" {
                continue;
            }
            let strength = self.combat_strength(c, s, m.defender);
            let carried = self.troops_aboard(c, s);
            if strength == 0 && carried == 0
                || !self.in_range(owner, target, self.ship_movement(c, s)?.1)
            {
                continue;
            }
            if loc == FleetLocation::Orbiting(m.rally) {
                if self.ship_course(c, owner, s, target).is_err() {
                    continue;
                }
                ready.insert(s);
                power += strength;
                troops += carried;
            } else if self.ship_course(c, owner, s, m.rally).is_ok() {
                self.send_ship(c, owner, s, m.rally)?;
            }
        }
        if power > 0
            && defense.saturating_mul(4) <= power.saturating_mul(3)
            && troops >= ground.max(1)
        {
            self.apply_command(c, owner, PlayerCommand::LaunchInvasion { ships: ready })?;
        }
        Ok(())
    }

    pub(crate) fn invasion_build(
        &self,
        c: &ContentRegistry,
        col: &Colony,
    ) -> Result<Option<BuildItem>, CommandError> {
        let owner = col.owner;
        let Some(m) = self.invasions.get(&owner) else {
            return Ok(None);
        };
        if m.fleet.is_some() || col.star_id != m.rally || col.blockaded || col.occupation.vacant {
            return Ok(None);
        }
        let Some(target) = self.planets[&m.target]
            .colony_id
            .and_then(|id| self.colonies.get(&id))
        else {
            return Ok(None);
        };
        let mut troops = 0;
        let mut power = 0;
        for ship in self
            .ships
            .values()
            .filter(|s| s.owner == owner && s.hull_id != "scout" && s.ai_mission != 5)
        {
            power += self.combat_strength(c, ship.id, m.defender);
            troops += self.troops_aboard(c, ship.id);
        }
        // Paid contracts count towards demand. A reserved ship cannot fight until delivery.
        let queued = |k: &str| {
            self.colonies
                .values()
                .filter(|v| v.owner == owner)
                .flat_map(|v| &v.build_queue)
                .filter(|i| matches!(i,BuildItem::Reserved(r) if r.hull==k))
                .count() as u32
        };
        let (capacity, used) = self.command_account(c, owner)?;
        if used >= capacity && self.empires[&owner].last_income < 10 {
            return Ok(None);
        }
        let mut order = None;
        if troops + queued("transport") * u32::from(c.hulls["transport"].landing_troops)
            < (target.occupation.marines + 2 * target.occupation.armor).max(1)
        {
            let item = BuildItem::Ship("transport".into());
            if self.check_product(c, col, &item).is_ok() {
                order = Some(item);
            } else if !col.buildings.contains("marine_barracks") {
                order = Some(BuildItem::Building("marine_barracks".into()));
            }
        } else if power == 0
            || power.saturating_mul(3) < self.opposition(c, owner, target).saturating_mul(4)
        {
            for k in ["cruiser", "destroyer", "frigate"] {
                let item = BuildItem::Ship(k.into());
                if self.check_product(c, col, &item).is_ok()
                    && queued(k) == 0
                    && (used + c.hulls[k].command_points <= capacity
                        || self.empires[&owner].last_income >= 10 * c.hulls[k].command_points)
                {
                    order = Some(item);
                    break;
                }
            }
        }
        Ok(order.filter(|i| self.check_product(c, col, i).is_ok()))
    }
}

/// The original allocates ten cumulative arrival buckets. Coverage before the
/// invasion arrives does not establish a sufficient defense time.
fn intercept_order(
    threat: &[i32; 10],
    assigned: &[i32; 10],
    travel: usize,
    keep_last: bool,
) -> bool {
    if travel >= 10 {
        return false;
    }
    let sufficient = (0..10).find(|&t| threat[t] > 0 && assigned[t] >= threat[t]);
    let ample = (0..10)
        .find(|&t| threat[t] > 0 && assigned[t] > 4 * (threat[t] + 2))
        .unwrap_or(10);
    travel <= ample && sufficient.map_or(keep_last, |t| travel >= t)
}
impl GameState {
    pub(crate) fn send_interceptor(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        star: StarId,
    ) -> Result<(), CommandError> {
        let f = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("Ship unavailable"))?;
        if f.owner != owner {
            return Err(CommandError::NotOwner);
        }
        if !matches!(f.location,FleetLocation::Orbiting(s) if s!=star)
            || self.missions.contains_key(&ship)
            || self.ships[&ship].fitted.is_none()
            || !self.supply_stars(owner).contains(&star)
            || self.ship_course(c, owner, ship, star).is_err()
        {
            return Err(CommandError::Order("Cannot intercept at this system"));
        }
        self.send_ship(c, owner, ship, star)?;
        self.ships.get_mut(&ship).unwrap().ai_mission = 5;
        Ok(())
    }

    pub(crate) fn plan_defense(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<(), CommandError> {
        let sites: BTreeSet<_> = self
            .colonies
            .values()
            .filter(|v| v.owner == owner && !v.occupation.vacant)
            .map(|v| v.star_id)
            .collect();
        let mut threats = BTreeMap::<StarId, ([i32; 10], BTreeSet<EmpireId>)>::new();
        for fleet in self.fleets.values().filter(|f| self.at_war(owner, f.owner)) {
            let star = match fleet.location {
                FleetLocation::InTransit { destination, .. } => destination,
                FleetLocation::Orbiting(s) => s,
            };
            if !sites.contains(&star) {
                continue;
            }
            let eta = self.fleet_eta_turns(c, fleet.id, star).unwrap_or(10) as usize;
            if eta >= 10 {
                continue;
            }
            let power = self
                .detected_ships(c, owner, fleet)
                .into_iter()
                .map(|s| self.combat_strength(c, s, owner))
                .sum::<i32>();
            if power == 0 {
                continue;
            }
            let (force, enemies) = threats.entry(star).or_default();
            enemies.insert(fleet.owner);
            for v in &mut force[eta..] {
                *v += power;
            }
        }
        // Release last turn's completed sortie when the system is safe.
        let released: Vec<_> = self
            .fleets
            .values()
            .filter(|f| {
                f.owner == owner
                    && matches!(f.location,FleetLocation::Orbiting(s) if !threats.contains_key(&s))
            })
            .flat_map(|f| &f.ships)
            .filter(|s| self.ships[s].ai_mission == 5)
            .copied()
            .collect();
        for id in released {
            self.ships.get_mut(&id).unwrap().ai_mission = 0;
        }
        let mut used = BTreeSet::new();
        for (star, (threat, enemies)) in threats {
            let mut assigned = [0; 10];
            let mut candidates = Vec::new();
            for f in self.fleets.values().filter(|f| f.owner == owner) {
                if matches!(f.location,FleetLocation::InTransit{destination,..} if destination!=star)
                {
                    continue;
                }
                for &s in &f.ships {
                    if used.contains(&s)
                        || self.ships[&s].ai_mission == 6
                        || self.missions.contains_key(&s)
                    {
                        continue;
                    }
                    let power = enemies
                        .iter()
                        .map(|enemy| self.combat_strength(c, s, *enemy))
                        .min()
                        .unwrap_or(0);
                    if power <= 0 {
                        continue;
                    }
                    let (speed, range) = self.ship_movement(c, s)?;
                    if !self.in_range(owner, star, range)
                        || (matches!(f.location,FleetLocation::Orbiting(origin) if origin!=star)
                            && self.ship_course(c, owner, s, star).is_err())
                    {
                        continue;
                    }
                    let eta = (distance(f.position, self.stars[&star].position)
                        / (speed * PARSECS_TO_WORLD))
                        .ceil() as usize;
                    if eta >= 10 {
                        continue;
                    }
                    for v in &mut assigned[eta..] {
                        *v += power;
                    }
                    if matches!(f.location,FleetLocation::Orbiting(origin) if origin!=star) {
                        candidates.push((s, eta));
                    } else {
                        used.insert(s);
                    }
                }
            }
            for (ship, eta) in candidates {
                if intercept_order(&threat, &assigned, eta, sites.len() <= 3) {
                    self.apply_command(c, owner, PlayerCommand::Intercept { ship, star })?;
                    used.insert(ship);
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_understrength_sortie_reaches_eta_one() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 6,
                size_id: "small".into(),
                empire_count: 3,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let actor = EmpireId(2);
        let enemy = EmpireId(1);
        let target = StarId(10);
        let origin = StarId(14);
        let p = g.stars[&target]
            .planets
            .iter()
            .copied()
            .find(|p| g.settlement_eligible(actor, *p, false))
            .unwrap();
        g.found_colony(&c, actor, p).unwrap();
        let frigate = g.ships.values().find_map(|s| s.fitted.clone()).unwrap();
        for id in g.ships.keys().copied().collect::<Vec<_>>() {
            g.take_ship(id);
        }
        let mut make = |owner: EmpireId, hull_points: i32| {
            let f = g.orbiting_fleet(owner, origin).unwrap();
            let id = g.add_ship(f, &c.hulls["frigate"]).unwrap();
            let mut fit = frigate.clone();
            let missile = c
                .equipment
                .weapons
                .iter()
                .find(|w| w.id == "nuclear_missile")
                .unwrap();
            let mut bank = WeaponBank::standard(missile, 1);
            bank.ammunition = 5;
            bank.modifications = 0;
            fit.fit.banks = vec![bank];
            fit.quote.structure = hull_points;
            fit.quote.plating = 0;
            g.ships.get_mut(&id).unwrap().fitted = Some(fit);
            (f, id)
        };
        let (inbound, invader) = make(enemy, 64);
        let (home, defender) = make(actor, 22);
        assert_eq!(g.combat_strength(&c, defender, enemy), 2);
        assert_eq!(g.combat_strength(&c, invader, actor), 5);
        let at = [500., 400.];
        g.stars.get_mut(&target).unwrap().position = at;
        let stride = g.ship_movement(&c, defender).unwrap().0 * PARSECS_TO_WORLD;
        let from = [500. + 1.75 * stride, 400.];
        g.stars.get_mut(&origin).unwrap().position = from;
        g.fleets.get_mut(&home).unwrap().position = from;
        let approach = g.fleets.get_mut(&inbound).unwrap();
        approach.position = [500. + 0.4 * stride, 400.];
        approach.location = FleetLocation::InTransit {
            origin,
            destination: target,
        };
        g.declare_war(actor, enemy);
        assert_eq!(g.fleet_eta_turns(&c, inbound, target), Some(1));
        assert_eq!(g.fleet_eta_turns(&c, home, target), Some(2));
        g.plan_defense(&c, actor).unwrap();
        assert_eq!(g.ships[&defender].ai_mission, 5);
        assert_eq!(
            g.fleets[&home].location,
            FleetLocation::InTransit {
                origin,
                destination: target
            }
        );
        g.advance_fleets(&c, &mut vec![]).unwrap();
        assert_eq!(g.fleet_eta_turns(&c, home, target), Some(1));
    }

    #[test]
    fn retained_interceptor_compares_cumulative_coverage_and_travel() {
        let curve = |eta: usize, power| std::array::from_fn(|t| if t >= eta { power } else { 0 });
        assert!(intercept_order(&curve(1, 5), &curve(2, 2), 2, true));
        assert!(!intercept_order(&curve(1, 5), &curve(2, 2), 2, false));
        assert!(!intercept_order(&curve(3, 5), &curve(1, 5), 1, true));
        assert!(intercept_order(&curve(1, 5), &curve(2, 5), 2, false));
        assert!(!intercept_order(&curve(1, 5), &curve(1, 29), 2, true));
        assert!(!intercept_order(&curve(1, 5), &curve(10, 2), 10, true));
    }
}
