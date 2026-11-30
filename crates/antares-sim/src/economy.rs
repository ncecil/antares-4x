use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColonyYields {
    pub gross_income: i32,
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
    pub scientist_research: i32,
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
    pub food_produced: i64,
    pub command_used: i32,
    pub command_capacity: i32,
    pub command_cost: i32,
    pub freight_reserved: u32,
    pub freight_used: u32,
    pub food_sale: i32,
    pub unmet_food: i32,
    pub freight_free: u32,
    pub freight_upkeep: i32,
    pub treasury: i32,
    pub net_income: i32,
    pub treaty_bc: i32,
    pub treaty_rp: i32,
    pub tribute_net: i32,
    pub spy_upkeep: i32,
    pub officer_upkeep: i32,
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
    fn add(&mut self, income: i32, yields: &ColonyYields) -> Result<(), CommandError> {
        self.tax = amount(i64::from(self.tax) + i64::from(income) - i64::from(yields.maintenance))?;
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
        for (colony, y) in &forecast.colonies {
            income.add(y.gross_income, y)?;
            let col = &self.colonies[colony];
            if !col.blockaded {
                income.food = sum(income.food, y.local_net)?;
            }
            if self.colony_crisis("plague", col) || self.colony_crisis("supernova", col) {
                income.research -= y.research;
            }
        }
        let (command_capacity, command_used) = self.command_account(content, id)?;
        let command_cost = amount(10 * i64::from((command_used - command_capacity).max(0)))?;
        let food_sale: i64 = forecast
            .colonies
            .iter()
            .filter(|(id, _)| !self.colonies[id].blockaded)
            .map(|(_, y)| i64::from(y.local_net))
            .sum();
        let food_sale = food_sale.max(0)
            / if empire.race(content).fantastic_traders {
                1
            } else {
                2
            };
        income.tax = amount(
            i64::from(income.tax) + food_sale
                - i64::from(forecast.upkeep)
                - i64::from(command_cost),
        )?;
        let (treaty_bc, treaty_rp) = self.account_totals(id)?;
        let tribute_net = self.tribute_net(content, id)?;
        let spy_upkeep =
            i32::try_from(self.agent_count(id)).map_err(|_| CommandError::LimitReached)?;
        income.tax = sum(sum(sum(income.tax, treaty_bc)?, tribute_net)?, -spy_upkeep)?;
        let officer_upkeep = self.officer_pay(content, id);
        income.tax = sum(sum(income.tax, self.officer_wealth(id))?, -officer_upkeep)?;
        income.research = sum(
            sum(income.research, treaty_rp)?,
            self.empire_skill(content, id, 12, true),
        )?;
        let mut range = 0.0f32;
        for fleet in self.fleets.values().filter(|f| f.owner == id) {
            range = range.max(self.fleet_stats(content, fleet)?.1);
        }
        let active_research_turns = match &empire.active_research {
            Some(id) => {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                first_research_chance_in(
                    empire.research_cost(content, tech),
                    empire.research_progress,
                    income.research,
                )
            }
            None => None,
        };
        Ok(EmpireSummary {
            food_produced: forecast
                .colonies
                .values()
                .map(|y| i64::from(y.food_produced))
                .sum(),
            command_capacity,
            command_used,
            command_cost,
            freight_reserved: forecast.reserved,
            freight_used: forecast.shipped,
            food_sale: amount(food_sale)?,
            unmet_food: amount(
                forecast
                    .colonies
                    .values()
                    .map(|y| (-i64::from(y.food_net)).max(0))
                    .sum(),
            )?,
            freight_free: forecast.free,
            freight_upkeep: forecast.upkeep,
            treasury: empire.treasury,
            net_income: income.tax,
            treaty_bc,
            treaty_rp,
            tribute_net,
            spy_upkeep,
            officer_upkeep,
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
        for id in self
            .colonies
            .values()
            .filter(|c| !c.outpost && !c.occupation.vacant)
            .map(|c| c.id)
            .collect::<Vec<_>>()
        {
            self.next_project(content, id, None, events)?;
        }
        let mut incomes = BTreeMap::<EmpireId, Income>::new();
        let mut forecasts = BTreeMap::new();
        for owner in self
            .empires
            .values()
            .filter(|e| !e.eliminated)
            .map(|e| e.id)
            .collect::<Vec<_>>()
        {
            let payment = self.cover_shortfall(content, owner, events)?;
            let summary = self.empire_summary(content, owner)?;
            incomes.insert(
                owner,
                Income {
                    tax: payment,
                    research: summary.research_per_turn,
                    food: summary.food_net,
                },
            );
            for (id, y) in self.forecast(content, owner)?.colonies {
                forecasts.insert(id, y);
            }
        }
        for (id, yields) in forecasts {
            if self.colony_crisis("time_anomaly", &self.colonies[&id]) {
                continue;
            }
            self.apply_growth(content, id, &yields, events)?;
            let col = &self.colonies[&id];
            let head = col.build_queue.first().cloned();
            let cost = head
                .as_ref()
                .map(|item| self.project_cost(content, col, item))
                .transpose()?
                .unwrap_or(0);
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
            if head.is_none() || cost == 0 {
                // Idle industry is unused. Work carried from a previous project is retained.
                continue;
            };
            colony.production_stored = sum(
                sum(colony.production_stored, colony.paid_work)?,
                yields.production,
            )?;
            colony.paid_work = 0;
            if colony.production_stored >= cost {
                colony.production_stored -= cost;
                let owner = colony.owner;
                let star_id = colony.star_id;
                let item = colony.build_queue.remove(0);
                match item.clone() {
                    BuildItem::Project(key) => {
                        let project = &content.projects[&key];
                        if project.kind == ProjectKind::Spy {
                            let home = self.espionage.defense.entry(owner).or_default();
                            *home = home.checked_add(1).ok_or(CommandError::LimitReached)?;
                            events.push(TurnEvent::ColonyReport {
                                turn: self.turn,
                                owner,
                                colony: id,
                                report: ColonyReport::Construction(format!(
                                    "Spy trained · {} agents on defense",
                                    home
                                )),
                            });
                        } else if let ProjectKind::Android(job) = project.kind {
                            let resident = crate::galaxy::make_resident(
                                &mut self.next_resident_id,
                                owner,
                                Species::Android,
                                job,
                            )?;
                            events.push(TurnEvent::ColonyReport {
                                turn: self.turn,
                                owner,
                                colony: id,
                                report: ColonyReport::Construction(format!(
                                    "{} commissioned",
                                    project.name
                                )),
                            });
                            self.colonies.get_mut(&id).unwrap().residents.push(resident);
                        } else {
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
                    }
                    BuildItem::Building(key) => {
                        self.finish_building(content, id, &key, None, events)?
                    }
                    BuildItem::Site(key, site) => {
                        self.finish_building(content, id, &key, Some(site), events)?
                    }
                    BuildItem::Reserved(r) => self.commission(content, &r, events)?,
                    BuildItem::Design(_) => return Err(CommandError::InvalidReservation),
                    BuildItem::Ship(hull_id) => {
                        let fleet_id = match self.fleets.values().find(|f| {
                            f.owner == owner && f.location == FleetLocation::Orbiting(star_id)
                        }) {
                            Some(fleet) => fleet.id,
                            None => self.orbiting_fleet(owner, star_id)?,
                        };
                        let ship_id = self.add_ship(fleet_id, &content.hulls[&hull_id])?;
                        events.push(TurnEvent::ShipBuilt {
                            colony_id: Some(id),
                            turn: self.turn,
                            ship_id,
                            fleet_id,
                            star_id,
                            hull_id,
                        });
                    }
                }
                self.next_project(content, id, Some(item), events)?;
            }
        }
        for empire in self.empires.values_mut() {
            let income = incomes.remove(&empire.id).unwrap_or_default();
            empire.last_income = income.tax;
            empire.treasury = sum(empire.treasury, income.tax)?;
            if let Some(id) = &empire.active_research {
                let tech = content.techs.get(id).ok_or_else(|| missing("tech", id))?;
                let chance = breakthrough_chance(
                    empire.research_cost(content, tech),
                    empire.research_progress,
                    income.research,
                );
                let roll = self.rng.index(100) + 1;
                if roll <= usize::from(chance) {
                    empire.research_progress = 0;
                    let selected = id.clone();
                    let grants = empire.grant_selected(content, selected.clone());
                    if let Some(level) = content
                        .research_field(&selected)
                        .and_then(|f| empire.hyper_levels.get(&f.id))
                    {
                        events.push(TurnEvent::HyperAdvanced {
                            empire: empire.id,
                            tech_id: selected,
                            level: *level,
                        });
                    }
                    for tech_id in grants {
                        events.push(TurnEvent::TechResearched {
                            empire: empire.id,
                            tech_id,
                        });
                    }
                    empire.active_research = None;
                } else {
                    empire.research_progress = sum(empire.research_progress, income.research)?;
                }
            } else if self.turn == 1 {
                // The first economy settlement precedes turn 2, even with no topic selected.
                empire.research_progress = sum(empire.research_progress, income.research)?;
            }
        }
        Ok(())
    }
}
