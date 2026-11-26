//! Orion, guarded planets and wormhole endpoints share the map generation stream.
use super::generation::Generated;
use super::placement::{Layout, squared};
use super::*;
use crate::content::WorldRules;

impl Generated {
    pub fn prepare_orion(&mut self, layout: Layout, homes: &[StarId]) -> Result<(), GalaxyError> {
        let center = [layout.width / 2 + 21, layout.height / 2 + 21];
        let eligible = |id: &StarId| !homes.contains(id) && !self.protected_food.contains(id);
        let mut nearby = Vec::new();
        let mut seen = BTreeSet::new();
        for radius in 4..8 {
            for &id in self.stars.keys().filter(|s| eligible(s)) {
                let d = ((squared(self.sites[id.0 as usize].xy, center) as f64).sqrt() / 30.).ceil()
                    as i32;
                if d < radius && seen.insert(id) {
                    nearby.push((d, id));
                }
            }
            if nearby.len() >= 4 {
                break;
            }
        }
        nearby.resize(self.sites.len(), (-1, StarId(0)));
        super::placement::sort_ranges(&mut nearby, true);
        nearby.retain(|(d, _)| *d > 0);
        let id = if nearby.len() > 1 {
            nearby[self.rng.index(nearby.len())].1
        } else {
            (0..4096)
                .map(|_| StarId(self.rng.index(self.stars.len()) as u32))
                .find(eligible)
                .ok_or(GalaxyError::NoOrionSite {
                    stars: self.stars.len(),
                    empires: homes.len(),
                })?
        };
        let origin = StarId(0);
        let original = self.sites[0].xy;
        self.sites[0].xy = self.sites[id.0 as usize].xy;
        self.sites[id.0 as usize].xy = original;
        for site in [origin, id] {
            self.stars.get_mut(&site).unwrap().position =
                self.sites[site.0 as usize].xy.map(|v| v as f32 * 2.);
        }
        let star = self.stars.get_mut(&origin).unwrap();
        star.name = "Orion".into();
        let mut chosen = None;
        for orbit in 3..5 {
            if star.planets.iter().any(|p| self.planets[p].orbit == orbit)
                && self.rng.roll(usize::from(orbit - 1)) == 1
            {
                chosen = Some(orbit);
            }
        }
        let orbit = chosen.unwrap_or_else(|| 2 + self.rng.index(3) as u8);
        if star.class == StarClass::BlackHole {
            star.class = StarClass::ALL[self.rng.index(6)];
            self.sites[0].class = star.class;
        }
        let mut world = None;
        for id in &star.planets {
            let p = self.planets.get_mut(id).unwrap();
            if p.orbit == orbit {
                world = Some(*id);
            } else {
                p.body = Body::AsteroidBelt;
                p.special = Special::None;
            }
        }
        let pid = if let Some(id) = world {
            id
        } else {
            let id = PlanetId(next_id(&mut self.next_planet)?);
            star.planets.push(id);
            id
        };
        self.planets.insert(
            pid,
            Planet {
                id: pid,
                star_id: origin,
                orbit,
                body: Body::Planet,
                climate: PlanetClimate::Gaia,
                size: PlanetSize::Huge,
                gravity: Gravity::Normal,
                richness: MineralRichness::UltraRich,
                variant: 0,
                special: Special::Orion,
                colony_id: None,
                soil_enriched: false,
                terraform_count: 0,
            },
        );
        star.planets.sort_by_key(|p| self.planets[p].orbit);
        Ok(())
    }

    fn special_kind(&self, star: StarId) -> usize {
        if let Some((_, kind)) = self.discoveries.iter().find(|(s, _)| *s == star) {
            return *kind;
        }
        self.stars[&star]
            .planets
            .iter()
            .find_map(|p| {
                Some(match self.planets[p].special {
                    Special::Gold => 4,
                    Special::Gems => 5,
                    Special::Natives => 6,
                    Special::Artifacts => 10,
                    Special::Orion => 11,
                    _ => return None,
                })
            })
            .unwrap_or(0)
    }

