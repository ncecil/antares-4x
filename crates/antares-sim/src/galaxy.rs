mod finalize;
mod generation;
pub(crate) use generation::MapRandom;
pub(crate) mod placement;
mod starting;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub(crate) const MARGIN: f32 = 80.0;

#[derive(Debug, Clone)]
pub struct GalaxyConfig {
    pub seed: u64,
    pub size_id: String,
    pub empire_count: usize,
    pub player_race_id: String,
}

#[derive(Debug, Error)]
pub enum GalaxyError {
    #[error("unknown galaxy size {0}")]
    UnknownSize(String),
    #[error("unknown player race {0}")]
    UnknownRace(String),
    #[error("requested {requested} empires, expected between 1 and {max}")]
    EmpireCount { requested: usize, max: usize },
    #[error(
        "No eligible system for Orion among {stars} stars with {empires} empires. Select fewer empires or a larger galaxy."
    )]
    NoOrionSite { stars: usize, empires: usize },
    #[error("could not place distinct stars in galaxy preset {0}")]
    TooCrowded(String),
    #[error(transparent)]
    Setup(#[from] CommandError),
}

fn weighted<const N: usize>(rng: &mut SimRng, weights: [usize; N]) -> Option<usize> {
    let total = weights.iter().sum();
    if total == 0 {
        return None;
    }
    let mut draw = rng.index(total);
    weights.iter().position(|&weight| {
        if draw < weight {
            true
        } else {
            draw -= weight;
            false
        }
    })
}

fn place_star(
    rng: &mut SimRng,
    size: &GalaxyPreset,
    stars: &BTreeMap<StarId, Star>,
) -> Result<[f32; 2], GalaxyError> {
    for attempt in 0..1024 {
        // Keep nominal spacing for normal presets. Permit up to 10% relaxation in crowded packs.
        let spacing = size.min_star_spacing * (1.0 - 0.025 * (attempt / 205) as f32);
        let pos = [
            MARGIN + rng.gen_f32() * (size.width - 2.0 * MARGIN),
            MARGIN + rng.gen_f32() * (size.height - 2.0 * MARGIN),
        ];
        if stars
            .values()
            .all(|s| distance(pos, s.position) >= spacing && pos != s.position)
        {
            return Ok(pos);
        }
    }
    Err(GalaxyError::TooCrowded(size.id.clone()))
}

fn home_stars(stars: &BTreeMap<StarId, Star>, first: StarId, count: usize) -> Vec<StarId> {
    let mut chosen = vec![first];
    let mut nearest = stars
        .keys()
        .map(|&id| (id, f32::INFINITY))
        .collect::<BTreeMap<_, _>>();
    let mut last = first;
    while chosen.len() < count {
        nearest.remove(&last);
        for (id, dist) in &mut nearest {
            *dist = dist.min(distance(stars[id].position, stars[&last].position));
        }
        last = *nearest
            .iter()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap()
            .0;
        chosen.push(last);
    }
    chosen
}

impl GameState {
    /// Occupied orbit ordinal, including belts and giants. Colony headings use Prime.
    pub fn planet_name(&self, id: PlanetId, prime: bool) -> String {
        let planet = &self.planets[&id];
        let star = &self.stars[&planet.star_id];
        let ordinal = star
            .planets
            .iter()
            .filter(|p| self.planets[p].orbit < planet.orbit)
            .count();
        let suffix = match ordinal {
            0 if prime => "Prime",
            0 => "I",
            1 => "II",
            2 => "III",
            3 => "IV",
            _ => "V",
        };
        format!("{} {suffix}", star.name)
    }
    pub fn new_game(content: &ContentRegistry, config: GalaxyConfig) -> Result<Self, GalaxyError> {
        Self::new_campaign(content, config, Civilization::Average, ShipRules::Tactical)
    }
    pub fn new_campaign(
        content: &ContentRegistry,
        config: GalaxyConfig,
        civilization: Civilization,
        ship_rules: ShipRules,
    ) -> Result<Self, GalaxyError> {
        Self::new_campaign_at_difficulty(
            content,
            config,
            civilization,
            ship_rules,
            Difficulty::Average,
        )
    }
    pub fn new_campaign_at_difficulty(
        content: &ContentRegistry,
        config: GalaxyConfig,
        civilization: Civilization,
        ship_rules: ShipRules,
        difficulty: Difficulty,
    ) -> Result<Self, GalaxyError> {
        Self::new_campaign_with_options(
            content,
            config,
            civilization,
            ship_rules,
            difficulty,
            CampaignOptions::default(),
        )
    }
    pub fn new_campaign_with_options(
        content: &ContentRegistry,
        config: GalaxyConfig,
        civilization: Civilization,
        ship_rules: ShipRules,
        difficulty: Difficulty,
        options: CampaignOptions,
    ) -> Result<Self, GalaxyError> {
        Self::found_empire(
            content,
            config,
            civilization,
            ship_rules,
            difficulty,
            options,
            &Founding::default(),
        )
    }

