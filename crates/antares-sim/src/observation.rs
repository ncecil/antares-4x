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