    pub fn guards(
        &mut self,
        layout: Layout,
        homes: &[StarId],
        w: &WorldRules,
    ) -> Vec<(StarId, &'static str)> {
        let mut pool: Vec<_> = self
            .stars
            .values()
            .filter(|s| {
                s.id.0 != 0
                    && !homes.contains(&s.id)
                    && !self.protected_food.contains(&s.id)
                    && !s.planets.is_empty()
                    && s.class != StarClass::BlackHole
            })
            .map(|s| s.id)
            .collect();
        let area = squared(
            [
                layout.width * 10 / layout.scale,
                layout.height * 10 / layout.scale,
            ],
            [0, 0],
        );
        let mut chosen: Vec<StarId> = vec![];
        for _ in 0..self.guardians.min(pool.len()) {
            let minimum = area / (2 * chosen.len()).max(1) as i64;
            let Some(i) = (0..251).map(|_| self.rng.index(pool.len())).find(|&i| {
                chosen.iter().all(|s| {
                    squared(
                        self.sites[s.0 as usize].xy,
                        self.sites[pool[i].0 as usize].xy,
                    ) >= minimum
                })
            }) else {
                break;
            };
            chosen.push(pool.remove(i));
        }
        // Some packs also assign a guardian directly as a system special.
        chosen.extend(
            self.discoveries
                .iter()
                .filter(|(s, k)| *k == 9 && !self.stars[s].planets.is_empty())
                .map(|(s, _)| *s),
        );
        chosen.sort_unstable_by(|a, b| b.cmp(a));
        chosen.dedup();
        let mut forces = vec![];
        for id in chosen {
            let kind = self.rng.index(5);
            let planets = &self.stars[&id].planets;
            let pid = planets[self.rng.index(planets.len())];
            self.rng.roll(5);
            let p = self.planets.get_mut(&pid).unwrap();
            let lower = if matches!(kind, 0 | 2) { 2 } else { 3 };
            p.size = PlanetSize::ALL[(p.size as usize).max(lower + self.rng.index(5 - lower))];
            p.richness = MineralRichness::ALL[(p.richness as usize).max(3 + self.rng.index(2))];
            if !matches!(kind, 0 | 3) {
                p.climate = PlanetClimate::ALL[(p.climate as usize).max(8 + self.rng.index(2))];
            } else if p.body != Body::Planet {
                p.climate = PlanetClimate::ALL[(p.climate as usize).max(self.rng.index(10))];
            }
            p.body = Body::Planet;
            let excluded = match kind {
                2 => 0xa96,
                3 => 0xf4e,
                _ => 2,
            };
            let special = self.special_kind(id);
            let replace = excluded & (1u32 << special) != 0;
            if replace || !matches!(special, 4..=7 | 10) {
                self.discoveries.retain(|(s, _)| *s != id);
                self.splinters.remove(&id);
                if replace {
                    for p in planets {
                        self.planets.get_mut(p).unwrap().special = Special::None;
                    }
                }
                self.assign_special(id, layout.tier, excluded, w);
            }
            forces.push((
                id,
                [
                    "space_amoeba",
                    "space_crystal",
                    "space_dragon",
                    "space_eel",
                    "space_hydra",
                ][kind],
            ));
        }
        self.rng.roll(5);
        forces
    }

    pub fn routes(&mut self, layout: Layout, homes: &[StarId]) -> BTreeMap<StarId, StarId> {
        let mut unavailable: BTreeSet<_> = self
            .stars
            .values()
            .filter(|s| {
                homes.contains(&s.id)
                    || s.class == StarClass::BlackHole
                    || self.special_kind(s.id) != 0
            })
            .map(|s| s.id)
            .collect();
        let mut routes = BTreeMap::new();
        for _ in 0..self.wormholes {
            let Some(start) = (0..201)
                .map(|_| StarId(self.rng.roll(self.sites.len() - 1) as u32))
                .find(|s| !unavailable.contains(s) && !self.stars[s].planets.is_empty())
            else {
                continue;
            };
            unavailable.insert(start);
            let mut ends: Vec<_> = self
                .stars
                .values()
                .filter(|s| {
                    !unavailable.contains(&s.id)
                        && squared(
                            self.sites[s.id.0 as usize].xy,
                            self.sites[start.0 as usize].xy,
                        ) > ((3 + layout.tier) as i64 * 30).pow(2)
                })
                .take(19)
                .map(|s| (!s.planets.is_empty()).then_some(s.id))
                .collect();
            if ends.iter().all(Option::is_none) {
                continue;
            }
            let count = ends.len();
            ends.push(None);
            for _ in 0..count * 5 / 3 {
                let a = self.rng.roll(count);
                let b = self.rng.roll(count);
                if ends[a].is_some() && ends[b].is_some() {
                    ends.swap(a, b);
                }
            }
            let mut replacements = 1;
            let mut exit = None;
            for s in ends.into_iter().flatten() {
                if self.rng.roll(replacements) == 1 {
                    exit = Some(s);
                    replacements += 1;
                }
            }
            if let Some(end) = exit {
                unavailable.insert(end);
                routes.insert(start, end);
                routes.insert(end, start);
            }
        }
        routes
    }
}
