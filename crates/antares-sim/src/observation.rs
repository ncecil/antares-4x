use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Survey {
    pub turn: u32,
    pub planet: Planet,
    pub owner: Option<EmpireId>,
    pub outpost: bool,
}
impl Survey {
    pub fn eligible(&self, owner: EmpireId, outpost: bool) -> bool {
        (outpost || self.planet.body == Body::Planet)
            && (self.owner.is_none() || self.outpost && self.owner == Some(owner) && !outpost)
    }
}
impl GameState {
    pub fn observes_system(&self, owner: EmpireId, star: StarId) -> bool {
        self.colonies
            .values()
            .any(|col| col.owner == owner && col.star_id == star)
            || self
                .outposts
                .iter()
                .any(|(p, e)| *e == owner && self.planets[p].star_id == star)
            || self
                .fleets
                .values()
                .any(|f| f.owner == owner && f.location == FleetLocation::Orbiting(star))
    }
    fn observe_planet(&self, p: &Planet) -> Survey {
        Survey {
            turn: self.turn,
            planet: p.clone(),
            owner: p
                .colony_id
                .map(|id| self.colonies[&id].owner)
                .or_else(|| self.outposts.get(&p.id).copied()),
            outpost: self.outposts.contains_key(&p.id),
        }
    }
    pub fn planet_survey(&self, owner: EmpireId, id: PlanetId) -> Option<Survey> {
        let p = self.planets.get(&id)?;
        let e = self.empires.get(&owner)?;
        if self.observes_system(owner, p.star_id) {
            Some(self.observe_planet(p))
        } else {
            e.surveys.get(&id).cloned()
        }
    }
    pub(crate) fn record_surveys(&mut self) {
        let mut sites: BTreeSet<_> = self
            .colonies
            .values()
            .map(|col| (col.owner, col.star_id))
            .collect();
        sites.extend(
            self.outposts
                .iter()
                .map(|(p, e)| (*e, self.planets[p].star_id)),
        );
        sites.extend(self.fleets.values().filter_map(|f| match f.location {
            FleetLocation::Orbiting(s) => Some((f.owner, s)),
            _ => None,
        }));
        for (owner, star) in sites {
            for id in &self.stars[&star].planets {
                let survey = self.observe_planet(&self.planets[id]);
                self.empires
                    .get_mut(&owner)
                    .unwrap()
                    .surveys
                    .insert(*id, survey);
            }
        }
    }
}

impl GameState {
    /// A mixed fleet only exposes the ships which the observer can detect.
    pub fn detected_ships(&self, c: &ContentRegistry, owner: EmpireId, f: &Fleet) -> Vec<ShipId> {
        let Some(observer) = self.empires.get(&owner) else {
            return vec![];
        };
        if f.owner == owner || observer.race(c).trait_levels[27] > 0 {
            return f.ships.clone();
        }
        let other = &self.empires[&f.owner];
        if other.race(c).trait_levels[28] > 0 {
            return vec![];
        }
        let separation = self
            .supply_stars(owner)
            .iter()
            .map(|star| distance(self.stars[star].position, f.position))
            .chain(
                self.fleets
                    .values()
                    .filter(|v| v.owner == owner)
                    .map(|v| distance(v.position, f.position)),
            )
            .fold(f32::INFINITY, f32::min)
            / PARSECS_TO_WORLD;
        let radar = 2 + i32::from(observer.known_techs.contains("tachyon_scanner"));
        f.ships
            .iter()
            .copied()
            .filter(|id| {
                let ship = &self.ships[id];
                let hidden = ship.fitted.as_ref().is_some_and(|fit| {
                    fit.fit.specials.iter().any(|s| {
                        matches!(
                            s.as_str(),
                            "phasing_cloak" | "cloaking_device" | "stealth_field"
                        )
                    })
                });
                let hull = c
                    .equipment
                    .classes
                    .iter()
                    .position(|h| {
                        h.id.eq_ignore_ascii_case(&c.hulls[&ship.hull_id].hull_class)
                    })
                    .unwrap_or(0);
                !hidden && separation <= (radar + hull.min(5) as i32) as f32
            })
            .collect()
    }
}
