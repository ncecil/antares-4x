//! Generate all positions before populating the systems. Placement retries share
//! the map random stream with satellite generation, home selection and repairs.
use super::placement::{self, Layout, Site};
use super::*;
use crate::content::WorldRules;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MapRandom(pub u32);
impl MapRandom {
    pub fn roll(&mut self, n: usize) -> usize {
        let n = n as u32;
        let bucket = u32::MAX / n;
        loop {
            self.0 = self.0.wrapping_mul(0x41c64e6d).wrapping_add(0x3039);
            if self.0 < bucket * n {
                return (self.0 / bucket + 1) as usize;
            }
        }
    }
    pub fn index(&mut self, n: usize) -> usize {
        self.roll(n) - 1
    }
    pub fn choice(&mut self, weights: &[usize]) -> Option<usize> {
        let sum = weights.iter().sum();
        if sum == 0 {
            return None;
        }
        let mut pick = self.roll(sum);
        weights.iter().position(|&w| {
            if pick <= w {
                true
            } else {
                pick -= w;
                false
            }
        })
    }
    pub fn swap_draws<T>(&mut self, v: &mut [T], n: usize) {
        for _ in 0..n {
            let a = self.index(v.len());
            let b = self.index(v.len());
            v.swap(a, b);
        }
    }
}
pub(super) fn draw_class(r: &mut MapRandom, w: &WorldRules, age: usize) -> StarClass {
    let weights = std::array::from_fn::<_, 7, _>(|i| {
        if i == 6 {
            w.black_hole_weights[age]
        } else {
            w.stellar_weights[i][age]
        }
    });
    StarClass::ALL[r.choice(&weights).expect("validated stellar weights")]
}

pub(super) struct Generated {
    pub sites: Vec<Site>,
    pub stars: BTreeMap<StarId, Star>,
    pub planets: BTreeMap<PlanetId, Planet>,
    pub discoveries: Vec<(StarId, usize)>,
    pub wormholes: usize,
    pub clouds: Vec<([i32; 2], usize)>,
    pub rng: MapRandom,
    pub next_planet: u32,
    pub age: usize,
    heroes: usize,
    pub protected_food: BTreeSet<StarId>,
    pub companion: bool,
    pub guardians: usize,
    pub splinters: BTreeMap<StarId, PlanetId>,
}
impl Generated {
    fn satellite(
        &mut self,
        id: StarId,
        orbit: usize,
        kind: Body,
        companion: bool,
        food: bool,
        w: &WorldRules,
    ) -> Result<PlanetId, GalaxyError> {
        let star = self.stars.get_mut(&id).unwrap();
        let spectral = star.class as usize;
        let roll = self.rng.roll(10);
        let size = w.size_threshold.partition_point(|&n| n < roll);
        let minerals = w.minerals[self.rng.index(10)][spectral];
        let group = orbit
            .checked_sub(if companion { 2 } else { 0 })
            .map_or(0, |o| w.planet_group[spectral][o]);
        let climates = if self.age == 2 {
            &w.old_climate
        } else {
            &w.normal_climate
        };
        let weights = climates.map(|row| row[group]);
        let climate = if food {
            let choices: Vec<_> = (0..weights.len())
                .filter(|&i| weights[i] > 0 && PlanetClimate::ALL[i].supports_farming())
                .collect();
            match choices.as_slice() {
                [] => {
                    return Err(
                        CommandError::Order("Climate table cannot supply a farming world").into(),
                    );
                }
                [i] => *i,
                _ => loop {
                    let i = self.rng.choice(&weights).unwrap();
                    if PlanetClimate::ALL[i].supports_farming() {
                        break i;
                    }
                },
            }
        } else {
            self.rng.choice(&weights).unwrap()
        };
        let existing = star
            .planets
            .iter()
            .copied()
            .find(|p| self.planets[p].orbit as usize == orbit);
        let pid = if let Some(p) = existing {
            p
        } else {
            let p = PlanetId(self.next_planet);
            next_id(&mut self.next_planet)?;
            star.planets.push(p);
            p
        };
        self.planets.insert(
            pid,
            Planet {
                id: pid,
                star_id: id,
                orbit: orbit as u8,
                body: kind,
                climate: PlanetClimate::ALL[climate],
                size: PlanetSize::ALL[size],
                richness: MineralRichness::ALL[minerals],
                gravity: [Gravity::Low, Gravity::Normal, Gravity::High][w.gravity[minerals][size]],
                variant: self.rng.index(3) as u8,
                special: Special::None,
                colony_id: None,
                soil_enriched: false,
                terraform_count: 0,
            },
        );
        star.planets.sort_by_key(|p| self.planets[p].orbit);
        Ok(pid)
    }

