use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColonyYields {
    pub food_produced: i32,
    pub food_net: i32,
    pub production: i32,
    pub research: i32,
    pub maintenance: i32,
    pub max_population: u32,
    pub turns_to_growth: Option<u32>,
    pub turns_to_build_front: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmpireSummary {
    pub treasury: i32,
    pub net_income: i32,
    pub food_net: i32,
    pub research_per_turn: i32,
    pub active_research_turns: Option<u32>,
    /// Longest reach of any currently operational fleet.
    pub effective_fuel_range_pc: f32,
    pub effective_speed_bonus_pc: f32,
}

fn turns_left(cost: i32, stored: i32, rate: i32) -> Option<u32> {
    let remaining = cost.saturating_sub(stored).max(0) as u32;
    // Completions are processed on EndTurn, even if already fully funded.
    if remaining == 0 {
        Some(1)
    } else if rate > 0 {
        Some(remaining.div_ceil(rate as u32))
    } else {
        None
    }
}

/// Estimate completion of the last listed project at today's output. Even a fully
/// funded project occupies the head of the queue for one End Turn.
pub fn construction_turns(
    costs: impl IntoIterator<Item = i32>,
    stored: i32,
    rate: i32,
) -> Option<u64> {
    let mut work = stored.max(0) as u64;
    let rate = rate.max(0) as u64;
    let mut elapsed = 0u64;
    for cost in costs {
        let cost = u64::try_from(cost).ok()?;
        let needed = cost.saturating_sub(work);
        let turns = if needed == 0 {
            1
        } else {
            if rate == 0 {
                return None;
            }
            needed.div_ceil(rate)
        };
        work = work + turns * rate - cost;
        elapsed += turns;
    }
    Some(elapsed)
}

fn amount(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::LimitReached)
}
fn sum(a: i32, b: i32) -> Result<i32, CommandError> {
    a.checked_add(b).ok_or(CommandError::LimitReached)
}

#[derive(Default)]
struct Income {
    tax: i32,
    food: i32,
    research: i32,
}

impl Income {
    fn add(&mut self, colony: &Colony, yields: &ColonyYields) -> Result<(), CommandError> {
        self.tax = amount(
            i64::from(self.tax) + i64::from(colony.population) - i64::from(yields.maintenance),
        )?;
        self.food = sum(self.food, yields.food_net)?;
        self.research = sum(self.research, yields.research)?;
        Ok(())
    }
}

impl GameState {
    pub fn colony_yields(
        &self,
        content: &ContentRegistry,
        id: ColonyId,
    ) -> Result<ColonyYields, CommandError> {
        let colony = self
            .colonies
            .get(&id)
            .ok_or(CommandError::UnknownColony(id))?;
        let planet = &self.planets[&colony.planet_id];
        let race_id = &self.empires[&colony.owner].race_id;
        let race = content
            .races
            .get(race_id)
            .ok_or_else(|| missing("race", race_id))?;
        let food_rate = i64::from(planet.climate.food_per_farmer()) + i64::from(race.food_bonus);
        let mut production_rate =
            i64::from(planet.richness.production_per_worker()) + i64::from(race.production_bonus);
        let mut research_rate = 3 + i64::from(race.research_bonus);
        let mut food = 0i64;
        let mut production = 0i64;
        let mut research = 0i64;
        let mut capacity = i64::from(planet.base_max_population());
        let mut maintenance = 0i64;
        for id in &colony.buildings {
            let b = content
                .buildings
                .get(id)
                .ok_or_else(|| missing("building", id))?;
            let effects = &b.effects;
            food += i64::from(effects.flat_food);
            production += i64::from(effects.flat_production);
            production_rate += i64::from(effects.per_worker_production);
            research += i64::from(effects.flat_research);
            research_rate += i64::from(effects.per_scientist_research);
            capacity += i64::from(effects.max_population_bonus);
            maintenance += i64::from(b.maintenance);
        }
        // Use wide intermediates for modded job rates and populations.
        let output = |flat: i64, rate: i64, jobs: u32| -> Result<i32, CommandError> {
            let total = i128::from(flat) + i128::from(rate) * i128::from(jobs);
            i32::try_from(total.max(0)).map_err(|_| CommandError::LimitReached)
        };
        let food = output(food, food_rate, colony.farmers)?;
        let production = output(production, production_rate, colony.workers)?;
        let research = output(research, research_rate, colony.scientists)?;
        let front = colony
            .build_queue
            .first()
            .map(|item| item.definition(content))
            .transpose()?;
        let max_population =
            u32::try_from(capacity.max(1)).map_err(|_| CommandError::LimitReached)?;
        let food_net = amount(i64::from(food) - i64::from(colony.population))?;
        let growth = growth_increment(colony.population, race.growth_bonus_pct);
        let turns_to_growth = (food_net >= 0 && colony.population < max_population && growth > 0)
            .then(|| (i128::from(1000 - colony.growth_progress) + growth - 1) / growth)
            .map(|t| t as u32);
        Ok(ColonyYields {
            food_produced: food,
            food_net,
            production,
            research,
            maintenance: amount(maintenance)?,
            max_population,
            turns_to_growth,
            turns_to_build_front: front
                .and_then(|(cost, _)| {
                    construction_turns([cost], colony.production_stored, production)
                })
                .map(|turns| turns as u32),
        })
    }

