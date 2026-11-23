use crate::economy::amount;
use crate::*;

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
        let population =
            (regular * (4 + 2 * i64::from(race.income_bonus) + i64::from(!owner.is_human)) + 2) / 4;
        let deposit = match self.planets[&col.planet_id].special {
            Special::Gold => 5,
            Special::Gems => 10,
            _ => 0,
        };
        let base = population + deposit;
        let value = population * i64::from(y.morale);
        let mut income = base + value.signum() * ((value.abs() + 50) / 100) + i64::from(y.tax);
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
        let mut capacity = 5;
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

    fn scrap_ship(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        home_only: bool,
        colony_ship: bool,
    ) -> Result<Option<(String, i32)>, CommandError> {
        let mut best = None;
        for f in self.fleets.values().filter(|f| f.owner == owner) {
            let home = matches!(f.location,FleetLocation::Orbiting(star) if self.colonies.values().any(|col|col.owner==owner && col.star_id==star));
            if home_only && !home {
                continue;
            }
            for id in &f.ships {
                let ship = &self.ships[id];
                let hull = c
                    .hulls
                    .get(&ship.hull_id)
                    .ok_or_else(|| missing("hull", &ship.hull_id))?;
                if hull.can_colonize != colony_ship {
                    continue;
                }
                let candidate = (hull.cost, std::cmp::Reverse(*id), f.id, home);
                if best.is_none_or(|b| candidate < b) {
                    best = Some(candidate);
                }
            }
        }
        let Some((cost, std::cmp::Reverse(id), fleet, home)) = best else {
            return Ok(None);
        };
        self.missions.remove(&id);
        let ship = self.ships.remove(&id).unwrap();
        let f = self.fleets.get_mut(&fleet).unwrap();
        f.ships.retain(|s| *s != id);
        if f.ships.is_empty() {
            self.fleets.remove(&fleet);
        }
        Ok(Some((ship.name, if home { cost / 4 } else { 0 })))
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
    ) -> Result<(), CommandError> {
        let Some(home) = self
            .colonies
            .values()
            .find(|col| col.owner == owner && !col.outpost)
            .map(|col| col.id)
        else {
            return Ok(());
        };
        let s = self.empire_summary(c, owner)?;
        if i64::from(s.treasury) + i64::from(s.net_income) >= 0 {
            return Ok(());
        }
        let mut phases = vec![];
        if s.command_used > s.command_capacity * 4 / 3 {
            phases.extend([0, 1]);
        }
        phases.extend([2, 0, 1, 3, 4, 5, 6]);
        for stage in phases {
            loop {
                let s = self.empire_summary(c, owner)?;
                if i64::from(s.treasury) + i64::from(s.net_income) >= 0 {
                    return Ok(());
                }
                let loss = match stage {
                    2 | 3 | 6 => {
                        self.scrap_building(c, owner, if stage == 6 { 3 } else { stage - 1 })
                    }
                    _ => self
                        .scrap_ship(c, owner, matches!(stage, 0 | 4), stage >= 4)?
                        .map(|(s, r)| (home, s, r)),
                };
                let Some((colony, asset, refund)) = loss else {
                    break;
                };
                let e = self.empires.get_mut(&owner).unwrap();
                e.treasury =
                    amount(i64::from(e.treasury) + i64::from(refund) + 2 * i64::from(!e.is_human))?;
                events.push(TurnEvent::ColonyReport {
                    turn: self.turn,
                    owner,
                    colony,
                    report: ColonyReport::Disposal { asset, refund },
                });
            }
        }
        Ok(())
    }
}