    pub fn found_empire(
        content: &ContentRegistry,
        config: GalaxyConfig,
        civilization: Civilization,
        ship_rules: ShipRules,
        difficulty: Difficulty,
        options: CampaignOptions,
        founding: &Founding,
    ) -> Result<Self, GalaxyError> {
        let size = content
            .sizes
            .get(&config.size_id)
            .ok_or_else(|| GalaxyError::UnknownSize(config.size_id.clone()))?;
        let player = content
            .races
            .get(&config.player_race_id)
            .ok_or_else(|| GalaxyError::UnknownRace(config.player_race_id.clone()))?;
        if !(1..=size.max_empires).contains(&config.empire_count) {
            return Err(GalaxyError::EmpireCount {
                requested: config.empire_count,
                max: size.max_empires,
            });
        }
        let custom;
        let player = if let Some(draft) = &founding.custom {
            draft.validate(content)?;
            if draft.template != player.id {
                return Err(CommandError::Order("Choose the matching race template").into());
            }
            custom = draft.race(content);
            &custom
        } else {
            player
        };
        let size_rank =
            size.score_rank
                .unwrap_or_else(|| content.score_rank(size.star_count)) as usize;
        let races = std::iter::once(player)
            .chain(content.races.values().filter(|race| race.id != player.id))
            .collect::<Vec<_>>();
        let race_for = |i: usize| {
            if founding.custom.is_some() && i >= races.len() && races.len() > 1 {
                races[1 + (i - 1) % (races.len() - 1)]
            } else {
                races[i % races.len()]
            }
        };
        let mut generated_nebulae = None;
        let mut nebular_stars = BTreeSet::new();
        let mut home_planets = Vec::new();
        let mut map_guards = None;
        let mut map_wormholes = BTreeMap::new();
        let mut splinters = BTreeMap::new();
        let (
            stars,
            planets,
            homes,
            name_draws,
            discoveries,
            wormholes,
            rng,
            next_planet_id,
            dimensions,
        ) = if founding.age == GalaxyAge::Legacy {
            let mut rng = SimRng::new(config.seed);
            let mut name_draws = Vec::new();
            let mut discoveries = Vec::new();
            let mut wormholes = 0;
            let mut stars = BTreeMap::new();
            let mut planets = BTreeMap::new();
            for index in 0..size.star_count {
                let id = StarId(index);
                let position = place_star(&mut rng, size, &stars)?;
                // One name draw per star keeps placement independent of the size of the name pool.
                name_draws.push(rng.next_u64());
                let mut star = Star {
                    id,
                    name: String::new(),
                    position,
                    appearance: None,
                    class: StarClass::ALL[rng.index(6)],
                    planets: vec![],
                };
                let count = 1 + rng.index(5);
                for slot in 0..count {
                    let orbit = slot as u8;
                    let planet_id = PlanetId(planets.len() as u32);
                    let w = &content.worlds;
                    let spectral = star.class as usize;

                    let draw = rng.index(10) + 1;
                    let size = w.size_threshold.partition_point(|&n| n < draw);
                    let mineral = w.minerals[rng.index(10)][spectral];
                    let group = w.planet_group[spectral][slot];
                    let climates = &w.normal_climate;
                    let climate = weighted(&mut rng, climates.map(|row| row[group])).unwrap();
                    let body = match w.satellite_type[rng.index(10)][slot] {
                        1 | 4 => Body::AsteroidBelt,
                        2 => Body::GasGiant,
                        _ => Body::Planet,
                    };
                    planets.insert(
                        planet_id,
                        Planet {
                            id: planet_id,
                            star_id: id,
                            orbit,
                            climate: PlanetClimate::ALL[climate],
                            size: PlanetSize::ALL[size],
                            richness: MineralRichness::ALL[mineral],
                            gravity: [Gravity::Low, Gravity::Normal, Gravity::High]
                                [w.gravity[mineral][size]],
                            body,
                            special: Special::None,
                            soil_enriched: false,
                            terraform_count: 0,
                            variant: rng.index(3) as u8,
                            colony_id: None,
                        },
                    );
                    star.planets.push(planet_id);
                }
                star.planets.sort_by_key(|id| planets[id].orbit);
                if index > 0
                    && !star.planets.is_empty()
                    && rng.index(100) >= content.worlds.no_special_percent
                {
                    let eligible = |kind: usize, p: &Planet| {
                        p.body == Body::Planet
                            && match kind {
                                6 | 7 => {
                                    p.climate.supports_farming()
                                        && p.size as usize >= PlanetSize::Medium as usize
                                }
                                10 => p.climate.supports_farming(),
                                _ => true,
                            }
                    };
                    let mut weights = content.worlds.special_weights;
                    weights[0] = 0;
                    for k in [4, 5, 6, 7, 10] {
                        if !star.planets.iter().any(|id| eligible(k, &planets[id])) {
                            weights[k] = 0;
                        }
                    }
                    if let Some(k) = weighted(&mut rng, weights) {
                        match k {
                            1 => wormholes += 1,
                            2 | 3 | 7 | 8 => discoveries.push((id, k)),
                            _ => {}
                        }
                        let special = match k {
                            4 => Special::Gold,
                            5 => Special::Gems,
                            6 => Special::Natives,
                            10 => Special::Artifacts,
                            _ => Special::None,
                        };
                        if special != Special::None {
                            let sites: Vec<_> = star
                                .planets
                                .iter()
                                .filter(|id| eligible(k, &planets[id]))
                                .collect();
                            planets
                                .get_mut(sites[rng.index(sites.len())])
                                .unwrap()
                                .special = special;
                        }
                    }
                }
                stars.insert(id, star);
            }
            let first = StarId(rng.index(stars.len()) as u32);
            let homes = home_stars(&stars, first, config.empire_count);
            let next = planets.len() as u32;
            (
                stars,
                planets,
                homes,
                name_draws,
                discoveries,
                wormholes,
                rng,
                next,
                [size.width, size.height],
            )
        } else {
            let layout = placement::Layout::new(size, config.empire_count, size_rank);
            let owners: Vec<_> = (0..config.empire_count).map(race_for).collect();
            let (mut map, homes, pids) = starting::generate(
                content,
                &config,
                layout,
                founding.age as usize,
                difficulty,
                &owners,
            )?;
            home_planets = pids;
            map.prepare_orion(layout, &homes)?;
            map_guards = Some(map.guards(layout, &homes, &content.worlds));
            map_wormholes = map.routes(layout, &homes);
            generated_nebulae = Some(
                map.clouds
                    .iter()
                    .map(|&(p, k)| (p.map(|v| v as f32 * 2.), k))
                    .collect(),
            );
            for (i, s) in map.sites.iter().enumerate() {
                if map.nebular(content, s.xy) {
                    nebular_stars.insert(StarId(i as u32));
                }
            }
            let draws = map
                .sites
                .iter()
                .map(|s| (s.name as u64).wrapping_mul(0x9e3779b97f4a7c15))
                .collect();
            splinters = map.splinters;
            (
                map.stars,
                map.planets,
                homes,
                draws,
                map.discoveries,
                map.wormholes,
                SimRng::new(u64::from(map.rng.0)),
                map.next_planet,
                [layout.width as f32 * 2., layout.height as f32 * 2.],
            )
        };
        let mut state = Self {
            packs: content.packs.clone(),
            galaxy_age: founding.age,
            galaxy_sky: GalaxySky::for_seed(config.seed),
            campaign_id: format!(
                "headless-v1-{:016x}-{}-{}-{}-{civilization:?}-{ship_rules:?}-{difficulty:?}-{}-{}",
                config.seed,
                size.id,
                config.empire_count,
                player.id,
                u8::from(options.random_events),
                u8::from(options.antaran_attacks)
            ),
            council: Council::for_size(size_rank as u32),
            antarans: Default::default(),
            monsters: Default::default(),
            galaxy_events: GalacticEvents::new(options, config.seed),
            difficulty,
            encounters: Default::default(),
            missions: BTreeMap::new(),
            officers: Default::default(),
            espionage: Default::default(),
            diplomacy: Default::default(),
            invasions: BTreeMap::new(),
            outposts: BTreeMap::new(),
            turn: 1,
            civilization,
            claimed_artifacts: BTreeSet::new(),
            settlers: vec![],
            generated_nebulae,
            nebular_stars,
            galaxy_width: dimensions[0],
            galaxy_height: dimensions[1],
            rng,
            player_empire: EmpireId(0),
            next_star_id: stars.len() as u32,
            next_planet_id,
            next_empire_id: config.empire_count as u32,
            next_colony_id: 0,
            next_fleet_id: 0,
            next_ship_id: 0,
            next_resident_id: 0,
            empires: BTreeMap::new(),
            stars,
            planets,
            colonies: BTreeMap::new(),
            fleets: BTreeMap::new(),
            ships: BTreeMap::new(),
            event_log: vec![],
        };
        let mut used = BTreeSet::new();
        for (index, home) in homes.iter().enumerate() {
            let race = race_for(index);
            if index == 0 && !founding.home.trim().is_empty() {
                let name = founding.home.trim();
                state.stars.get_mut(home).unwrap().name = name.to_owned();
                used.insert(name.to_lowercase());
                continue;
            }
            if let Some(name) = content.default_home_name(race)
                && used.insert(name.to_lowercase())
            {
                state.stars.get_mut(home).unwrap().name = name.to_owned();
            }
        }
        for s in state.stars.values_mut().filter(|s| !homes.contains(&s.id)) {
            if !s.name.is_empty() && !used.insert(s.name.to_lowercase()) {
                s.name.clear();
            }
        }
        used.extend(content.home_names.iter().map(|s| s.to_lowercase()));
        let mut pool = |names: &[String]| {
            names
                .iter()
                .filter(|s| used.insert(s.to_lowercase()))
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut originals = pool(&content.original_names);
        let mut extended = pool(&content.star_names);
        let mut sector = 1;
        for (star, draw) in state.stars.values_mut().zip(name_draws) {
            if !star.name.is_empty() {
                continue;
            }
            let choices = if originals.is_empty() {
                &mut extended
            } else {
                &mut originals
            };
            star.name = if choices.is_empty() {
                loop {
                    let name = format!("Sector-{sector}");
                    sector += 1;
                    if used.insert(name.to_lowercase()) {
                        break name;
                    }
                }
            } else {
                choices.swap_remove(((u128::from(draw) * choices.len() as u128) >> 64) as usize)
            };
        }
        for (i, home) in homes.iter().copied().enumerate() {
            let race = race_for(i);
            let owner = EmpireId(i as u32);
            let planet_id = if let Some(&id) = home_planets.get(i) {
                id
            } else if let Some(&id) = state.stars[&home].planets.first() {
                id
            } else {
                let id = PlanetId(state.next_planet_id);
                state.next_planet_id += 1;
                state.stars.get_mut(&home).unwrap().planets.push(id);
                state.planets.insert(
                    id,
                    Planet {
                        id,
                        star_id: home,
                        orbit: 0,
                        body: Body::Planet,
                        climate: PlanetClimate::Terran,
                        size: PlanetSize::Medium,
                        richness: MineralRichness::Abundant,
                        gravity: Gravity::Normal,
                        special: Special::None,
                        variant: 0,
                        soil_enriched: false,
                        terraform_count: 0,
                        colony_id: None,
                    },
                );
                id
            };
            let planet = state.planets.get_mut(&planet_id).unwrap();
            planet.body = Body::Planet;
            planet.climate = if race.aquatic {
                PlanetClimate::Ocean
            } else {
                PlanetClimate::Terran
            };
            planet.size = if race.large_home {
                PlanetSize::Large
            } else {
                PlanetSize::Medium
            };
            planet.richness = if race.rich_home {
                MineralRichness::Rich
            } else if race.trait_levels[15] == -1 {
                MineralRichness::Poor
            } else {
                MineralRichness::Abundant
            };
            planet.gravity = race.gravity;
            planet.special = if race.artifact_home {
                Special::Artifacts
            } else {
                Special::None
            };
            state.empires.insert(
                owner,
                Empire {
                    intel: Default::default(),
                    surveys: Default::default(),
                    government_plan: None,
                    last_income: 0,
                    visible_empires: Default::default(),
                    eliminated: false,
                    ship_rules,
                    custom_race: if i == 0 {
                        founding.custom.clone()
                    } else {
                        None
                    },
                    evolved_traits: None,
                    hyper_levels: BTreeMap::new(),
                    id: owner,
                    ruler_name: (i == 0 && !founding.ruler.trim().is_empty())
                        .then(|| founding.ruler.trim().to_owned()),
                    name: if i == 0
                        && let Some(draft) = &founding.custom
                    {
                        draft.name.clone()
                    } else if i < races.len() {
                        race.name.clone()
                    } else {
                        format!("{} {}", race.name, i / races.len() + 1)
                    },
                    race_id: race.id.clone(),
                    color_rgb: if i == 0 {
                        founding.banner.unwrap_or(race.color_rgb)
                    } else if founding.banner == Some(race.color_rgb) {
                        player.color_rgb
                    } else {
                        race.color_rgb
                    },
                    is_human: i == 0,
                    library: BTreeMap::new(),
                    treasury: race.starting_treasury,
                    freight: 0,
                    tax_percent: 0,
                    known_techs: BTreeSet::new(),
                    research_fields: None,
                    research_seed: config.seed ^ u64::from(owner.0),
                    active_research: None,
                    research_progress: 0,
                    explored_stars: BTreeSet::from([home]),
                },
            );
            state
                .empires
                .get_mut(&owner)
                .unwrap()
                .initialize_knowledge(content, civilization);
            if civilization == Civilization::Advanced {
                state.advanced_research(content, owner)?;
            }
            state
                .empires
                .get_mut(&owner)
                .unwrap()
                .initial_library(content);
            let colony_id = state.found_colony(content, owner, planet_id)?;
            if civilization == Civilization::Average {
                let colony = state.colonies.get_mut(&colony_id).unwrap();
                colony.residents[0].job = Job::Scientist;
                for _ in 1..8 {
                    colony.residents.push(make_resident(
                        &mut state.next_resident_id,
                        owner,
                        Species::Stock(race.id.clone()),
                        Job::Scientist,
                    )?);
                }
                colony.buildings.clone_from(&content.starting_buildings);
                state.allocate_home_jobs(content, colony_id)?;
            } else {
                state.starting_colony(content, colony_id, true)?;
            }
            if state.stars[&home]
                .planets
                .iter()
                .any(|id| state.planets[id].special == Special::Artifacts)
            {
                state.claimed_artifacts.insert(home);
            }
            if civilization != Civilization::Average {
                continue;
            }
            for hulls in &content.starting_fleets {
                let fleet = state.orbiting_fleet(owner, home)?;
                for id in hulls {
                    state.add_ship(fleet, &content.hulls[id])?;
                }
            }
        }
        let historical_guards = if let Some(guards) = map_guards {
            state.monsters.orion = Some(StarId(0));
            for (star, kind) in guards {
                state.spawn_monster(content, kind, star, false, 0)?;
            }
            state.spawn_monster(content, "guardian", StarId(0), false, 0)?;
            state.galaxy_events.wormholes = map_wormholes;
            None
        } else {
            Some(state.reserve_orion(&homes, config.seed)?)
        };
        if civilization == Civilization::Advanced {
            state.advanced_colonies(content, size)?;
            state.advanced_fleets(content)?;
        }
        for ship in state.ships.values_mut() {
            let e = &state.empires[&ship.owner];
            if let Some(entry) = e.stock_design(&ship.hull_id) {
                let fitted = e.fitted(content, entry)?;
                ship.recorded_price = fitted.original_price;
                ship.fitted = Some(fitted);
            } else if content
                .equipment
                .classes
                .iter()
                .any(|h| h.id == ship.hull_id)
            {
                let fit = Blueprint::empty(&ship.hull_id, &content.hulls[&ship.hull_id].name);
                let quote = e.fit_quote(content, &fit)?;
                ship.recorded_price = quote.price;
                ship.fitted = Some(FittedShip {
                    origin: None,
                    fit,
                    original_price: quote.price,
                    quote,
                });
            }
        }
        for e in state.empires.values_mut() {
            e.explored_stars.extend(
                state
                    .stars
                    .values()
                    .filter(|s| s.class == StarClass::BlackHole)
                    .map(|s| s.id),
            );
        }
        state.record_surveys(content);
        state.initialize_governments(content)?;
        state.refresh_contacts(content);
        let mut greetings = vec![];
        state.register_contacts(false, &mut greetings);
        state.archive_reports(content, &greetings);
        state.assign_banners();
        state.initialize_officers(content, civilization == Civilization::Advanced);
        state.populate_discoveries(content, &discoveries);
        for (star, planet) in splinters {
            if let Some(site @ Discovery::Splinter(_)) =
                state.galaxy_events.discoveries.get_mut(&star)
            {
                *site = Discovery::Splinter(planet);
            }
        }
        if let Some((guard_sites, encounter_rng)) = historical_guards {
            state.place_legacy_wormholes(wormholes, size_rank);
            state.populate_monsters(content, guard_sites, encounter_rng)?;
        }
        state.record_surveys(content);
        state.encounters.initiative = founding.initiative;
        Ok(state)
    }

    fn allocate_home_jobs(
        &mut self,
        content: &ContentRegistry,
        id: ColonyId,
    ) -> Result<(), CommandError> {
        let movable: Vec<_> = self.colonies[&id]
            .residents
            .iter()
            .enumerate()
            .filter(|(_, r)| r.specialty.is_none())
            .map(|(i, _)| i)
            .collect();
        let mut person = 0;
        for (phase, job) in [(0, Job::Worker), (1, Job::Farmer), (2, Job::Worker)] {
            while person < movable.len() {
                let y = self.local_yields(content, id)?;
                let needed = match phase {
                    0 => y.gross_production - y.cleanup < y.industry_demand,
                    1 => y.food_net < 0,
                    _ => y.gross_production - y.cleanup < y.research,
                };
                if !needed {
                    break;
                }
                self.colonies.get_mut(&id).unwrap().residents[movable[person]].job = job;
                person += 1;
            }
        }
        let y = self.local_yields(content, id)?;
        if person > 0 && y.research <= y.gross_production - y.cleanup {
            self.colonies.get_mut(&id).unwrap().residents[movable[person - 1]].job = Job::Scientist;
        }
        Ok(())
    }
    pub(crate) fn found_colony(
        &mut self,
        content: &ContentRegistry,
        owner: EmpireId,
        planet_id: PlanetId,
    ) -> Result<ColonyId, CommandError> {
        let race = self.empires[&owner].race(content);
        let target = &self.planets[&planet_id];
        if target.body != Body::Planet {
            return Err(CommandError::Uninhabitable);
        }
        if target.colony_id.is_some() || self.outposts.get(&planet_id).is_some_and(|e| *e != owner)
        {
            return Err(CommandError::AlreadyColonized);
        }
        let natives = target.special == Special::Natives;
        self.next_resident_id
            .checked_add(if natives { 4 } else { 1 })
            .ok_or(CommandError::LimitReached)?;
        let id = ColonyId(next_id(&mut self.next_colony_id)?);
        let name = self.planet_name(planet_id, true);
        let planet = self.planets.get_mut(&planet_id).unwrap();
        planet.colony_id = Some(id);
        self.outposts.remove(&planet_id);
        let star = &self.stars[&planet.star_id];
        let job = if planet.climate.supports_farming() && race.diet == Diet::Organic {
            Job::Farmer
        } else {
            Job::Worker
        };
        let mut residents = vec![make_resident(
            &mut self.next_resident_id,
            owner,
            Species::Stock(race.id.clone()),
            job,
        )?];
        if natives {
            planet.special = Special::None;
            for _ in 0..3 {
                residents.push(make_resident(
                    &mut self.next_resident_id,
                    owner,
                    Species::Native,
                    Job::Farmer,
                )?);
            }
        }
        self.colonies.insert(
            id,
            Colony {
                completed_bases: 0,
                establishment_notice: false,
                occupation: Default::default(),
                relocation: None,
                id,
                planet_id,
                star_id: star.id,
                owner,
                name,
                residents,
                growth: BTreeMap::new(),
                paid_work: 0,
                repeat: false,
                auto_build: false,
                last_sale: None,
                blockaded: false,
                outpost: false,
                buildings: BTreeSet::new(),
                build_queue: vec![],
                production_stored: 0,
            },
        );
        // Even rivals with a yard in the same system can race for one orbit.
        // Keep the loser's accumulated ordinary PP and its remaining queue.
        for other in self.colonies.values_mut() {
            let claimed = |item: &BuildItem| matches!(item,BuildItem::Site(_,p) if *p==planet_id);
            if other.build_queue.first().is_some_and(claimed) {
                other.paid_work = 0;
            }
            other.build_queue.retain(|item| !claimed(item));
        }
        Ok(id)
    }
    pub(crate) fn orbiting_fleet(
        &mut self,
        owner: EmpireId,
        home: StarId,
    ) -> Result<FleetId, CommandError> {
        let id = FleetId(next_id(&mut self.next_fleet_id)?);
        self.fleets.insert(
            id,
            Fleet {
                jump_lane: false,
                returning: false,
                id,
                owner,
                ships: vec![],
                position: self.stars[&home].position,
                location: FleetLocation::Orbiting(home),
            },
        );
        Ok(id)
    }
    pub(crate) fn add_ship(&mut self, fleet: FleetId, hull: &Hull) -> Result<ShipId, CommandError> {
        let id = ShipId(next_id(&mut self.next_ship_id)?);
        let fleet = self.fleets.get_mut(&fleet).unwrap();
        self.ships.insert(
            id,
            Ship {
                encounter_picture: None,
                battle_wear: Default::default(),
                ai_mission: 0,
                captain_attack: 0,
                structure_damage: 0,
                armor_damage: 0,
                builder: Some(fleet.owner),
                crew_experience: 0,
                id,
                owner: fleet.owner,
                hull_id: hull.id.clone(),
                fitted: None,
                recorded_price: hull.cost,
                name: format!("{} {}", hull.name, u64::from(id.0) + 1),
            },
        );
        fleet.ships.push(id);
        Ok(id)
    }
}

pub(crate) fn next_id(counter: &mut u32) -> Result<u32, CommandError> {
    let id = *counter;
    *counter = id.checked_add(1).ok_or(CommandError::LimitReached)?;
    Ok(id)
}

pub(crate) fn make_resident(
    next: &mut u32,
    allegiance: EmpireId,
    species: Species,
    job: Job,
) -> Result<Resident, CommandError> {
    let specialty = match species {
        Species::Stock(_) => None,
        _ => Some(job),
    };
    Ok(Resident {
        origin: None,
        id: ResidentId(next_id(next)?),
        allegiance,
        species,
        job,
        specialty,
        conquered: false,
    })
}

impl GameState {
    fn starting_colony(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        home: bool,
    ) -> Result<(), CommandError> {
        let owner = self.colonies[&id].owner;
        let empire = &self.empires[&owner];
        let race = empire.race(c);
        let species = Species::Stock(race.id.clone());
        let capacity = self.species_limit(
            c,
            &self.planets[&self.colonies[&id].planet_id],
            owner,
            &species,
        )?;
        let limit = c.civilization.building_limits[match self.civilization {
            Civilization::PreWarp => 0,
            Civilization::Average => 1,
            Civilization::Advanced => 2,
        }];
        let population = if self.civilization == Civilization::Advanced {
            let mut n = (300 + race.growth_bonus_pct) as u32 * capacity * 6 / 3000;
            if capacity < 9 {
                n = (n + capacity) / 2;
            }
            n.max(if home { 8 } else { 1 })
        } else {
            8
        };
        let col = self.colonies.get_mut(&id).unwrap();
        col.residents[0].job = Job::Scientist;
        while col.population() < population {
            col.residents.push(make_resident(
                &mut self.next_resident_id,
                owner,
                species.clone(),
                Job::Scientist,
            )?);
        }
        if home && race.government != Government::Unification {
            col.buildings.insert("capitol".into());
        }
        let mut built = 0;
        for key in &c.civilization.building_order {
            if built >= limit || population as usize <= built * 3 / 2 {
                break;
            }
            if race.diet == Diet::Lithovore
                && matches!(
                    key.as_str(),
                    "hydroponic_farm" | "soil_enrichment" | "subterranean_farms"
                )
                || race.tolerant
                    && matches!(
                        key.as_str(),
                        "atmosphere_renewer" | "core_waste_dump" | "pollution_processor"
                    )
                || population >= capacity
                    && matches!(key.as_str(), "cloning_center" | "gravity_generator")
            {
                continue;
            }
            if self
                .check_product(c, &self.colonies[&id], &BuildItem::Building(key.clone()))
                .is_ok()
            {
                self.finish_building(c, id, key, None, &mut vec![])?;
                built += 1;
            }
        }
        self.allocate_home_jobs(c, id)
    }

