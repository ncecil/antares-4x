//! Survey and settlement share the same physical ships, yards and range checks
//! as map orders. A rival may rank unsurveyed worlds (the original AI assessment),
//! but its settler still needs a survey before dispatch.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

impl GameState {
    fn empty_world_value(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        p: &Planet,
    ) -> Result<i64, CommandError> {
        if p.body != Body::Planet || p.colony_id.is_some() {
            return Ok(0);
        }
        let e = &self.empires[&owner];
        let race = e.race(c);
        let capacity =
            i64::from(self.species_limit(c, p, owner, &Species::Stock(e.race_id.clone()))?)
                + 5 * i64::from(e.known_techs.contains("advanced_city_planning"))
                + 2 * (p.size as i64 + 1) * i64::from(race.subterranean);
        let minerals = i64::from(p.richness.production_per_worker());
        let workers = (minerals + 1) * capacity / 3;
        let growth = match race.growth_bonus_pct {
            -50 => -1,
            50 => 1,
            100 => 2,
            _ => 0,
        };
        let food = i64::from(
            p.climate
                .food_per_farmer()
                .max(i32::from(e.known_techs.contains("biomorphic_fungi"))),
        );
        let mut value = minerals * (75 - growth * 5)
            + workers * (2 + growth)
            + food
                * match race.diet {
                    Diet::Lithovore => 0,
                    Diet::Cybernetic => 75,
                    Diet::Organic => 150,
                }
            + match p.special {
                Special::Gold => 1280,
                Special::Gems => 2560,
                Special::Artifacts => 640,
                _ => 0,
            };
        value = value * capacity * (minerals + 7) / 10;
        let wet = matches!(p.climate, PlanetClimate::Ocean | PlanetClimate::Swamp);
        if !wet || !race.aquatic {
            value = value * (100 - (p.climate.building_upkeep(100) - 100) / 4) / 100;
            if wet {
                value = value * 3 / 4;
            }
        }
        let grav = i64::from(e.known_techs.contains("gravity_generator"));
        value = match (p.gravity, race.gravity) {
            (Gravity::High, g) if g != Gravity::High => value * (4 + grav) / 6,
            (Gravity::Low, g) if g != Gravity::Low => value * (18 + grav) / 20,
            (Gravity::Normal, Gravity::Low) => value * (18 + grav) / 20,
            _ => value,
        };
        Ok((value / 64).min(65535))
    }

    fn settlement_sites(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<Vec<PlanetId>, CommandError> {
        let base: BTreeMap<_, _> = self
            .planets
            .values()
            .map(|p| Ok((p.id, self.empty_world_value(c, owner, p)?)))
            .collect::<Result<_, CommandError>>()?;
        let reserved: BTreeSet<_> = self
            .missions
            .iter()
            .filter(|(s, _)| self.ships[s].owner == owner)
            .map(|(_, p)| *p)
            .chain(
                self.colonies
                    .values()
                    .filter(|col| col.owner == owner)
                    .flat_map(|col| {
                        col.build_queue.iter().filter_map(|i| {
                            if let BuildItem::Site(k, p) = i
                                && c.buildings[k].kind == BuildingKind::ColonyBase
                            {
                                Some(*p)
                            } else {
                                None
                            }
                        })
                    }),
            )
            .collect();
        let mut sites = Vec::new();
        for p in self
            .planets
            .values()
            .filter(|p| !reserved.contains(&p.id) && self.settlement_eligible(owner, p.id, false))
        {
            let mut others = 0;
            let mut owned = false;
            let mut enemies = 0;
            for sibling in &self.stars[&p.star_id].planets {
                if *sibling == p.id {
                    continue;
                }
                if let Some(id) = self.planets[sibling].colony_id {
                    if self.colonies[&id].owner == owner {
                        owned = true;
                    } else {
                        enemies += 1;
                    }
                } else {
                    others += base[sibling];
                }
            }
            let mut value = if owned {
                base[&p.id] * (p.size as i64 + 1) / 10
            } else {
                base[&p.id] + others / 8
            };
            if enemies > 0 {
                value /= enemies + 2;
            }
            sites.push((std::cmp::Reverse(value), p.id));
        }
        sites.sort_unstable();
        Ok(sites.into_iter().map(|(_, p)| p).collect())
    }

    pub(crate) fn send_ship(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        to: StarId,
    ) -> Result<(), CommandError> {
        let fleet = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("Ship has no fleet"))?;
        let mut id = fleet.id;
        if fleet.ships.len() > 1 {
            let ev = self.apply_command(
                c,
                owner,
                PlayerCommand::SplitFleet {
                    fleet: id,
                    ships: BTreeSet::from([ship]),
                },
            )?;
            if let Some(TurnEvent::FleetDetached { fleet }) = ev.first() {
                id = *fleet;
            }
        }
        self.apply_command(
            c,
            owner,
            PlayerCommand::MoveFleet {
                fleet_id: id,
                destination: to,
            },
        )?;
        Ok(())
    }