    pub(super) fn add_world(
        &mut self,
        id: StarId,
        orbit: usize,
        food: bool,
        w: &WorldRules,
    ) -> Result<PlanetId, GalaxyError> {
        self.satellite(id, orbit, Body::Planet, self.companion, food, w)
    }

    pub(super) fn free_orbit(&mut self, id: StarId, w: &WorldRules) -> usize {
        let weights = w.orbit_weight.map(|row| row[self.age]);
        loop {
            let orbit = self.rng.choice(&weights).unwrap();
            if self.stars[&id]
                .planets
                .iter()
                .all(|p| self.planets[p].orbit as usize != orbit)
            {
                return orbit;
            }
        }
    }
    fn add_satellite(
        &mut self,
        id: StarId,
        companion: &mut bool,
        w: &WorldRules,
    ) -> Result<(), GalaxyError> {
        let orbit = self.free_orbit(id, w);
        loop {
            let draw = self.rng.index(10);
            let kind = match w.satellite_type[draw][orbit] {
                4 if self.rng.roll(100) <= 10 && draw == 1 && orbit == 0 => {
                    *companion = true;
                    return Ok(());
                }
                1 | 4 => Body::AsteroidBelt,
                2 if orbit == 0 => continue,
                2 => Body::GasGiant,
                _ => Body::Planet,
            };
            self.satellite(id, orbit, kind, *companion, false, w)?;
            return Ok(());
        }
    }
    fn special(&mut self, id: StarId, tier: usize, difficulty: Difficulty, w: &WorldRules) {
        if self.rng.roll(100) > w.no_special_percent {
            self.assign_special(id, tier, 0, w);
        }
        // The separate guardian-count roll follows every eligible system, even with no special.
        let threshold = match difficulty {
            Difficulty::Hard => 8,
            Difficulty::Impossible => 12,
            _ => 5,
        };
        self.guardians += usize::from(self.rng.index(100) < threshold);
    }

    pub(super) fn assign_special(
        &mut self,
        id: StarId,
        tier: usize,
        excluded: u32,
        w: &WorldRules,
    ) -> Option<usize> {
        let ids = &self.stars[&id].planets;
        let eligible = |k, p: &Planet| {
            p.special == Special::None
                && p.body == Body::Planet
                && (k != 10 || p.climate.supports_farming())
                && (!matches!(k, 6 | 7) || p.climate.supports_farming() && p.size as usize >= 2)
        };
        let mut weights = w.special_weights;
        for (i, weight) in weights.iter_mut().enumerate() {
            if i == 0 || excluded & (1 << i) != 0 {
                *weight = 0;
            }
        }
        if self.heroes > tier + 2 {
            weights[8] = 0;
        }
        for k in [6, 7, 10] {
            if !ids.iter().any(|p| eligible(k, &self.planets[p])) {
                weights[k] = 0;
            }
        }
        for _ in 0..101 {
            let Some(k) = self.rng.choice(&weights) else {
                break;
            };
            match k {
                1 if self.wormholes < 4 * (tier + 1) => self.wormholes += 1,
                2 | 3 | 8 | 9 => {
                    self.discoveries.push((id, k));
                    self.heroes += usize::from(k == 8);
                }
                4 | 5 | 6 | 7 | 10 => {
                    let candidates: Vec<_> = ids
                        .iter()
                        .copied()
                        .filter(|p| eligible(k, &self.planets[p]))
                        .collect();
                    if candidates.is_empty() {
                        continue;
                    }
                    let planet = candidates[self.rng.index(candidates.len())];
                    if k == 7 {
                        self.discoveries.push((id, k));
                        self.splinters.insert(id, planet);
                    } else {
                        self.planets.get_mut(&planet).unwrap().special = match k {
                            4 => Special::Gold,
                            5 => Special::Gems,
                            6 => Special::Natives,
                            _ => Special::Artifacts,
                        };
                    }
                }
                _ => continue,
            }
            return Some(k);
        }
        None
    }

