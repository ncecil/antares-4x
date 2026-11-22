use crate::*;
use std::collections::{BTreeMap, BTreeSet};

impl Species {
    pub fn race<'a>(&self, content: &'a ContentRegistry) -> Result<Option<&'a Race>, CommandError> {
        match self {
            Self::Stock(id) => content
                .races
                .get(id)
                .map(Some)
                .ok_or_else(|| missing("race", id)),
            _ => Ok(None),
        }
    }
}

impl GameState {
    pub fn effective_climate(&self, c: &Colony) -> PlanetClimate {
        let raw = self.planets[&c.planet_id].climate;
        if raw == PlanetClimate::Radiated
            && ["radiation_shield", "flux_shield", "barrier_shield"]
                .iter()
                .any(|key| c.buildings.contains(*key))
        {
            PlanetClimate::Barren
        } else {
            raw
        }
    }
    pub fn farmland(&self, _content: &ContentRegistry, c: &Colony) -> Result<bool, CommandError> {
        Ok(self.effective_climate(c).supports_farming()
            || self.empires[&c.owner]
                .known_techs
                .contains("biomorphic_fungi"))
    }
    pub fn check_assignment(
        &self,
        content: &ContentRegistry,
        c: &Colony,
        r: &Resident,
        job: Job,
    ) -> Result<(), CommandError> {
        if r.specialty.is_some_and(|j| j != job) {
            return Err(CommandError::FixedSpecialty);
        }
        if job == Job::Farmer {
            if !self.farmland(content, c)? {
                return Err(CommandError::NoFarmland);
            }
            if r.species
                .race(content)?
                .is_some_and(|race| race.diet == Diet::Lithovore)
            {
                return Err(CommandError::LithovoreFarmer);
            }
        }
        Ok(())
    }

    pub fn species_limit(
        &self,
        content: &ContentRegistry,
        planet: &Planet,
        owner: EmpireId,
        species: &Species,
    ) -> Result<u32, CommandError> {
        let race = species.race(content)?;
        let colony = planet.colony_id.and_then(|id| self.colonies.get(&id));
        let climate = colony.map_or(planet.climate, |c| self.effective_climate(c));
        let mut limit = i64::from(planet.capacity(
            race.is_some_and(|r| r.aquatic),
            *species == Species::Android || race.is_some_and(|r| r.tolerant),
            race.is_some_and(|r| r.subterranean),
            climate,
        ));
        limit += 5 * i64::from(
            self.empires[&owner]
                .known_techs
                .contains("advanced_city_planning"),
        );
        if let Some(c) = colony {
            for id in &c.buildings {
                limit += i64::from(
                    content
                        .buildings
                        .get(id)
                        .ok_or_else(|| missing("building", id))?
                        .effects
                        .max_population_bonus,
                );
            }
        }
        u32::try_from(limit.max(0)).map_err(|_| CommandError::LimitReached)
    }
    pub fn population_room(
        &self,
        content: &ContentRegistry,
        c: &Colony,
        species: &Species,
    ) -> Result<bool, CommandError> {
        let p = &self.planets[&c.planet_id];
        let incoming = self.species_limit(content, p, c.owner, species)?;
        let mut tiers = BTreeMap::from([(incoming, 0u32)]);
        for r in &c.residents {
            *tiers
                .entry(self.species_limit(content, p, c.owner, &r.species)?)
                .or_default() += 1;
        }
        let mut used = 0;
        Ok(tiers.into_iter().all(|(limit, n)| {
            used += n;
            limit < incoming || used < limit
        }))
    }