    pub fn empire_summary(
        &self,
        content: &ContentRegistry,
        id: EmpireId,
    ) -> Result<EmpireSummary, CommandError> {
        let empire = self
            .empires
            .get(&id)
            .ok_or(CommandError::UnknownEmpire(id))?;
        let mut income = Income::default();
        for colony in self.colonies.values().filter(|c| c.owner == id) {
            income.add(colony, &self.colony_yields(content, colony.id)?)?;
        }
        let mut range = 0.0f32;
        for fleet in self.fleets.values().filter(|f| f.owner == id) {
            range = range.max(self.fleet_stats(content, fleet)?.1);
        }
        let active_research_turns = match &empire.active_research {
            Some(id) => {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                turns_left(tech.cost, empire.research_progress, income.research)
            }
            None => None,
        };
        Ok(EmpireSummary {
            treasury: empire.treasury,
            net_income: income.tax,
            food_net: income.food,
            research_per_turn: income.research,
            active_research_turns,
            effective_fuel_range_pc: range,
            effective_speed_bonus_pc: self.movement_bonuses(content, id)?.0,
        })
    }

    pub(crate) fn resolve_economy(
        &mut self,
        content: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let mut incomes = BTreeMap::<EmpireId, Income>::new();
        for id in self.colonies.keys().copied().collect::<Vec<_>>() {
            let yields = self.colony_yields(content, id)?;
            let colony = self.colonies.get_mut(&id).unwrap();
            incomes
                .entry(colony.owner)
                .or_default()
                .add(colony, &yields)?;
            let race = &content.races[&self.empires[&colony.owner].race_id];
            grow(colony, &yields, race.growth_bonus_pct);
            let Some(front) = colony.build_queue.first() else {
                // Idle industry is unused. Work carried from a previous project is retained.
                continue;
            };
            colony.production_stored = sum(colony.production_stored, yields.production)?;
            let (cost, _) = front.definition(content)?;
            if colony.production_stored >= cost {
                colony.production_stored -= cost;
                let owner = colony.owner;
                let star_id = colony.star_id;
                let item = colony.build_queue.remove(0);
                match item {
                    BuildItem::Building(building_id) => {
                        self.colonies
                            .get_mut(&id)
                            .unwrap()
                            .buildings
                            .insert(building_id.clone());
                        events.push(TurnEvent::BuildingCompleted {
                            colony_id: id,
                            star_id,
                            building_id,
                        });
                    }
                    BuildItem::Ship(hull_id) => {
                        let fleet_id = match self.fleets.values().find(|f| {
                            f.owner == owner && f.location == FleetLocation::Orbiting(star_id)
                        }) {
                            Some(fleet) => fleet.id,
                            None => self.orbiting_fleet(owner, star_id)?,
                        };
                        let ship_id = self.add_ship(fleet_id, &content.hulls[&hull_id])?;
                        events.push(TurnEvent::ShipBuilt {
                            ship_id,
                            fleet_id,
                            star_id,
                            hull_id,
                        });
                    }
                }
            }
        }
        for empire in self.empires.values_mut() {
            let income = incomes.remove(&empire.id).unwrap_or_default();
            empire.treasury = sum(empire.treasury, income.tax)?;
            empire.research_progress = sum(empire.research_progress, income.research)?;
            if let Some(id) = &empire.active_research {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                if empire.research_progress >= tech.cost {
                    empire.research_progress -= tech.cost;
                    empire.known_techs.insert(id.clone());
                    events.push(TurnEvent::TechResearched {
                        empire: empire.id,
                        tech_id: id.clone(),
                    });
                    empire.active_research = None;
                }
            }
        }
        Ok(())
    }
}

fn growth_increment(population: u32, bonus: i32) -> i128 {
    (50 + 15 * i128::from(population)) * (100 + i128::from(bonus)).max(0) / 100
}
fn grow(colony: &mut Colony, yields: &ColonyYields, bonus: i32) {
    if yields.food_net < 0 || colony.population >= yields.max_population {
        return;
    }
    let progress = i128::from(colony.growth_progress) + growth_increment(colony.population, bonus);
    let added = (progress / 1000).min(i128::from(yields.max_population - colony.population)) as u32;
    colony.growth_progress = if colony.population + added == yields.max_population {
        0
    } else {
        (progress % 1000) as i32
    };
    // Newly grown citizens consume food too. Assign the portion exceeding the old
    // food surplus to farming, the remainder to industry.
    let farmers = added.saturating_sub(yields.food_net as u32);
    colony.farmers += farmers;
    colony.workers += added - farmers;
    colony.population += added;
}
