use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColonyYields {
    pub local_net: i32,
    pub imports: i32,
    pub exports: i32,
    pub(crate) food_half: [i32; 4],
    pub(crate) industry_half: [i32; 4],
    pub food_produced: i32,
    pub growth: BTreeMap<String, i32>,
    pub morale: i32,
    pub food_demand: i32,
    pub gross_production: i32,
    pub polluting: i32,
    pub cleanup: i32,
    pub industry_demand: i32,
    pub replicated: i32,
    pub tax: i32,
    pub food_net: i32,
    pub production: i32,
    pub research: i32,
    pub maintenance: i32,
    pub(crate) base_maintenance: i32,
    pub max_population: u32,
    pub turns_to_growth: Option<u32>,
    pub turns_to_build_front: Option<u32>,
}

impl ColonyYields {
    pub fn added_upkeep(&self, climate: PlanetClimate, building: &Building) -> i64 {
        climate.building_upkeep(i64::from(self.base_maintenance) + i64::from(building.maintenance))
            - i64::from(self.maintenance)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmpireSummary {
    pub freight_reserved: u32,
    pub freight_used: u32,
    pub freight_free: u32,
    pub freight_upkeep: i32,
    pub treasury: i32,
    pub net_income: i32,
    pub food_net: i32,
    pub research_per_turn: i32,
    /// Earliest possible breakthrough at the current output.
    pub active_research_turns: Option<u32>,
    /// Longest reach of any currently operational fleet.
    pub effective_fuel_range_pc: f32,
    pub effective_speed_bonus_pc: f32,
}

/// The original rolls after adding this turn's RP. Merely reaching the cost
/// gives no chance; exceeding it by any positive amount gives at least 1%.
pub fn breakthrough_chance(cost: i32, stored: i32, output: i32) -> u8 {
    let excess = i64::from(stored) + i64::from(output) - i64::from(cost);
    if excess <= 0 || cost <= 0 {
        return 0;
    }
    (100 * excess / i64::from(cost)).clamp(1, 100) as u8
}

pub fn first_research_chance_in(cost: i32, stored: i32, output: i32) -> Option<u32> {
    if stored > cost {
        return Some(1);
    }
    (output > 0).then(|| ((i64::from(cost) + 1 - i64::from(stored)) as u32).div_ceil(output as u32))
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

pub(crate) fn amount(value: i64) -> Result<i32, CommandError> {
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
            i64::from(self.tax) + i64::from(colony.population()) - i64::from(yields.maintenance),
        )?;
        self.food = sum(self.food, yields.food_net)?;
        self.research = sum(self.research, yields.research)?;
        Ok(())
    }
}

impl GameState {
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
        let forecast = self.forecast(content, id)?;
        for (id, y) in &forecast.colonies {
            income.add(&self.colonies[id], y)?;
        }
        income.tax = sum(income.tax, -forecast.upkeep)?;
        let mut range = 0.0f32;
        for fleet in self.fleets.values().filter(|f| f.owner == id) {
            range = range.max(self.fleet_stats(content, fleet)?.1);
        }
        let active_research_turns = match &empire.active_research {
            Some(id) => {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                first_research_chance_in(tech.cost, empire.research_progress, income.research)
            }
            None => None,
        };
        Ok(EmpireSummary {
            freight_reserved: forecast.reserved,
            freight_used: forecast.shipped,
            freight_free: forecast.free,
            freight_upkeep: forecast.upkeep,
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
        let mut forecasts = BTreeMap::new();
        for owner in self.empires.keys().copied() {
            let forecast = self.forecast(content, owner)?;
            let income = incomes.entry(owner).or_default();
            income.tax = -forecast.upkeep;
            for (id, y) in forecast.colonies {
                income.add(&self.colonies[&id], &y)?;
                forecasts.insert(id, y);
            }
        }
        for (id, yields) in forecasts {
            self.apply_growth(content, id, &yields, events)?;
            let colony = self.colonies.get_mut(&id).unwrap();
            if colony.is_housing(content) {
                if colony.population() >= yields.max_population {
                    colony.build_queue.remove(0);
                    events.push(TurnEvent::ColonyReport {
                        turn: self.turn,
                        owner: colony.owner,
                        colony: id,
                        report: ColonyReport::HousingEnded,
                    });
                }
                continue;
            }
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
                    BuildItem::Project(key) => {
                        let project = &content.projects[&key];
                        let empire = self.empires.get_mut(&owner).unwrap();
                        empire.freight = empire
                            .freight
                            .checked_add(project.units)
                            .ok_or(CommandError::LimitReached)?;
                        events.push(TurnEvent::ColonyReport {
                            turn: self.turn,
                            owner,
                            colony: id,
                            report: ColonyReport::Freight(project.units),
                        });
                    }
                    BuildItem::Building(building_id) => {
                        self.colonies
                            .get_mut(&id)
                            .unwrap()
                            .buildings
                            .insert(building_id.clone());
                        events.push(TurnEvent::BuildingCompleted {
                            turn: self.turn,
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
                            turn: self.turn,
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
            if let Some(id) = &empire.active_research {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                let chance =
                    breakthrough_chance(tech.cost, empire.research_progress, income.research);
                let roll = self.rng.index(100) + 1;
                if roll <= usize::from(chance) {
                    empire.research_progress = 0;
                    empire.known_techs.insert(id.clone());
                    events.push(TurnEvent::TechResearched {
                        empire: empire.id,
                        tech_id: id.clone(),
                    });
                    empire.active_research = None;
                } else {
                    empire.research_progress = sum(empire.research_progress, income.research)?;
                }
            }
        }
        Ok(())
    }
}
