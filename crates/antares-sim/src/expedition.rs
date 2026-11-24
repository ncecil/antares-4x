use crate::*;
use std::collections::BTreeSet;

impl GameState {
    pub fn supply_stars(&self, owner: EmpireId) -> BTreeSet<StarId> {
        self.colonies
            .values()
            .filter(|c| c.owner == owner || self.allied(owner, c.owner))
            .map(|c| c.star_id)
            .chain(
                self.outposts
                    .iter()
                    .filter(|(_, e)| **e == owner || self.allied(owner, **e))
                    .map(|(p, _)| self.planets[p].star_id),
            )
            .collect()
    }
    pub fn fleet_of(&self, ship: ShipId) -> Option<&Fleet> {
        self.fleets.values().find(|f| f.ships.contains(&ship))
    }
    pub fn settlement_eligible(&self, owner: EmpireId, planet: PlanetId, outpost: bool) -> bool {
        self.planets.get(&planet).is_some_and(|p| {
            self.guarded_by(p.star_id).is_none()
                && p.colony_id.is_none()
                && (outpost || p.body == Body::Planet)
                && self
                    .outposts
                    .get(&planet)
                    .is_none_or(|e| !outpost && *e == owner)
        })
    }
    pub fn settlement_order(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        target: PlanetId,
    ) -> Result<(FleetId, StarId), CommandError> {
        self.expedition_course(c, owner, ship, target, false)
    }
    pub fn expedition_course(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        target: PlanetId,
        accept_guard: bool,
    ) -> Result<(FleetId, StarId), CommandError> {
        let vessel = self
            .ships
            .get(&ship)
            .ok_or(CommandError::Order("Unknown ship"))?;
        if vessel.owner != owner {
            return Err(CommandError::NotOwner);
        }
        if self.missions.contains_key(&ship) {
            return Err(CommandError::Order(
                "This ship already has a settlement order",
            ));
        }
        let fleet = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("This ship is in a yard"))?;
        if let FleetLocation::InTransit { origin, .. } = fleet.location
            && (fleet.returning || fleet.position != self.stars[&origin].position)
        {
            return Err(CommandError::InTransit);
        }
        let p = self
            .planets
            .get(&target)
            .ok_or(CommandError::UnknownPlanet(target))?;
        if fleet.location != FleetLocation::Orbiting(p.star_id) && self.flux_blocks(c, owner) {
            return Err(CommandError::Order(
                "Hyperspace flux prevents departure until the disturbance clears",
            ));
        }
        if !self.charted(owner, p.star_id) {
            return Err(CommandError::Order("Survey this system first"));
        }
        if !accept_guard && self.guarded_by(p.star_id).is_some() {
            return Err(CommandError::Order(
                "Defeat the guardian before settling here",
            ));
        }
        let outpost = vessel.hull_id == "outpost_ship";
        if !outpost && !c.hulls[&vessel.hull_id].can_colonize {
            return Err(CommandError::NoColonyShip);
        }
        let (eligible, occupied) = if self.empires[&owner].is_human {
            let survey = self
                .planet_survey(owner, target)
                .ok_or(CommandError::Order("Return to survey this orbit"))?;
            (survey.eligible(owner, outpost), survey.owner.is_some())
        } else {
            (
                self.settlement_eligible(owner, target, outpost),
                p.colony_id.is_some() || self.outposts.contains_key(&target),
            )
        };
        if !eligible {
            return Err(if occupied {
                CommandError::AlreadyColonized
            } else {
                CommandError::Uninhabitable
            });
        }
        if fleet.location != FleetLocation::Orbiting(p.star_id)
            && !self.in_range(owner, p.star_id, self.ship_movement(c, ship)?.1)
        {
            return Err(CommandError::OutOfRange);
        }
        Ok((fleet.id, p.star_id))
    }
    pub fn settlement_recall(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        target: PlanetId,
    ) -> Result<(FleetId, FleetLocation), CommandError> {
        let fleet = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("Ship is unavailable"))?;
        if fleet.owner != owner {
            return Err(CommandError::NotOwner);
        }
        if self.missions.get(&ship) != Some(&target) {
            return Err(CommandError::Order("This settlement order has changed"));
        }
        let course = match fleet.location {
            FleetLocation::Orbiting(star) => FleetLocation::Orbiting(star),
            FleetLocation::InTransit { origin, .. } => {
                if fleet.ships.len() != 1 {
                    return Err(CommandError::Order(
                        "This expedition is traveling with other ships",
                    ));
                }
                if fleet.position == self.stars[&origin].position {
                    FleetLocation::Orbiting(origin)
                } else {
                    if !self.empires[&owner]
                        .known_techs
                        .contains("hyperspace_communications")
                    {
                        return Err(CommandError::Order(
                            "Hyperspace Communications required after departure",
                        ));
                    }
                    if self.flux_blocks(c, owner) {
                        return Err(CommandError::Order("Hyperspace flux prevents redirection"));
                    }
                    let destination = self
                        .colonies
                        .values()
                        .filter(|col| col.owner == owner && !col.blockaded)
                        .min_by(|a, b| {
                            distance(self.stars[&a.star_id].position, fleet.position).total_cmp(
                                &distance(self.stars[&b.star_id].position, fleet.position),
                            )
                        })
                        .ok_or(CommandError::Order("No available return colony"))?
                        .star_id;
                    FleetLocation::InTransit {
                        origin,
                        destination,
                    }
                }
            }
        };
        Ok((fleet.id, course))
    }
    pub(crate) fn detach(
        &mut self,
        owner: EmpireId,
        fleet: FleetId,
        selected: &BTreeSet<ShipId>,
    ) -> Result<FleetId, CommandError> {
        let f = self
            .fleets
            .get(&fleet)
            .ok_or(CommandError::UnknownFleet(fleet))?;
        if f.owner != owner {
            return Err(CommandError::NotOwner);
        }
        let FleetLocation::Orbiting(star) = f.location else {
            return Err(CommandError::InTransit);
        };
        if selected.is_empty() || !selected.iter().all(|id| f.ships.contains(id)) {
            return Err(CommandError::Order(
                "Select available ships from this fleet",
            ));
        }
        if selected.iter().any(|id| self.missions.contains_key(id)) {
            return Err(CommandError::Order(
                "A selected ship has a settlement order",
            ));
        }
        if selected.len() == f.ships.len() {
            return Ok(fleet);
        }
        let target = self.orbiting_fleet(owner, star)?;
        self.fleets
            .get_mut(&fleet)
            .unwrap()
            .ships
            .retain(|id| !selected.contains(id));
        self.fleets.get_mut(&target).unwrap().ships.extend(selected);
        Ok(target)
    }
    pub(crate) fn deploy(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        accept: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let p = *self
            .missions
            .get(&ship)
            .ok_or(CommandError::Order("Ship has no settlement order"))?;
        if accept {
            return self.land_civilian_ship(c, owner, ship, p, events);
        }
        self.landing_fleet(owner, ship, p)?;
        self.missions.remove(&ship);
        Ok(())
    }
    fn landing_fleet(
        &self,
        owner: EmpireId,
        ship: ShipId,
        p: PlanetId,
    ) -> Result<FleetId, CommandError> {
        let f = self
            .fleet_of(ship)
            .ok_or(CommandError::Order("Ship is unavailable"))?;
        if f.owner != owner {
            return Err(CommandError::NotOwner);
        }
        let star = self.planets[&p].star_id;
        if f.location != FleetLocation::Orbiting(star) {
            return Err(CommandError::WrongSystem);
        }
        Ok(f.id)
    }
    pub(crate) fn land_civilian_ship(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
        p: PlanetId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let id = self.landing_fleet(owner, ship, p)?;
        let star = self.planets[&p].star_id;
        let outpost = self.ships[&ship].hull_id == "outpost_ship";
        if !self.settlement_eligible(owner, p, outpost) {
            return Err(CommandError::AlreadyColonized);
        }
        if outpost {
            self.outposts.insert(p, owner);
            events.push(TurnEvent::OutpostEstablished {
                owner,
                ship,
                planet: p,
                star,
            });
        } else {
            let colony_id = self.found_colony(c, owner, p)?;
            events.push(TurnEvent::ColonyFounded {
                colony_id,
                planet_id: p,
                star_id: star,
            });
        }
        self.ships.remove(&ship);
        let f = self.fleets.get_mut(&id).unwrap();
        f.ships.retain(|s| *s != ship);
        if f.ships.is_empty() {
            self.fleets.remove(&id);
        }
        self.missions.remove(&ship);
        Ok(())
    }
}