    pub fn raw(
        c: &ContentRegistry,
        layout: Layout,
        age: usize,
        difficulty: Difficulty,
        seed: u32,
        rng: &mut MapRandom,
        first: bool,
    ) -> Option<Self> {
        let w = &c.worlds;
        let mut positioned = None;
        for attempt in 1..=255 {
            let mut names: Vec<_> = (0..w.placement_name_widths.len()).collect();
            let n = names.len();
            rng.swap_draws(&mut names, n);
            if attempt == 1 && first {
                *rng = MapRandom(seed);
            }
            let clouds = placement::clouds(rng, layout);
            if let Some(sites) = layout.place(rng, w, age, &names, attempt, None) {
                positioned = Some((sites, clouds, names, attempt));
                break;
            }
        }
        let (sites, clouds, names, attempt) = positioned?;
        let stars = sites
            .iter()
            .enumerate()
            .map(|(i, site)| {
                let id = StarId(i as u32);
                (
                    id,
                    Star {
                        id,
                        class: site.class,
                        position: site.xy.map(|v| v as f32 * 2.),
                        name: c.original_names.get(site.name).cloned().unwrap_or_default(),
                        planets: vec![],
                        appearance: None,
                    },
                )
            })
            .collect();
        let mut g = Self {
            sites,
            stars,
            planets: BTreeMap::new(),
            rng: *rng,
            clouds,
            age,
            discoveries: vec![],
            wormholes: 0,
            heroes: 0,
            protected_food: Default::default(),
            companion: false,
            guardians: 0,
            splinters: BTreeMap::new(),
            next_planet: 0,
        };
        let mut companion = false;
        for i in 0..layout.count {
            let id = StarId(i as u32);
            let size = match g.rng.index(10) {
                0..3 => 0,
                3..7 => 1,
                _ => 2,
            };
            let appearance = [size, g.rng.index(3) as u8];
            g.stars.get_mut(&id)?.appearance = Some(appearance);
            companion = false;
            let class = g.sites[i].class;
            if class == StarClass::BlackHole {
                continue;
            }
            let n = w.satellite_count[g.rng.index(10)][class as usize];
            for _ in 0..n {
                g.add_satellite(id, &mut companion, w).ok()?;
            }
            if i != 0 && n > 0 {
                g.special(id, layout.tier, difficulty, w);
            }
        }
        for _ in 0..1000 {
            for i in 0..layout.count {
                let site = g.sites[i];
                if site.class == StarClass::BlackHole
                    && [
                        [0, 0],
                        [24, 0],
                        [0, 24],
                        [24, 24],
                        [12, 0],
                        [24, 12],
                        [12, 24],
                        [0, 12],
                    ]
                    .iter()
                    .any(|&[x, y]| g.nebular(c, [site.xy[0] + x, site.xy[1] + y]))
                {
                    let class = (0..202)
                        .map(|_| draw_class(&mut g.rng, w, age))
                        .find(|&k| k != StarClass::BlackHole)
                        .unwrap_or(StarClass::Red);
                    g.sites[i].class = class;
                    g.stars.get_mut(&StarId(i as u32))?.class = class;
                    g.add_satellite(StarId(i as u32), &mut companion, w).ok()?;
                }
            }
            if placement::connected(&mut g.rng, &g.sites) {
                g.companion = companion;
                *rng = g.rng;
                return Some(g);
            }
            g.sites = layout.place(&mut g.rng, w, age, &names, attempt, Some(&g.sites))?;
            for (i, site) in g.sites.iter().enumerate() {
                g.stars.get_mut(&StarId(i as u32))?.position = site.xy.map(|n| n as f32 * 2.);
            }
        }
        None
    }
    pub fn nebular(&self, c: &ContentRegistry, point: [i32; 2]) -> bool {
        self.clouds.iter().any(|&(xy, kind)| {
            let x = (point[0] - xy[0]) / 3;
            let y = (point[1] - xy[1]) / 3;
            if let Some((width, bits)) = c.nebula_masks.get(kind) {
                x >= 0
                    && y >= 0
                    && (x as usize) < *width
                    && bits.get(y as usize * width + x as usize) == Some(&true)
            } else {
                // Asset-free simulations use an ellipse inside the stock cloud footprint.
                ((x as f32 - 30.) / 28.).powi(2) + ((y as f32 - 28.) / 26.).powi(2) <= 1.
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    fn digest(
        stars: &BTreeMap<StarId, Star>,
        planets: &BTreeMap<PlanetId, Planet>,
        splinters: &BTreeMap<StarId, PlanetId>,
        routes: Option<&BTreeMap<StarId, StarId>>,
    ) -> String {
        let mut rows = String::new();
        for star in stars.values() {
            let [size, variant] = star.appearance.unwrap();
            let mut row = vec![
                (star.position[0] / 2.) as i32,
                (star.position[1] / 2.) as i32,
                star.class as i32,
                size.into(),
                variant.into(),
            ];
            if let Some(routes) = routes {
                row.push(routes.get(&star.id).map_or(255, |s| s.0 as i32));
            }
            for id in &star.planets {
                let p = &planets[id];
                row.extend([
                    p.orbit.into(),
                    match p.body {
                        Body::AsteroidBelt => 1,
                        Body::GasGiant => 2,
                        Body::Planet => 3,
                    },
                    p.size as i32,
                    p.gravity as i32,
                    p.climate as i32,
                    p.variant.into(),
                    p.richness as i32,
                    if splinters.get(&star.id) == Some(id) {
                        7
                    } else {
                        match p.special {
                            Special::None => 0,
                            Special::Gold => 4,
                            Special::Gems => 5,
                            Special::Natives => 6,
                            Special::Artifacts => 10,
                            Special::Orion => 11,
                        }
                    },
                ]);
            }
            rows.push_str(&row.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
            rows.push('\n');
        }
        format!("{:x}", Sha256::digest(rows))
    }

    #[test]
    fn full_player_rosters_keep_their_map_after_reload() {
        let c = ContentRegistry::vanilla().unwrap();
        for (size, players, stars) in [("small", 8, 20), ("huge", 8, 71), ("expanded", 16, 120)] {
            let g = GameState::new_game(
                &c,
                GalaxyConfig {
                    seed: 42,
                    size_id: size.into(),
                    empire_count: players,
                    player_race_id: "human".into(),
                },
            )
            .unwrap();
            assert_eq!(g.stars.len(), stars);
            assert_eq!(g.colonies.len(), players);
            assert_eq!(
                GameState::load_from_json(&g.save_to_json().unwrap()).unwrap(),
                g
            );
        }
    }

    // Expected values from open-moo-2's galaxy, homeworld, Orion and map
    // finalization routines with four empires and the installed vanilla tables.
    #[test]
    fn recovered_galaxies_across_sizes_and_ages() {
        let c = ContentRegistry::vanilla().unwrap();
        let cases = [
            (
                1u32,
                "small",
                GalaxyAge::Average,
                47,
                "a6e6ff821cbcfdc6da4283eadb4a10e49f41779d06cf85ee053093cd5448d1c8",
                "4a56b216399d0cccd135dd1a14ec8fdbec014f4d1ab8895834d2260ce95caa57",
                [(12, 4), (19, 2), (2, 1), (4, 4)],
                &[(0, 9)][..],
                &[([172, 192], 9)][..],
            ),
            (
                2u32,
                "small",
                GalaxyAge::Young,
                50,
                "257ba284d818f2bf3af9f6a3f38ba7cbc4afc015bf26fe7b62d033faba10ade9",
                "9abf96982f880162313bab11a98661e41ca6f9533f77151e3385be1e87fa70c7",
                [(17, 4), (14, 3), (5, 0), (13, 4)],
                &[(0, 9)][..],
                &[][..],
            ),
            (
                42u32,
                "medium",
                GalaxyAge::Average,
                82,
                "45c5bab3f39275f54a89e29012461e883d326325b724eaf6b15228a99c8e0b1c",
                "d1dec57cacd1959dc1050f280f86128019ad1aa2637137c002f7c93efa9f1798",
                [(19, 3), (28, 4), (1, 4), (21, 4)],
                &[(35, 14), (4, 12), (0, 9)][..],
                &[([151, 325], 0)][..],
            ),
            (
                77u32,
                "large",
                GalaxyAge::Old,
                139,
                "b529282ad4ebcacb9ead858049136f595f3134576343b183ee8cf81a27cac3a6",
                "ba9ebf8c968ac2fcd87d3ddee5069ee0558ade64f45f3438eb47d2e0a94d6f21",
                [(31, 2), (4, 1), (53, 3), (35, 2)],
                &[(0, 9)][..],
                &[([716, 388], 6), ([90, 24], 5)][..],
            ),
            (
                1578u32,
                "huge",
                GalaxyAge::Average,
                187,
                "0b82d224a8d28b7faf4f63121c7b0a605c378604437e47330662c5c33234b7ad",
                "e0eb7c194a1b33bb9bda0a284626d2facdcc25698bbd7ced0c249d800c482b53",
                [(1, 2), (49, 0), (7, 0), (68, 2)],
                &[(65, 13), (47, 11), (36, 10), (0, 9)][..],
                &[
                    ([495, 990], 1),
                    ([63, 990], 4),
                    ([882, 729], 9),
                    ([882, 246], 3),
                ][..],
            ),
            (
                3735928559u32,
                "huge",
                GalaxyAge::Young,
                153,
                "e62ed61dd601ff86f910e5ba702fa486d7c5dfc18e24859090f5f9f5cea186df",
                "d866b2f0d80466ecbfff621b940e6939c2d6e7861465d152417abf76c9b05f81",
                [(32, 4), (61, 3), (53, 0), (1, 0)],
                &[(44, 10), (35, 14), (3, 13), (0, 9)][..],
                &[([1098, 60], 11), ([573, 444], 11), ([1098, 669], 9)][..],
            ),
            (
                0u32,
                "medium",
                GalaxyAge::Old,
                82,
                "50884b00cc50b5a55c0ca9d7cd8d55247c68f8e37edc13426b82abffe80cde1e",
                "036628505fd25235f4c13f7a703de94bbec0b832027548d04de1b9a7a864a3b2",
                [(1, 0), (10, 2), (31, 4), (20, 2)],
                &[(12, 13), (0, 9)][..],
                &[([397, 37], 2), ([46, 208], 11)][..],
            ),
            (
                12u32,
                "small",
                GalaxyAge::Average,
                39,
                "b5dd36a4238fa56e4e2535ddd5e830970a839829f9208705949f05c7278c9479",
                "58747c2bf117e4f9c73745a2ae9d5339ba20752bce3b198d2e788b5a3b91899e",
                [(1, 2), (4, 0), (19, 0), (14, 0)],
                &[(13, 13), (0, 9)][..],
                &[][..],
            ),
        ];
        for (seed, size, age, body_count, raw_hash, final_hash, home_orbits, guards, clouds) in
            cases
        {
            let preset = &c.sizes[size];
            let layout = Layout::new(preset, 4, preset.score_rank.unwrap() as usize);
            let map = Generated::raw(
                &c,
                layout,
                age as usize,
                Difficulty::Average,
                seed,
                &mut MapRandom(seed),
                true,
            )
            .unwrap();
            assert_eq!(map.planets.len(), body_count, "{seed}");
            assert_eq!(map.clouds, clouds, "{seed}");
            assert_eq!(
                digest(&map.stars, &map.planets, &map.splinters, None),
                raw_hash,
                "initial map {seed}"
            );
            let g = GameState::found_empire(
                &c,
                GalaxyConfig {
                    seed: u64::from(seed),
                    size_id: size.to_string(),
                    empire_count: 4,
                    player_race_id: "human".into(),
                },
                Civilization::Average,
                ShipRules::Tactical,
                Difficulty::Average,
                CampaignOptions::default(),
                &Founding {
                    age,
                    ..Default::default()
                },
            )
            .unwrap();
            let actual_homes: Vec<_> = g
                .colonies
                .values()
                .map(|col| (col.star_id.0, g.planets[&col.planet_id].orbit))
                .collect();
            assert_eq!(actual_homes, home_orbits, "home positions {seed}");
            for &(star, kind) in guards {
                let expected = [
                    "guardian",
                    "space_amoeba",
                    "space_crystal",
                    "space_dragon",
                    "space_eel",
                    "space_hydra",
                ][kind - 9];
                assert_eq!(
                    g.guarded_by(StarId(star)).unwrap().kind,
                    expected,
                    "guard at {star} seed {seed}"
                );
            }
            assert_eq!(g.monsters.forces.len(), guards.len());
            let splinters = g
                .galaxy_events
                .discoveries
                .iter()
                .filter_map(|(&s, d)| {
                    if let Discovery::Splinter(p) = d {
                        Some((s, *p))
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                digest(
                    &g.stars,
                    &g.planets,
                    &splinters,
                    Some(&g.galaxy_events.wormholes)
                ),
                final_hash,
                "finished map {seed}"
            );
        }
    }
}
