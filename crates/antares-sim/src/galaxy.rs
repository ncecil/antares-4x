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
    #[error("could not place distinct stars in galaxy preset {0}")]
    TooCrowded(String),
    #[error(transparent)]
    Setup(#[from] CommandError),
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
    pub fn new_game(content: &ContentRegistry, config: GalaxyConfig) -> Result<Self, GalaxyError> {
        let size = content
            .sizes
            .get(&config.size_id)
            .ok_or(GalaxyError::UnknownSize(config.size_id))?;
        let player = content
            .races
            .get(&config.player_race_id)
            .ok_or(GalaxyError::UnknownRace(config.player_race_id))?;
        if !(1..=size.max_empires).contains(&config.empire_count) {
            return Err(GalaxyError::EmpireCount {
                requested: config.empire_count,
                max: size.max_empires,
            });
        }
        let mut rng = SimRng::new(config.seed);
        let mut name_draws = Vec::new();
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
                class: StarClass::random(&mut rng),
                planets: vec![],
            };
            for orbit in 0..=rng.index(5) as u8 {
                let planet_id = PlanetId(planets.len() as u32);
                planets.insert(
                    planet_id,
                    Planet {
                        id: planet_id,
                        star_id: id,
                        orbit,
                        climate: PlanetClimate::random(&mut rng),
                        size: PlanetSize::random(&mut rng),
                        richness: MineralRichness::random(&mut rng),
                        variant: rng.index(3) as u8,
                        colony_id: None,
                    },
                );
                star.planets.push(planet_id);
            }
            stars.insert(id, star);
        }
        let first = StarId(rng.index(stars.len()) as u32);
        let homes = home_stars(&stars, first, config.empire_count);
        let mut state = Self {
            turn: 1,
            galaxy_width: size.width,
            galaxy_height: size.height,
            rng,
            player_empire: EmpireId(0),
            next_star_id: size.star_count,
            next_planet_id: planets.len() as u32,
            next_empire_id: config.empire_count as u32,
            next_colony_id: 0,
            next_fleet_id: 0,
            next_ship_id: 0,
            empires: BTreeMap::new(),
            stars,
            planets,
            colonies: BTreeMap::new(),
            fleets: BTreeMap::new(),
            ships: BTreeMap::new(),
            event_log: vec![],
        };
        let races = std::iter::once(player)
            .chain(content.races.values().filter(|race| race.id != player.id))
            .collect::<Vec<_>>();
        let mut used = BTreeSet::new();
        for (index, home) in homes.iter().enumerate() {
            let race = races[index % races.len()];
            if let Some(name) = race.original_index.and_then(|i| content.home_names.get(i))
                && used.insert(name.to_lowercase())
            {
                state.stars.get_mut(home).unwrap().name.clone_from(name);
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
        for (i, home) in homes.into_iter().enumerate() {
            let race = races[i % races.len()];
            let owner = EmpireId(i as u32);
            let planet_id = state.stars[&home].planets[0];
            let planet = state.planets.get_mut(&planet_id).unwrap();
            planet.climate = PlanetClimate::Terran;
            planet.size = PlanetSize::Medium;
            planet.richness = MineralRichness::Abundant;
            state.empires.insert(
                owner,
                Empire {
                    id: owner,
                    name: if i < races.len() {
                        race.name.clone()
                    } else {
                        format!("{} {}", race.name, i / races.len() + 1)
                    },
                    race_id: race.id.clone(),
                    color_rgb: race.color_rgb,
                    is_human: i == 0,
                    treasury: race.starting_treasury,
                    known_techs: BTreeSet::new(),
                    active_research: None,
                    research_progress: 0,
                    explored_stars: BTreeSet::from([home]),
                },
            );
            let colony_id = state.found_colony(owner, planet_id)?;
            let colony = state.colonies.get_mut(&colony_id).unwrap();
            colony.population = 8;
            colony.farmers = 4;
            colony.workers = 3;
            colony.scientists = 1;
            colony.buildings.clone_from(&content.starting_buildings);
            for hulls in &content.starting_fleets {
                let fleet = state.orbiting_fleet(owner, home)?;
                for id in hulls {
                    state.add_ship(fleet, &content.hulls[id])?;
                }
            }
        }
        Ok(state)
    }

    pub(crate) fn found_colony(
        &mut self,
        owner: EmpireId,
        planet_id: PlanetId,
    ) -> Result<ColonyId, CommandError> {
        let id = ColonyId(next_id(&mut self.next_colony_id)?);
        let planet = self.planets.get_mut(&planet_id).unwrap();
        planet.colony_id = Some(id);
        let star = &self.stars[&planet.star_id];
        let farmers = u32::from(planet.climate.food_per_farmer() > 0);
        self.colonies.insert(
            id,
            Colony {
                id,
                planet_id,
                star_id: star.id,
                owner,
                name: format!("{} {}", star.name, planet.orbit + 1),
                population: 1,
                farmers,
                workers: 1 - farmers,
                scientists: 0,
                growth_progress: 0,
                buildings: BTreeSet::new(),
                build_queue: vec![],
                production_stored: 0,
            },
        );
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
                id,
                owner: fleet.owner,
                hull_id: hull.id.clone(),
                name: format!("{} {}", hull.name, u64::from(id.0) + 1),
            },
        );
        fleet.ships.push(id);
        Ok(id)
    }
}

fn next_id(counter: &mut u32) -> Result<u32, CommandError> {
    let id = *counter;
    *counter = id.checked_add(1).ok_or(CommandError::LimitReached)?;
    Ok(id)
}
