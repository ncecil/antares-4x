//! Starting systems and their first colonization targets.
use super::generation::{Generated, MapRandom, draw_class};
use super::placement::{Layout, squared};
use super::*;

impl Generated {
    pub fn choose_homes(&mut self, layout: Layout, players: usize) -> Option<Vec<StarId>> {
        let initial = players + if players > 6 { layout.tier } else { 0 };
        for divisor in initial..=initial + 4 {
            let span =
                [layout.width, layout.height].map(|d| d * layout.scale / (divisor as i32 * 10));
            let separation = squared(span, [0, 0]).max(15000);
            let mut selected = None;
            let mut replacements = 1;
            for root in 1..self.sites.len() {
                let mut group = vec![root];
                for next in 1..self.sites.len() {
                    if next != root
                        && group
                            .iter()
                            .all(|&i| squared(self.sites[i].xy, self.sites[next].xy) >= separation)
                    {
                        group.push(next);
                    }
                }
                if group.len() >= players && self.rng.roll(replacements) == 1 {
                    replacements += 1;
                    selected = Some(group);
                }
            }
            if let Some(mut group) = selected {
                self.rng.swap_draws(&mut group, 4);
                group.truncate(players);
                self.rng.swap_draws(&mut group, 100);
                return Some(group.into_iter().map(|i| StarId(i as u32)).collect());
            }
        }
        None
    }
    fn habitable(&self, star: StarId) -> bool {
        self.stars[&star]
            .planets
            .iter()
            .any(|p| self.planets[p].body == Body::Planet)
    }
    fn set_class(&mut self, id: StarId, class: StarClass) {
        self.sites[id.0 as usize].class = class;
        self.stars.get_mut(&id).unwrap().class = class;
    }
    fn reroll_class(
        &mut self,
        id: StarId,
        c: &ContentRegistry,
        accept: impl Fn(StarClass) -> bool,
    ) -> Result<(), GalaxyError> {
        if accept(self.stars[&id].class) {
            return Ok(());
        }
        let class = (0..4096)
            .map(|_| draw_class(&mut self.rng, &c.worlds, self.age))
            .find(|&k| accept(k))
            .ok_or(CommandError::Order(
                "No eligible home star in the stellar table",
            ))?;
        self.set_class(id, class);
        Ok(())
    }
    fn prepare_home(
        &mut self,
        c: &ContentRegistry,
        home: StarId,
        race: &Race,
    ) -> Result<PlanetId, GalaxyError> {
        let w = &c.worlds;
        self.reroll_class(home, c, |k| k != StarClass::BlackHole)?;
        while self.stars[&home]
            .planets
            .iter()
            .filter(|p| self.planets[p].body == Body::Planet)
            .count()
            < 2
        {
            let orbit = self.rng.index(5);
            self.add_world(home, orbit, false, w)?;
        }
        let climate = if race.aquatic {
            PlanetClimate::Ocean
        } else {
            PlanetClimate::Terran
        };
        let candidate = self.stars[&home]
            .planets
            .iter()
            .copied()
            .find(|p| self.planets[p].climate == climate);
        let pid = if let Some(p) = candidate {
            p
        } else {
            let groups = &w.normal_climate[climate as usize];
            self.reroll_class(home, c, |k| {
                k != StarClass::BlackHole
                    && w.planet_group[k as usize].iter().any(|&g| groups[g] > 0)
            })?;
            let ids = &self.stars[&home].planets;
            let p = ids[self.rng.index(ids.len())];
            self.rng.index(groups.iter().filter(|&&w| w > 0).count());
            p
        };
        for id in &self.stars[&home].planets {
            self.planets.get_mut(id).unwrap().special = Special::None;
        }
        self.discoveries.retain(|(site, _)| *site != home);
        self.splinters.remove(&home);
        if race.rich_home || race.trait_levels[15] == -1 {
            let target = if race.rich_home { 3 } else { 1 };
            self.reroll_class(home, c, |k| {
                (k as usize) < 5 && w.minerals.iter().any(|row| row[k as usize] == target)
            })?;
        }
        let p = self.planets.get_mut(&pid).unwrap();
        p.body = Body::Planet;
        p.climate = climate;
        Ok(pid)
    }
    fn neighbor(
        &mut self,
        c: &ContentRegistry,
        home: StarId,
        homes: &[StarId],
    ) -> Result<bool, GalaxyError> {
        let pos = self.sites[home.0 as usize].xy;
        let eligible = |&id: &StarId| id != home && id.0 != 0;
        let d = |id: StarId| squared(self.sites[id.0 as usize].xy, pos);
        if self
            .stars
            .keys()
            .copied()
            .filter(eligible)
            .any(|id| d(id) <= 120 * 120 && self.habitable(id))
        {
            return Ok(true);
        }
        let mut neighbors: Vec<_> = self
            .stars
            .keys()
            .map(|&s| {
                if eligible(&s) {
                    (((d(s) as f64).sqrt() / 30.).ceil() as i32, s)
                } else {
                    (i32::MAX, s)
                }
            })
            .collect();
        super::placement::sort_ranges(&mut neighbors, false);
        let Some(id) = neighbors
            .into_iter()
            .find_map(|(range, s)| (range != i32::MAX && !homes.contains(&s)).then_some(s))
        else {
            return Ok(false);
        };
        if !self.habitable(id) {
            self.set_class(id, StarClass::Red);
            let size = match self.rng.index(10) {
                0..3 => 0,
                3..7 => 1,
                _ => 2,
            };
            let s = self.stars.get_mut(&id).unwrap();
            s.appearance = Some([size, self.rng.index(3) as u8]);
            for p in s.planets.drain(..) {
                self.planets.remove(&p);
            }
            for _ in 0..2 {
                let orbit = self.free_orbit(id, &c.worlds);
                self.add_world(id, orbit, false, &c.worlds)?;
            }
        }
        let p = &mut self.sites[id.0 as usize].xy;
        loop {
            let dx = pos[0] - p[0];
            let dy = pos[1] - p[1];
            let max = dx.abs().max(dy.abs());
            if max == 0 {
                return Ok(false);
            }
            p[0] += 10 * dx / max;
            p[1] += 10 * dy / max;
            if squared(*p, pos) <= 120 * 120 {
                break;
            }
        }
        self.stars.get_mut(&id).unwrap().position = p.map(|v| v as f32 * 2.);
        Ok(true)
    }
    pub fn prepare_starts(
        &mut self,
        c: &ContentRegistry,
        homes: &[StarId],
        races: &[&Race],
    ) -> Result<Option<Vec<PlanetId>>, GalaxyError> {
        let mut order: Vec<_> = (0..homes.len()).collect();
        order.sort_by_key(|&i| homes[i]);
        let mut planets = vec![PlanetId(0); homes.len()];
        for &i in &order {
            planets[i] = self.prepare_home(c, homes[i], races[i])?;
            if !self.neighbor(c, homes[i], homes)? {
                return Ok(None);
            }
        }
        let mut replacements = vec![];
        for i in order {
            if races[i].diet == Diet::Lithovore {
                continue;
            }
            let home = homes[i];
            let pos = self.sites[home.0 as usize].xy;
            let mut empty = None;
            let mut supplied = false;
            for (&id, s) in &self.stars {
                if id == home || id.0 == 0 || squared(pos, self.sites[id.0 as usize].xy) > 180 * 180
                {
                    continue;
                }
                if !self.habitable(id) {
                    if s.class != StarClass::BlackHole {
                        empty = Some(id);
                    }
                // The reference counts food on any occupied orbit once the system has land.
                } else if s
                    .planets
                    .iter()
                    .any(|p| self.planets[p].climate.supports_farming())
                {
                    self.protected_food.insert(id);
                    supplied = true;
                    break;
                } else {
                    replacements.extend(s.planets.iter().copied());
                }
            }
            if supplied {
                continue;
            }
            let (id, orb) = if let Some(s) = empty {
                (s, self.rng.index(5))
            } else if !replacements.is_empty() {
                let p = &self.planets[&replacements[self.rng.index(replacements.len())]];
                (p.star_id, p.orbit as usize)
            } else {
                return Ok(None);
            };
            if self.stars[&id].class as usize >= 5 {
                let class = StarClass::ALL[self.rng.index(5)];
                self.set_class(id, class);
            }
            self.protected_food.insert(id);
            let previous = self.stars[&id]
                .planets
                .iter()
                .map(|p| &self.planets[p])
                .find(|p| p.orbit as usize == orb)
                .map(|p| p.special);
            let pid = self.add_world(id, orb, true, &c.worlds)?;
            if let Some(special) = previous {
                self.planets.get_mut(&pid).unwrap().special = special;
            }
        }
        Ok(Some(planets))
    }
}

pub(super) fn generate(
    c: &ContentRegistry,
    config: &GalaxyConfig,
    layout: Layout,
    age: usize,
    difficulty: Difficulty,
    races: &[&Race],
) -> Result<(Generated, Vec<StarId>, Vec<PlanetId>), GalaxyError> {
    if races.len() >= layout.count {
        return Err(GalaxyError::NoOrionSite {
            stars: layout.count,
            empires: races.len(),
        });
    }
    let seed = (config.seed ^ (config.seed >> 32)) as u32;
    let mut rng = MapRandom(seed);
    for attempt in 0..64 {
        let Some(mut g) = Generated::raw(c, layout, age, difficulty, seed, &mut rng, attempt == 0)
        else {
            break;
        };
        if let Some(homes) = g.choose_homes(layout, races.len())
            && let Some(planets) = g.prepare_starts(c, &homes, races)?
        {
            return Ok((g, homes, planets));
        }
        rng = g.rng;
    }
    Err(GalaxyError::TooCrowded(config.size_id.clone()))
}
