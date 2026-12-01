use crate::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RouteDrive {
    Ordinary,
    JumpLane,
    Instant,
}

impl RouteDrive {
    fn step(self, speed: f32) -> f32 {
        match self {
            Self::Instant => f32::INFINITY,
            Self::JumpLane => (speed + 3.) * PARSECS_TO_WORLD,
            Self::Ordinary => speed * PARSECS_TO_WORLD,
        }
    }
}

/// One voyage, including the destination's current defenses. Preview advances the
/// same positions as End Turn, including the first parsec inside an interdictor.
pub(crate) struct Travel {
    target: [f32; 2],
    step: f32,
    interdicted: bool,
    pub(crate) drive: RouteDrive,
}

impl Travel {
    pub(crate) fn next(&self, position: [f32; 2]) -> [f32; 2] {
        let remaining = distance(position, self.target);
        let step = if self.interdicted {
            let until_field = (remaining / PARSECS_TO_WORLD - 3.).ceil().max(1.);
            self.step.min(until_field * PARSECS_TO_WORLD)
        } else {
            self.step
        };
        if remaining <= step {
            return self.target;
        }
        let part = step / remaining;
        std::array::from_fn(|axis| position[axis] + (self.target[axis] - position[axis]) * part)
    }

    fn turns(&self, mut position: [f32; 2]) -> u32 {
        let mut turns = 0;
        while position != self.target {
            let next = self.next(position);
            if next == position {
                return u32::MAX;
            }
            position = next;
            turns += 1;
        }
        turns
    }
}

impl Fleet {
    pub(crate) fn set_course(&mut self, course: FleetLocation) {
        if self.location != course {
            self.jump_lane = false;
            self.location = course;
        }
    }
}

impl GameState {
    /// Whether any ship here can take a movement order. Range and obstacles are
    /// checked against the chosen destination when previewing a course.
    pub fn fleet_ready_for_course(&self, c: &ContentRegistry, fleet: &Fleet) -> bool {
        self.fleet_order_permission(fleet).is_ok()
            && !self.flux_blocks(c, fleet.owner)
            && fleet.ships.iter().any(|&ship| {
                !self.missions.contains_key(&ship)
                    && self.ship_movement(c, ship).is_ok_and(|(speed, _)| {
                        speed > 0. || self.ship_navigator_bonus(c, fleet.owner, ship) > 0
                    })
            })
    }

    pub fn fleet_order_permission(&self, fleet: &Fleet) -> Result<(), CommandError> {
        if fleet.returning {
            return Err(CommandError::Order("Fleet is under withdrawal orders"));
        }
        let FleetLocation::InTransit { origin, .. } = fleet.location else {
            return Ok(());
        };
        if fleet.position == self.stars[&origin].position {
            return Ok(());
        }
        let tech = &self.empires[&fleet.owner].known_techs;
        if tech.contains("hyperspace_communications") {
            return Ok(());
        }
        let range = if tech.contains("sub_space_communications") {
            5.
        } else if tech.contains("tachyon_communications") {
            2.
        } else {
            return Err(CommandError::OutOfContact);
        };
        if self.colonies.values().any(|col| {
            col.owner == fleet.owner
                && distance(fleet.position, self.stars[&col.star_id].position)
                    <= range * PARSECS_TO_WORLD
                && ["star_base", "battlestation", "star_fortress"]
                    .iter()
                    .any(|base| col.buildings.contains(*base))
        }) {
            Ok(())
        } else {
            Err(CommandError::OutOfContact)
        }
    }

    pub(crate) fn travel(&self, fleet: &Fleet, star: &Star, speed: f32) -> Travel {
        let drive = self.route_drive(fleet, star.id);
        let interdicted = drive != RouteDrive::Instant
            && star
                .planets
                .iter()
                .filter_map(|id| self.planets[id].colony_id)
                .map(|id| &self.colonies[&id])
                .any(|col| col.owner != fleet.owner && col.buildings.contains("warp_interdictor"));
        Travel {
            target: star.position,
            step: drive.step(speed),
            interdicted,
            drive,
        }
    }

    fn gate_site(&self, owner: EmpireId, star: StarId) -> bool {
        self.stars[&star].planets.iter().any(|p| {
            self.outposts.get(p) == Some(&owner)
                || self.planets[p]
                    .colony_id
                    .is_some_and(|id| self.colonies[&id].owner == owner)
        })
    }

    pub(crate) fn route_drive(&self, fleet: &Fleet, destination: StarId) -> RouteDrive {
        let origin = match fleet.location {
            FleetLocation::Orbiting(at) => at,
            FleetLocation::InTransit {
                origin,
                destination: current,
            } => {
                if fleet.position != self.stars[&origin].position {
                    return if fleet.jump_lane && current == destination {
                        RouteDrive::JumpLane
                    } else {
                        RouteDrive::Ordinary
                    };
                }
                origin
            }
        };
        if origin == destination {
            return RouteDrive::Ordinary;
        }
        if self.known_wormhole(fleet.owner, origin) == Some(destination) {
            return RouteDrive::Instant;
        }
        let tech = &self.empires[&fleet.owner].known_techs;
        if (tech.contains("star_gate") || tech.contains("jump_gate"))
            && self.gate_site(fleet.owner, origin)
            && self.gate_site(fleet.owner, destination)
        {
            if tech.contains("star_gate") {
                RouteDrive::Instant
            } else {
                RouteDrive::JumpLane
            }
        } else {
            RouteDrive::Ordinary
        }
    }

    pub(crate) fn travel_turns(&self, fleet: &Fleet, star: &Star, speed: f32) -> u32 {
        self.travel(fleet, star, speed).turns(fleet.position)
    }

    /// Time for this individual ship to leave its group on a settlement mission.
    pub fn settler_eta_turns(
        &self,
        c: &ContentRegistry,
        ship: ShipId,
        star: StarId,
    ) -> Option<u32> {
        let mut group = self.fleet_of(ship)?.clone();
        group.ships = vec![ship];
        let (speed, _) = self.fleet_stats(c, &group).ok()?;
        Some(self.travel_turns(&group, self.stars.get(&star)?, speed))
    }
}
