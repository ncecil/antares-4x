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
    /// Exploration, galactic lore and contact with a local owner disclose a name.
    /// Knowing the name alone does not supply a planet survey.
    pub fn star_name(&self, c: &ContentRegistry, observer: EmpireId, id: StarId) -> Option<&str> {
        let star = self.stars.get(&id)?;
        let empire = self.empires.get(&observer)?;
        (self.charted(observer, id)
            || self.lore(c, observer)
            || star.planets.iter().any(|p| {
                self.planet_banner(*p).is_some_and(|(owner, _)| {
                    owner == observer || empire.visible_empires.contains(&owner)
                })
            }))
        .then_some(star.name.as_str())
    }
    fn planet_banner(&self, planet: PlanetId) -> Option<(EmpireId, bool)> {
        self.planets
            .get(&planet)?
            .colony_id
            .and_then(|col| self.colonies.get(&col))
            .map(|col| (col.owner, col.outpost))
            .or_else(|| self.outposts.get(&planet).map(|owner| (*owner, true)))
    }
    /// A contacted ruler discloses their banner without revealing the planet survey.
    pub fn visible_star_banners<'a>(
        &'a self,
        c: &ContentRegistry,
        viewer: EmpireId,
        star: &'a Star,
    ) -> impl Iterator<Item = (EmpireId, bool)> + 'a {
        let empire = self.empires.get(&viewer);
        let lore = empire.is_some() && self.lore(c, viewer);
        star.planets.iter().filter_map(move |id| {
            let empire = empire?;
            self.planet_banner(*id).filter(|(owner, _)| {
                lore || *owner == viewer || empire.visible_empires.contains(owner)
            })
        })
    }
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
    pub fn charted(&self, owner: EmpireId, star: StarId) -> bool {
        self.empires.get(&owner).is_some_and(|e| {
            e.explored_stars.contains(&star)
                || self
                    .stars
                    .get(&star)
                    .is_some_and(|s| s.planets.iter().any(|p| e.surveys.contains_key(p)))
        })
    }
    pub(crate) fn record_surveys(&mut self, c: &ContentRegistry) {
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
        for e in self.empires.values().filter(|e| self.lore(c, e.id)) {
            sites.extend(self.stars.keys().map(|star| (e.id, *star)));
        }
        for (owner, star) in sites {
            self.record_system_survey(owner, star);
        }
    }
    pub(crate) fn record_system_survey(&mut self, owner: EmpireId, star: StarId) {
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

impl GameState {
    /// A mixed fleet only exposes the ships which the observer can detect.
    pub fn detected_ships(&self, c: &ContentRegistry, owner: EmpireId, f: &Fleet) -> Vec<ShipId> {
        let Some(observer) = self.empires.get(&owner) else {
            return vec![];
        };
        if f.owner == owner || observer.race(c).trait_levels[27] > 0 {
            return f.ships.clone();
        }
        if let Some(force) = self.monsters.forces.get(&f.owner)
            && force.stationary_guard()
        {
            return if observer.explored_stars.contains(&force.star) {
                f.ships.clone()
            } else {
                Vec::new()
            };
        }
        let cloaked_race = self
            .empires
            .get(&f.owner)
            .is_some_and(|e| e.race(c).trait_levels[28] > 0);
        let base = if observer.known_techs.contains("sensors") {
            9
        } else if observer.known_techs.contains("neutron_scanner") {
            6
        } else if observer.known_techs.contains("tachyon_scanner") {
            4
        } else {
            2
        };
        let detection = |pos, bonus| {
            let pc = (distance(pos, f.position) / PARSECS_TO_WORLD).ceil() as i32;
            if pc == 0 { 1000 } else { base + bonus - pc }
        };
        let colonies = self
            .colonies
            .values()
            .filter(|v| v.owner == owner)
            .map(|col| {
                let bonus = 2 * i32::from(col.buildings.contains("star_base"))
                    + 4 * i32::from(col.buildings.contains("battlestation"))
                    + 6 * i32::from(col.buildings.contains("star_fortress"));
                detection(self.stars[&col.star_id].position, bonus)
            });
        let outposts = self
            .outposts
            .iter()
            .filter(|(_, emp)| **emp == owner)
            .map(|(p, _)| detection(self.stars[&self.planets[p].star_id].position, 0));
        let vessels = self.fleets.values().filter(|v| v.owner == owner).map(|v| {
            let bonus = v.ships.iter().any(|s| {
                self.ships[s]
                    .fitted
                    .as_ref()
                    .is_some_and(|fit| fit.fit.specials.iter().any(|s| s == "battle_scanner"))
            });
            detection(v.position, 2 * i32::from(bonus))
        });
        let seen = colonies
            .chain(outposts)
            .chain(vessels)
            .max()
            .unwrap_or(-300);
        f.ships
            .iter()
            .copied()
            .filter(|id| {
                let Some(ship) = self.combat_ship(*id) else {
                    return false;
                };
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
                let concealment = if hidden || cloaked_race {
                    500
                } else if !f.returning && matches!(f.location, FleetLocation::InTransit { .. }) {
                    -(hull as i32)
                } else {
                    0
                };
                concealment <= seen
            })
            .collect()
    }
}
