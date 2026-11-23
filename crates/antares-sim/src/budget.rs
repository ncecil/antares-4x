use crate::economy::amount;
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vessel {
    Combat,
    Colony,
    Transport,
    Outpost,
}
#[derive(Clone, Copy)]
enum Disposal {
    Ship {
        home: bool,
        idle: bool,
        kind: Vessel,
    },
    Building(u8),
}
use std::collections::BTreeMap;
impl GameState {
    pub(crate) fn colony_income(
        &self,
        c: &ContentRegistry,
        col: &Colony,
        y: &ColonyYields,
    ) -> Result<i32, CommandError> {
        let owner = &self.empires[&col.owner];
        let race = owner.race(c);
        let regular = col
            .residents
            .iter()
            .filter(|r| matches!(r.species, Species::Stock(_)))
            .count() as i64;
        let population = (regular
            * (4 + 2 * i64::from(race.income_bonus)
                + if owner.is_human {
                    0
                } else {
                    i64::from(c.civilization.ai_income[self.difficulty as usize])
                })
            + 2)
            / 4;
        let deposit = match self.planets[&col.planet_id].special {
            Special::Gold => 5,
            Special::Gems => 10,
            _ => 0,
        };
        let base = population + deposit;
        let financial = self.local_skill(c, col.owner, OfficerPost::System(col.star_id), 4);
        let value = population * i64::from(y.morale);
        let mut income = base
            + (base * i64::from(financial) + 50) / 100
            + value.signum() * ((value.abs() + 50) / 100)
            + i64::from(y.tax);
        if col.build_queue.first().is_none_or(
            |i| matches!(i,BuildItem::Project(k) if c.projects[k].kind==ProjectKind::TradeGoods),
        ) {
            let pp = i64::from(y.production);
            income += if race.fantastic_traders {
                pp
            } else {
                (pp + 1) / 2
            };
        }
        income += base * i64::from(col.buildings.contains("stock_exchange"));
        income += base / 2
            * (i64::from(col.buildings.contains("spaceport"))
                + i64::from(owner.known_techs.contains("galactic_currency_exchange")));
        if race.government == Government::Democracy {
            income += if owner.known_techs.contains("federation") {
                3 * base / 4
            } else {
                base / 2
            };
        }
        amount(income)
    }
    pub(crate) fn command_account(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<(i32, i32), CommandError> {
        let empire = &self.empires[&owner];
        let w = empire.race(c).warlord;
        let comm = [
            "tachyon_communications",
            "sub_space_communications",
            "hyperspace_communications",
        ]
        .iter()
        .rposition(|k| empire.known_techs.contains(*k))
        .map_or(0, |i| i + 1) as i64;
        let mut capacity = 5 + i64::from(self.empire_skill(c, owner, 10, false));
        for col in self
            .colonies
            .values()
            .filter(|col| col.owner == owner && !col.outpost)
        {
            capacity += 2 * i64::from(w);
            for key in &col.buildings {
                let b = c
                    .buildings
                    .get(key)
                    .ok_or_else(|| missing("building", key))?;
                if b.effects.command_points > 0 {
                    capacity += i64::from(b.effects.command_points) + comm;
                }
            }
        }
        if empire.known_techs.contains("imperium") {
            capacity += capacity / 2;
        }
        let mut used = 0i64;
        for ship in self.ships.values().filter(|s| s.owner == owner) {
            used += i64::from(
                c.hulls
                    .get(&ship.hull_id)
                    .ok_or_else(|| missing("hull", &ship.hull_id))?
                    .command_points,
            );
        }
        Ok((amount(capacity)?, amount(used)?))
    }

    fn liquidation_candidate(
        &self,
        owner: EmpireId,
        worth: &BTreeMap<ShipId, i32>,
        home_only: bool,
        idle_only: bool,
        kind: Vessel,
    ) -> Option<(ShipId, i32)> {
        let mut best = None;
        let mut least = i32::from(i16::MAX);
        for ship in self.ships.values().rev().filter(|s| s.owner == owner) {
            let ty = match ship.hull_id.as_str() {
                "colony_ship" => Vessel::Colony,
                "transport" => Vessel::Transport,
                "outpost_ship" => Vessel::Outpost,
                _ => Vessel::Combat,
            };
            if ty != kind
                || idle_only
                    && (!matches!(ship.ai_mission, 0 | 3 | 7)
                        || self.missions.contains_key(&ship.id))
            {
                continue;
            }
            let fleet = self.fleet_of(ship.id)?;
            let at = match fleet.location {
                FleetLocation::Orbiting(star) => Some(star),
                FleetLocation::InTransit { origin, .. }
                    if fleet.position == self.stars[&origin].position =>
                {
                    Some(origin)
                }
                _ => None,
            };
            let home = at.is_some_and(|star| {
                self.colonies
                    .values()
                    .any(|c| c.owner == owner && c.star_id == star)
            });
            if home_only && !home {
                continue;
            }
            let score = i32::from(worth[&ship.id] as i16);
            if score < least {
                least = score;
                best = Some((ship.id, if home { ship.recorded_price / 4 } else { 0 }));
            }
        }
        best
    }

    fn scrap_building(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        phase: u8,
    ) -> Option<(ColonyId, String, i32)> {
        let mut choices = vec![];
        let mut least = i64::MAX;
        for col in self
            .colonies
            .values()
            .rev()
            .filter(|col| col.owner == owner)
        {
            for key in &col.buildings {
                let b = &c.buildings[key];
                let cat = b.requires_tech.as_ref().map_or(0, |s| c.techs[s].category);
                if key == "capitol"
                    || phase < 3 && b.maintenance <= 0
                    || phase == 1 && matches!(cat, 1 | 3)
                {
                    continue;
                }
                let gov = c.races[&self.empires[&owner].race_id].government;
                let multiplier = match key.as_str() {
                    "biospheres" | "automated_factory" => 8,
                    "marine_barracks" | "armor_barracks"
                        if matches!(gov, Government::Dictatorship | Government::Feudal)
                            && !(col.buildings.contains("marine_barracks")
                                && col.buildings.contains("armor_barracks")) =>
                    {
                        8
                    }
                    "deep_core_mine" => 7,
                    "holo_simulator" | "pleasure_dome" if gov != Government::Unification => 7,
                    "hydroponic_farm" => 6,
                    "gravity_generator" => 4,
                    _ => 1,
                };
                let worth = i64::from(b.cost) * multiplier;
                if worth < least {
                    choices.clear();
                    least = worth;
                }
                if worth == least {
                    choices.push((col.id, key.clone(), b.cost / 2));
                }
            }
        }
        if choices.is_empty() {
            return None;
        }
        let index = if choices.len() == 1 {
            0
        } else {
            self.rng.index(choices.len())
        };
        let (id, key, refund) = choices.swap_remove(index);
        self.colonies.get_mut(&id)?.buildings.remove(&key);
        Some((id, c.buildings[&key].name.clone(), refund))
    }
    pub(crate) fn cover_shortfall(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<i32, CommandError> {
        let account = self.empire_summary(c, owner)?;
        let mut payment = account.net_income;
        let Some(home) = self
            .colonies
            .values()
            .find(|w| w.owner == owner && !w.outpost)
            .map(|w| w.id)
        else {
            return Ok(payment);
        };
        if i64::from(account.treasury) + i64::from(payment) >= 0 {
            return Ok(payment);
        }
        let worth = self.ship_worths(c, owner);
        let ships = |home, idle, kind| Disposal::Ship { home, idle, kind };
        use Vessel::*;
        let early = [
            ships(true, true, Outpost),
            ships(true, false, Outpost),
            ships(true, true, Transport),
            ships(true, true, Combat),
            ships(false, true, Outpost),
            ships(false, false, Outpost),
            ships(false, true, Transport),
            ships(false, true, Combat),
        ];
        let mut groups = Vec::new();
        if account.command_used > account.command_capacity * 4 / 3 {
            groups.extend(early);
        }
        groups.push(Disposal::Building(1));
        groups.extend(early);
        groups.extend([
            Disposal::Building(2),
            ships(true, false, Transport),
            ships(false, false, Transport),
            ships(true, true, Colony),
            ships(false, true, Colony),
            ships(true, false, Colony),
            ships(false, false, Colony),
            ships(true, false, Combat),
            ships(false, false, Combat),
            Disposal::Building(3),
        ]);
        for group in groups {
            while i64::from(self.empires[&owner].treasury) + i64::from(payment) < 0 {
                let (colony, asset, refund, ship) = match group {
                    Disposal::Building(phase) => {
                        let Some((col, asset, refund)) = self.scrap_building(c, owner, phase)
                        else {
                            break;
                        };
                        payment = self.empire_summary(c, owner)?.net_income;
                        (col, asset, refund, None)
                    }
                    Disposal::Ship {
                        home: home_only,
                        idle,
                        kind,
                    } => {
                        let Some((id, refund)) =
                            self.liquidation_candidate(owner, &worth, home_only, idle, kind)
                        else {
                            break;
                        };
                        // The original retains the income calculation made before this hull is retired.
                        payment = self.empire_summary(c, owner)?.net_income;
                        let site = self
                            .fleet_of(id)
                            .and_then(|f| match f.location {
                                FleetLocation::Orbiting(at) => Some(at),
                                FleetLocation::InTransit { origin, .. }
                                    if self.stars[&origin].position == f.position =>
                                {
                                    Some(origin)
                                }
                                _ => None,
                            })
                            .and_then(|at| {
                                self.colonies
                                    .values()
                                    .find(|w| w.owner == owner && w.star_id == at)
                            })
                            .map_or(home, |w| w.id);
                        self.release_ship_post(owner, id);
                        let ship = self.take_ship(id);
                        (site, ship.name, refund, Some(id))
                    }
                };
                let e = self.empires.get_mut(&owner).unwrap();
                e.treasury =
                    amount(i64::from(e.treasury) + i64::from(refund) + 2 * i64::from(!e.is_human))?;
                events.push(TurnEvent::ColonyReport {
                    turn: self.turn,
                    owner,
                    colony,
                    report: ColonyReport::Disposal {
                        asset,
                        refund,
                        ship,
                    },
                });
            }
        }
        Ok(payment)
    }
}