    pub(crate) fn plan_frontier(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<Vec<PlanetId>, CommandError> {
        let sites = self.settlement_sites(c, owner)?;
        let mut scouting: BTreeSet<_> = self
            .fleets
            .values()
            .filter(|f| f.owner == owner)
            .filter_map(|f| match f.location {
                FleetLocation::InTransit { destination, .. } => Some(destination),
                _ => None,
            })
            .collect();
        let candidates: Vec<_> = self
            .fleets
            .values()
            .filter(|f| f.owner == owner && matches!(f.location, FleetLocation::Orbiting(_)))
            .flat_map(|f| f.ships.iter().copied())
            .filter(|s| !self.missions.contains_key(s) && self.ships[s].ai_mission == 0)
            .collect();
        for ship in candidates {
            let vessel = &self.ships[&ship];
            let range = self.ship_movement(c, ship)?.1;
            let role = vessel.hull_id.as_str();
            if c.hulls[role].can_colonize {
                let target = sites.iter().copied().find(|p| {
                    !self
                        .missions
                        .iter()
                        .any(|(s, dest)| *dest == *p && self.ships[s].owner == owner)
                        && self.settlement_order(c, owner, ship, *p).is_ok()
                        && !self.supply_stars(owner).contains(&self.planets[p].star_id)
                });
                if let Some(target) = target {
                    let to = self.planets[&target].star_id;
                    // An escort from the same system can join the voyage to a contested system.
                    let escort = self.fleet_of(ship).and_then(|origin| {
                        self.fleets
                            .values()
                            .filter(|f| f.owner == owner && f.location == origin.location)
                            .flat_map(|f| f.ships.iter())
                            .copied()
                            .find(|s| {
                                self.ships[s]
                                    .fitted
                                    .as_ref()
                                    .is_some_and(|fit| !fit.fit.banks.is_empty())
                                    && self.ships[s].ai_mission == 0
                                    && self
                                        .ship_movement(c, *s)
                                        .is_ok_and(|(_, r)| self.in_range(owner, to, r))
                            })
                    });
                    let contested = self.empires[&owner]
                        .visible_empires
                        .iter()
                        .any(|other| self.in_range(*other, to, range));
                    self.apply_command(c, owner, PlayerCommand::DispatchSettler { ship, target })?;
                    if contested
                        && let Some(escort) = escort
                        && self
                            .fleet_of(escort)
                            .is_some_and(|f| f.location != FleetLocation::Orbiting(to))
                    {
                        self.send_ship(c, owner, escort, to)?;
                    }
                }
            } else if role == "scout"
                && self
                    .fleet_of(ship)
                    .is_some_and(|f| matches!(f.location, FleetLocation::Orbiting(_)))
            {
                let e = &self.empires[&owner];
                let target = sites
                    .iter()
                    .map(|p| self.planets[p].star_id)
                    .chain(self.stars.keys().copied())
                    .find(|s| {
                        !e.explored_stars.contains(s)
                            && !scouting.contains(s)
                            && self.in_range(owner, *s, range)
                            && !self
                                .colonies
                                .values()
                                .any(|col| col.star_id == *s && col.owner != owner)
                    });
                if let Some(to) = target {
                    self.send_ship(c, owner, ship, to)?;
                    scouting.insert(to);
                }
            } else if role == "outpost_ship" {
                let supply = self.supply_stars(owner);
                let target = self
                    .planets
                    .values()
                    .filter(|p| {
                        !supply.contains(&p.star_id)
                            && self.settlement_order(c, owner, ship, p.id).is_ok()
                    })
                    .max_by_key(|p| {
                        self.stars
                            .values()
                            .filter(|s| {
                                !self.in_range(owner, s.id, range)
                                    && distance(s.position, self.stars[&p.star_id].position)
                                        <= range * PARSECS_TO_WORLD
                            })
                            .count()
                    });
                if let Some(p) = target {
                    self.apply_command(
                        c,
                        owner,
                        PlayerCommand::DispatchSettler { ship, target: p.id },
                    )?;
                }
            }
        }
        Ok(sites)
    }

    pub(crate) fn expansion_build(
        &self,
        c: &ContentRegistry,
        col: &Colony,
        sites: &[PlanetId],
    ) -> Result<Option<BuildItem>, CommandError> {
        if col.blockaded {
            return Ok(None);
        }
        let owner = col.owner;
        let emp = &self.empires[&owner];
        let y = self.local_yields(c, col.id)?;
        let cap = y.production + col.population() as i32 / 8;
        let can_build = |item: &BuildItem| self.check_product(c, col, item).is_ok();
        let queued = |h: &str| {
            self.ships
                .values()
                .any(|s| s.owner == owner && s.hull_id == h)
                || self
                    .colonies
                    .values()
                    .filter(|other| other.owner == owner)
                    .any(|other| {
                        other
                            .build_queue
                            .iter()
                            .any(|i| matches!(i,BuildItem::Reserved(r) if r.hull==h))
                    })
        };
        if col.population() >= 2 && !queued("scout") && can_build(&BuildItem::Ship("scout".into()))
        {
            return Ok(Some(BuildItem::Ship("scout".into())));
        }
        if col.population() >= 2
            && emp.freight == 0
            && self
                .colonies
                .values()
                .any(|x| x.owner == owner && x.id != col.id)
            && let Some(p) = c.projects.values().find(|p| p.kind == ProjectKind::Freight)
            && can_build(&BuildItem::Project(p.id.clone()))
        {
            return Ok(Some(BuildItem::Project(p.id.clone())));
        }
        let range = self.hull_movement(c, owner, &c.hulls["colony_ship"])?.1;
        let target = sites.iter().find(|p| {
            !self
                .colonies
                .values()
                .filter(|v| v.owner == owner)
                .any(|v| {
                    v.build_queue
                        .iter()
                        .any(|i| matches!(i, BuildItem::Site(_, target) if target == *p))
                })
                && emp.explored_stars.contains(&self.planets[p].star_id)
                && self.in_range(owner, self.planets[p].star_id, range)
                && !self
                    .missions
                    .iter()
                    .any(|(s, target)| target == *p && self.ships[s].owner == owner)
        });
        if let Some(&target) = target {
            if self.planets[&target].star_id == col.star_id {
                let base = BuildItem::Site("colony_base".into(), target);
                if cap >= 13 && can_build(&base) {
                    return Ok(Some(base));
                }
            } else if cap >= 20
                && !queued("colony_ship")
                && can_build(&BuildItem::Ship("colony_ship".into()))
            {
                return Ok(Some(BuildItem::Ship("colony_ship".into())));
            }
        } else if cap >= 13
            && !queued("outpost_ship")
            && self.planets.values().any(|p| {
                emp.explored_stars.contains(&p.star_id)
                    && !self.supply_stars(owner).contains(&p.star_id)
                    && self.settlement_eligible(owner, p.id, true)
                    && self.in_range(owner, p.star_id, range)
            })
            && can_build(&BuildItem::Ship("outpost_ship".into()))
        {
            return Ok(Some(BuildItem::Ship("outpost_ship".into())));
        }
        Ok(None)
    }

    pub(crate) fn settle_arrivals(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let arrived: Vec<_> = self
            .missions
            .iter()
            .filter_map(|(&ship, &p)| {
                let f = self.fleet_of(ship)?;
                (!self.empires[&f.owner].is_human
                    && f.location == FleetLocation::Orbiting(self.planets[&p].star_id))
                .then_some((f.owner, ship, p))
            })
            .collect();
        for (owner, ship, target) in arrived {
            let accept = self.settlement_eligible(
                owner,
                target,
                self.ships[&ship].hull_id == "outpost_ship",
            ) && self.in_range(
                owner,
                self.planets[&target].star_id,
                self.ship_movement(c, ship)?.1,
            );
            events.extend(self.apply_command(
                c,
                owner,
                PlayerCommand::DecideSettlement { ship, accept },
            )?);
        }
        Ok(())
    }
}
