use crate::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RouteDrive {
    Ordinary,
    JumpLane,
    Instant,
}

impl RouteDrive {
    pub(crate) fn step(self, speed: f32) -> f32 {
        match self {
            Self::Instant => f32::INFINITY,
            Self::JumpLane => (speed + 3.) * PARSECS_TO_WORLD,
            Self::Ordinary => speed * PARSECS_TO_WORLD,
        }
    }
}

impl GameState {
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
        let drive = self.route_drive(fleet, star.id);
        if drive == RouteDrive::Instant {
            return 1;
        }
        (distance(fleet.position, star.position) / drive.step(speed)).ceil() as u32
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