    pub fn colony_yields(
        &self,
        content: &ContentRegistry,
        id: ColonyId,
    ) -> Result<ColonyYields, CommandError> {
        let c = self
            .colonies
            .get(&id)
            .ok_or(CommandError::UnknownColony(id))?;
        let p = &self.planets[&c.planet_id];
        let empire = &self.empires[&c.owner];
        let owner = content
            .races
            .get(&empire.race_id)
            .ok_or_else(|| missing("race", &empire.race_id))?;
        let climate = self.effective_climate(c);
        let installed = |key: &str| c.buildings.contains(key);
        let known = |key: &str| empire.known_techs.contains(key);
        let mut flat = [0i64; 3];
        let mut bonus = [0i64; 3];
        let mut maintenance = 0i64;
        let mut morale = 0i32;
        for key in &c.buildings {
            let b = content
                .buildings
                .get(key)
                .ok_or_else(|| missing("building", key))?;
            maintenance += i64::from(b.maintenance);
            flat[0] += i64::from(b.effects.flat_food);
            flat[1] += i64::from(b.effects.flat_production);
            flat[2] += i64::from(b.effects.flat_research);
            bonus[1] += i64::from(b.effects.per_worker_production);
            bonus[2] += i64::from(b.effects.per_scientist_research);
            morale += b.effects.morale_bonus;
        }
        let ordinary: BTreeSet<_> = c
            .residents
            .iter()
            .filter_map(|r| match &r.species {
                Species::Stock(id) => Some(id),
                _ => None,
            })
            .collect();
        let gov = owner.government;
        if matches!(gov, Government::Dictatorship | Government::Feudal)
            && !installed("marine_barracks")
            && !installed("armor_barracks")
        {
            morale -= 20;
        }
        if ordinary.len() > 1 && !installed("alien_control_center") {
            morale -= 20;
        }
        if gov == Government::Unification {
            morale = 0;
        }
        let mut labor = [0i64; 3];
        let mut food_half = 0;
        let mut industry_half = 0;
        let mut immune = 0;
        let mut limits = BTreeMap::new();
        let mut counts = BTreeMap::new();
        for r in &c.residents {
            let race = r.species.race(content)?;
            let limit = self.species_limit(content, p, c.owner, &r.species)?;
            limits.insert(&r.species, limit);
            *counts.entry(&r.species).or_insert(0u32) += 1;
            let android = r.species == Species::Android;
            let native = r.species == Species::Native;
            let diet = race.map_or(Diet::Organic, |r| r.diet);
            let (food, industry) = match (android, diet) {
                (true, _) => (0, 2),
                (_, Diet::Cybernetic) => (1, 1),
                (_, Diet::Lithovore) => (0, 0),
                _ => (2, 0),
            };
            food_half += food;
            industry_half += industry;
            immune += i64::from(android || race.is_some_and(|r| r.tolerant));
            let job = r.job;
            let base = match job {
                Job::Farmer if !self.farmland(content, c)? => continue,
                Job::Farmer => {
                    i64::from(
                        climate
                            .for_species(race.is_some_and(|r| r.aquatic))
                            .food_per_farmer()
                            .max(1)
                            + i32::from(p.soil_enriched),
                    ) + race.map_or(0, |r| i64::from(r.food_bonus))
                        + if native {
                            2
                        } else if android {
                            3
                        } else {
                            0
                        }
                }
                Job::Worker => {
                    i64::from(p.richness.production_per_worker())
                        + bonus[1]
                        + race.map_or(0, |r| i64::from(r.production_bonus))
                        + 3 * i64::from(android)
                }
                Job::Scientist => {
                    3 + bonus[2]
                        + race.map_or(0, |r| i64::from(r.research_bonus))
                        + 2 * i64::from(p.special == Special::Artifacts)
                        + 3 * i64::from(android)
                }
            };
            let gravity = if installed("gravity_generator") {
                0
            } else {
                match (p.gravity, race.map(|r| r.gravity)) {
                    (_, None) => 0,
                    (Gravity::Low, Some(g)) if g != Gravity::Low => -25,
                    (Gravity::Normal, Some(Gravity::Low)) => -25,
                    (Gravity::High, Some(g)) if g != Gravity::High => -50,
                    _ => 0,
                }
            };
            let government = match (gov, job) {
                (Government::Unification, Job::Farmer | Job::Worker)
                | (Government::Democracy, Job::Scientist) => 50,
                (Government::Feudal, Job::Scientist) => -50,
                _ => 0,
            };
            let morale = if android && job != Job::Worker {
                0
            } else {
                morale
            };
            let percent = 100 + gravity + government + morale
                - 25 * i32::from(r.conquered)
                - 50 * i32::from(c.blockaded && job != Job::Scientist);
            labor[job as usize] += (base.max(1) * i64::from(percent)
                + if empire.is_human {
                    0
                } else if job == Job::Farmer {
                    25
                } else {
                    50
                })
            .max(0);
        }
        let [farm, work, science] = labor.map(|v| (v + 50) / 100);
        let polluting = work
            + if installed("robotic_factory") {
                [5, 8, 10, 15, 20][p.richness as usize]
            } else {
                0
            };
        let gross =
            polluting + flat[1] + i64::from(installed("recyclotron")) * i64::from(c.population());
        let mut dirty = polluting;
        if installed("pollution_processor") {
            dirty = (dirty + 1) / 2;
        }
        if installed("atmosphere_renewer") {
            dirty = (dirty + 3) / 4;
        }
        let threshold = 2 * (p.size as i64 + 1) * if known("nano_disassemblers") { 2 } else { 1 };
        let n = i64::from(c.population());
        let cleanup = if installed("core_waste_dump") || n == 0 {
            0
        } else {
            (((dirty - threshold).max(0) + 1) / 2 * (n - immune) + n / 2) / n
        };
        let food_demand = (food_half + 1) / 2;
        let industry_demand = (industry_half + 1) / 2;
        let pre_rep = flat[0] + farm;
        let surplus = (gross - cleanup - industry_demand).max(0);
        let replicated = if installed("food_replicators") {
            (surplus / 2).min((food_demand - pre_rep).max(0))
        } else {
            0
        };
        maintenance += replicated;
        let tax = (surplus - 2 * replicated) * i64::from(empire.tax_percent) / 100;
        let production = crate::economy::amount(surplus - 2 * replicated - tax)?;
        let food = crate::economy::amount(pre_rep + replicated)?;
        let food_net = food - crate::economy::amount(food_demand)?;
        let mut growth = BTreeMap::new();
        let mut turns_to_growth = None;
        for (species, count) in counts {
            let limit = limits[species];
            if let Species::Stock(name) = species {
                let race = &content.races[name];
                let rad = 2000 * u64::from(limit.saturating_sub(c.population())) * u64::from(count)
                    / u64::from(limit.max(1));
                let increment = if food_net >= 0
                    && gross - cleanup >= industry_demand
                    && self.population_room(content, c, species)?
                {
                    crate::economy::amount(
                        rad.isqrt() as i64 * (100 + i64::from(race.growth_bonus_pct)) / 100,
                    )?
                } else {
                    0
                };
                growth.insert(name.clone(), increment);
                if increment > 0 {
                    let left = 1000 - c.growth.get(name).copied().unwrap_or(0);
                    let turns = (left as u32).div_ceil(increment as u32);
                    turns_to_growth = Some(turns_to_growth.map_or(turns, |t: u32| t.min(turns)));
                }
            }
        }
        let front = c
            .build_queue
            .first()
            .map(|item| item.definition(content))
            .transpose()?;
        let value = crate::economy::amount;
        Ok(ColonyYields {
            food_produced: food,
            food_demand: value(food_demand)?,
            food_net,
            industry_demand: value(industry_demand)?,
            gross_production: value(gross)?,
            polluting: value(polluting)?,
            cleanup: value(cleanup)?,
            replicated: value(replicated)?,
            tax: value(tax)?,
            production,
            research: value(science + flat[2])?,
            base_maintenance: value(maintenance)?,
            maintenance: value(climate.building_upkeep(maintenance))?,
            morale,
            max_population: limits.values().copied().max().unwrap_or(0),
            growth,
            turns_to_growth,
            turns_to_build_front: front
                .and_then(|(cost, _)| {
                    construction_turns(
                        [cost],
                        c.production_stored.saturating_add(c.paid_work),
                        production,
                    )
                })
                .map(|t| t as u32),
        })
    }
}