    fn planet_worth(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        p: &Planet,
    ) -> Result<i64, CommandError> {
        let e = &self.empires[&owner];
        let race = e.race(c);
        let capacity =
            i64::from(self.species_limit(c, p, owner, &Species::Stock(e.race_id.clone()))?)
                + 5 * i64::from(e.known_techs.contains("advanced_city_planning"))
                + 2 * (1 + p.size as i64) * i64::from(race.subterranean);
        let minerals = i64::from(p.richness.production_per_worker());
        let workers = (minerals + 1) * capacity / 3;
        let stage = i64::from(race.growth_bonus_pct / 50);
        let mut value = minerals * (75 - 5 * stage) + workers * (2 + stage);
        let food = i64::from(p.climate.food_per_farmer())
            .max(i64::from(e.known_techs.contains("biomorphic_fungi")));
        value += food
            * match race.diet {
                Diet::Lithovore => 0,
                Diet::Organic => 150,
                Diet::Cybernetic => 75,
            };
        value += match p.special {
            Special::Gold => 1280,
            Special::Gems => 2560,
            Special::Artifacts => 640,
            _ => 0,
        };
        value = value * capacity * (minerals + 7) / 10;
        let wet = matches!(p.climate, PlanetClimate::Ocean | PlanetClimate::Swamp);
        if !wet || !race.aquatic {
            let maintenance = p.climate.building_upkeep(100) - 100;
            value = value * (100 - maintenance / 4) / 100;
            if wet {
                value = value * 3 / 4;
            }
        }
        let gravity_generator = i64::from(e.known_techs.contains("planetary_gravity_generator"));
        if p.gravity == Gravity::High && race.gravity != Gravity::High {
            value = value * (4 + gravity_generator) / 6;
        } else if (p.gravity == Gravity::Low) != (race.gravity == Gravity::Low) {
            value = value * (18 + gravity_generator) / 20;
        }
        Ok(value / 64)
    }
    fn advanced_colonies(
        &mut self,
        c: &ContentRegistry,
        preset: &GalaxyPreset,
    ) -> Result<(), CommandError> {
        let mut owners: Vec<_> = self.empires.keys().copied().collect();
        let homes: BTreeMap<_, _> = self
            .colonies
            .values()
            .map(|col| (col.owner, col.star_id))
            .collect();
        let tier = c
            .sizes
            .values()
            .filter(|s| s.star_count < preset.star_count)
            .count() as i32;
        let quota = (self.stars.len() / 2)
            .div_ceil(owners.len())
            .saturating_sub(1);
        let pc = |a: &Star, b: &Star| {
            (distance(a.position, b.position) / PARSECS_TO_WORLD).ceil() as i32
        };
        let mut sites = BTreeMap::new();
        let mut claims: BTreeMap<StarId, EmpireId> =
            homes.iter().map(|(&owner, &home)| (home, owner)).collect();
        let score = |state: &Self,
                     owner: EmpireId,
                     planet: &Planet,
                     claims: &BTreeMap<StarId, EmpireId>|
         -> Result<(i32, i64), CommandError> {
            let mut nearest = i32::MAX;
            let mut proximity = 0;
            for (&star, &holder) in claims {
                if holder != owner {
                    continue;
                }
                let d = pc(&state.stars[&star], &state.stars[&planet.star_id]);
                nearest = nearest.min(d);
                proximity += match d {
                    1 | 2 => 20,
                    3 | 4 => 10,
                    5 => 5,
                    _ => 0,
                };
            }
            let worth = state.planet_worth(c, owner, planet)?;
            Ok((
                nearest,
                worth * proximity / 100
                    + if claims.get(&planet.star_id) == Some(&owner) {
                        worth * 67 / 100
                    } else {
                        worth
                    },
            ))
        };
        'rounds: for _ in 0..quota {
            for i in (1..owners.len()).rev() {
                let j = self.rng.index(i + 1);
                owners.swap(i, j);
            }
            let mut trial = claims.clone();
            let mut round = Vec::new();
            for &owner in &owners {
                let home = &self.stars[&homes[&owner]];
                let extent = self.stars.values().map(|s| pc(home, s)).max().unwrap_or(0);
                let max_distance = (9 + tier).max(extent * 4 / 10);
                let mut best = None;
                for p in self.planets.values().filter(|p| {
                    p.body == Body::Planet
                        && p.colony_id.is_none()
                        && Some(p.star_id) != self.monsters.orion
                        && self.guarded_by(p.star_id).is_none()
                        && !sites.contains_key(&p.id)
                }) {
                    let star = &self.stars[&p.star_id];
                    if trial.get(&star.id).is_some_and(|o| *o != owner)
                        || pc(home, star) > max_distance
                    {
                        continue;
                    }
                    let (distance, worth) = score(self, owner, p, &claims)?;
                    if distance < 10 && best.is_none_or(|(best_score, _)| worth > best_score) {
                        best = Some((worth, p.id));
                    }
                }
                let Some((_, planet)) = best else {
                    break 'rounds;
                };
                trial.insert(self.planets[&planet].star_id, owner);
                round.push((planet, owner));
            }
            claims = trial;
            sites.extend(round);
        }
        let average = |state: &Self, owner: EmpireId| -> Result<i64, CommandError> {
            let mut total = 0;
            let mut count = 0;
            for (&id, &holder) in &sites {
                if holder == owner {
                    total += score(state, owner, &state.planets[&id], &claims)?.1;
                    count += 1;
                }
            }
            Ok(total * 10 / count.max(1))
        };
        let mut best = (0, owners[0]);
        for &owner in &owners {
            let value = average(self, owner)?;
            if value > best.0 {
                best = (value, owner);
            }
        }
        let is_deposit = |p: &Planet| {
            matches!(
                p.special,
                Special::Gold | Special::Gems | Special::Artifacts
            )
        };
        let deposits = |g: &Self, owner| {
            sites
                .iter()
                .filter(|(id, o)| **o == owner && is_deposit(&g.planets[id]))
                .count()
        };
        let target = deposits(self, best.1);
        for &owner in homes.keys().filter(|o| **o != best.1) {
            if average(self, owner)? >= best.0 * 9 / 10 {
                continue;
            }
            let mut minerals = deposits(self, owner);
            'planets: for (&id, _) in sites.iter().filter(|(_, o)| **o == owner) {
                let p = &self.planets[&id];
                if minerals < target
                    && p.special == Special::None
                    && self.stars[&p.star_id]
                        .planets
                        .iter()
                        .all(|id| self.planets[id].special == Special::None)
                {
                    let mut weights = c.worlds.special_weights;
                    if !p.climate.supports_farming() {
                        weights[10] = 0;
                    }
                    if let Some(index) =
                        weighted(&mut self.rng, [weights[4], weights[5], weights[10]])
                    {
                        self.planets.get_mut(&id).unwrap().special =
                            [Special::Gold, Special::Gems, Special::Artifacts][index];
                        minerals += 1;
                    }
                    if average(self, owner)? >= best.0 * 9 / 10 {
                        break;
                    }
                }
                for _ in 0..6 {
                    let p = self.planets.get_mut(&id).unwrap();
                    let weights = [
                        4 - p.size as usize,
                        8usize.saturating_sub(p.climate as usize),
                        4 - p.richness as usize,
                    ];
                    match weighted(&mut self.rng, weights) {
                        Some(0) => p.size = PlanetSize::ALL[p.size as usize + 1],
                        Some(1) => p.climate = PlanetClimate::ALL[p.climate as usize + 1],
                        Some(_) => p.richness = MineralRichness::ALL[p.richness as usize + 1],
                        None => break,
                    }
                    if average(self, owner)? >= best.0 * 9 / 10 {
                        break 'planets;
                    }
                }
            }
        }
        for (planet, owner) in sites {
            let id = self.found_colony(c, owner, planet)?;
            self.starting_colony(c, id, false)?;
            let star = self.planets[&planet].star_id;
            if self.stars[&star]
                .planets
                .iter()
                .any(|p| self.planets[p].special == Special::Artifacts)
            {
                self.claimed_artifacts.insert(star);
            }
            self.empires
                .get_mut(&owner)
                .unwrap()
                .explored_stars
                .insert(star);
        }
        Ok(())
    }
    fn advanced_fleets(&mut self, c: &ContentRegistry) -> Result<(), CommandError> {
        let capacity = self
            .empires
            .keys()
            .map(|owner| self.command_account(c, *owner).map(|(limit, _)| limit))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .min()
            .unwrap_or(0);
        let owners: Vec<_> = self.empires.keys().copied().rev().collect();
        for owner in owners {
            let e = &self.empires[&owner];
            let hull_limit = if e.known_techs.contains("titan_construction") {
                5
            } else {
                4
            };
            let preferred = ((capacity - 2) / 2 + 1).clamp(1, hull_limit);
            let range = 4.0 + self.movement_bonuses(c, owner)?.1;
            let surveyed: Vec<_> = self
                .stars
                .keys()
                .filter(|id| self.in_range(owner, **id, range))
                .copied()
                .collect();
            let forecast = self.forecast(c, owner)?;
            let deficits: i32 = forecast
                .colonies
                .values()
                .map(|y| (-y.local_net).max(0))
                .sum();
            let net: i32 = forecast.colonies.values().map(|y| y.local_net).sum();
            let e = self.empires.get_mut(&owner).unwrap();
            e.freight = (10 + deficits as u32 + (-net).max(0) as u32).div_ceil(5) * 5;
            let tax_level = e.race(c).trait_levels[5];
            let tax_bonus = if tax_level > 0 {
                i32::from(c.civilization.trait_bonuses[5][tax_level as usize - 1])
            } else {
                0
            };
            e.treasury = (2 + tax_bonus) * 100;
            e.explored_stars.extend(surveyed);
            let home = self
                .colonies
                .values()
                .find(|col| col.owner == owner)
                .unwrap()
                .star_id;
            let mut remaining = capacity;
            if remaining > 0 {
                let fleet = self.orbiting_fleet(owner, home)?;
                while remaining > 0 {
                    let points = remaining.min(preferred);
                    let hull = c
                        .hulls
                        .values()
                        .find(|h| {
                            h.command_points == points
                                && c.equipment.classes.iter().any(|class| class.id == h.id)
                        })
                        .ok_or(CommandError::Order(
                            "Starting fleet needs a combat hull for its command allocation",
                        ))?;
                    self.add_ship(fleet, hull)?;
                    remaining -= points;
                }
            }
        }
        Ok(())
    }
}
