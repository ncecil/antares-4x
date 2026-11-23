use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmpireForecast {
    pub colonies: BTreeMap<ColonyId, ColonyYields>,
    pub reserved: u32,
    pub shipped: u32,
    pub free: u32,
    pub upkeep: i32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferTerms {
    pub eta: u32,
    pub at_risk: bool,
    pub time_anomaly: bool,
    pub blockaded: bool,
    pub over_capacity: bool,
}

impl Species {
    fn growth_key(&self) -> &str {
        match self {
            Species::Stock(s) => s,
            Species::Native => "@native",
            Species::Android => "@android",
        }
    }
}

impl GameState {
    pub fn settlers(&self) -> &[Settler] {
        &self.settlers
    }
    pub fn reserved_freight(&self, owner: EmpireId) -> u32 {
        self.settlers.iter().filter(|s| s.owner == owner).count() as u32 * 5
    }

    pub fn forecast(
        &self,
        content: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<EmpireForecast, CommandError> {
        let empire = self
            .empires
            .get(&owner)
            .ok_or(CommandError::UnknownEmpire(owner))?;
        let reserved = self.reserved_freight(owner);
        let mut rows = BTreeMap::new();
        let mut exporters = Vec::new();
        let mut deficits = Vec::new();
        let mut supply = 0i64;
        for c in self
            .colonies
            .values()
            .filter(|c| c.owner == owner && !c.outpost && !c.occupation.vacant)
        {
            let mut y = self.local_yields(content, c.id)?;
            if self.colony_crisis("time_anomaly", c) {
                y.food_produced = 0;
                y.food_demand = 0;
                y.industry_demand = 0;
                y.gross_production = 0;
                y.production = 0;
                y.food_half = [0; 4];
                y.industry_half = [0; 4];
                y.food_net = 0;
                y.local_net = 0;
                y.research = 0;
                y.cleanup = 0;
                y.polluting = 0;
                y.tax = 0;
                y.replicated = 0;
                y.turns_to_build_front = None;
            }
            if !c.blockaded {
                if y.local_net > 0 {
                    exporters.push(c.id);
                    supply += i64::from(y.local_net);
                }
                if y.local_net < 0 {
                    deficits.push(c.id);
                }
            }
            rows.insert(c.id, y);
        }
        let spare = empire.freight.saturating_sub(reserved);
        let mut remaining = i64::from(spare).min(supply);
        let initial = remaining;
        for group in 0..4 {
            while remaining > 0 {
                let before = remaining;
                for id in &deficits {
                    let y = rows.get_mut(id).unwrap();
                    let target = y.food_half[..=group].iter().sum::<i32>();
                    if 2 * (y.food_produced + y.imports) < target {
                        y.imports += 1;
                        remaining -= 1;
                        if remaining == 0 {
                            break;
                        }
                    }
                }
                if remaining == before {
                    break;
                }
            }
        }
        let shipped = (initial - remaining) as u32;
        let mut distribute = i64::from(shipped);
        for id in exporters {
            let y = rows.get_mut(&id).unwrap();
            y.exports = distribute.min(i64::from(y.local_net)) as i32;
            distribute -= i64::from(y.exports);
        }
        for (&id, y) in &mut rows {
            y.food_net = y.local_net + y.imports - y.exports;
            y.gross_income = self.colony_income(content, &self.colonies[&id], y)?;
            if !self.colony_crisis("time_anomaly", &self.colonies[&id]) {
                self.forecast_growth(content, &self.colonies[&id], y)?;
            }
        }
        let free = spare - shipped;
        Ok(EmpireForecast {
            colonies: rows,
            reserved,
            shipped,
            free,
            upkeep: ((empire.freight - free) / 2) as i32,
        })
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
        self.forecast(content, c.owner)?
            .colonies
            .remove(&id)
            .ok_or(CommandError::UnknownColony(id))
    }

    fn forecast_growth(
        &self,
        content: &ContentRegistry,
        c: &Colony,
        y: &mut ColonyYields,
    ) -> Result<(), CommandError> {
        let empire = &self.empires[&c.owner];
        let mut food = y.food_half;
        let mut industry = y.industry_half;
        let mut eat = 2 * (y.food_produced + y.imports - y.exports);
        let mut spend = 2 * (y.gross_production - y.cleanup - y.replicated * 2 - y.tax).max(0);
        for i in 0..4 {
            let used = eat.min(food[i]);
            eat -= used;
            food[i] -= used;
            let mut used = spend.min(industry[i]);
            if i == 1 {
                used = used / 2 * 2;
            }
            spend -= used;
            industry[i] -= used;
        }
        let foreign = food[1] + food[2] + industry[2] + industry[3];
        let foreign_demand =
            y.food_half[1] + y.food_half[2] + y.industry_half[2] + y.industry_half[3];
        let mut groups = BTreeMap::new();
        for r in &c.residents {
            let entry = groups.entry(&r.species).or_insert((0i32, 0i32));
            entry.0 += 1;
            entry.1 += i32::from(r.conquered);
        }
        for (species, (n, occupied)) in groups {
            let delta = match species {
                Species::Android => -500 * industry[1],
                Species::Native => -25 * food[3],
                Species::Stock(id) => {
                    let effective = empire.race(content);
                    let race = if *id == empire.race_id {
                        &*effective
                    } else {
                        &content.races[id]
                    };
                    let penalty = if *id == empire.race_id {
                        25 * (food[0] + industry[0])
                    } else if foreign_demand > 0 && race.diet != Diet::Lithovore {
                        25 * foreign * 2 * n / foreign_demand
                    } else {
                        0
                    };
                    let limit =
                        self.species_limit(content, &self.planets[&c.planet_id], c.owner, species)?;
                    let total = c.population();
                    let rad = 2000 * u64::from(limit.saturating_sub(total)) * n as u64
                        / u64::from(limit.max(1));
                    let mut pct =
                        100 + i64::from(self.local_skill(
                            content,
                            c.owner,
                            OfficerPost::System(c.star_id),
                            10,
                        )) + i64::from(race.growth_bonus_pct)
                            + if empire.is_human { 0 } else { 2 };
                    if empire.known_techs.contains("universal_antidote") {
                        pct += 50;
                    } else if empire.known_techs.contains("microbiotics") {
                        pct += 25;
                    }
                    if self.colony_crisis("population_boom", c) {
                        pct += 100;
                    }
                    if self.colony_crisis("plague", c) {
                        pct -= 200;
                    }
                    if c.is_housing(content) {
                        pct += 40 * i64::from(y.production) / i64::from(total);
                    }
                    if occupied > 0 && *id != empire.race_id && pct > 0 {
                        pct = pct * i64::from(n - occupied) / i64::from(n);
                    }
                    let cloning = if limit > total && c.buildings.contains("cloning_center") {
                        100 * n / total as i32
                    } else {
                        0
                    };
                    crate::economy::amount(
                        rad.isqrt() as i64 * pct / 100 + i64::from(cloning - penalty),
                    )?
                }
            };
            let key = species.growth_key();
            y.growth.insert(key.into(), delta);
            if delta > 0 && self.population_room(content, c, species)? {
                let left = 1000 - c.growth.get(key).copied().unwrap_or_default();
                let t = (left as u32).div_ceil(delta as u32);
                y.turns_to_growth = Some(y.turns_to_growth.map_or(t, |prior| prior.min(t)));
            }
        }
        Ok(())
    }

    pub(crate) fn apply_growth(
        &mut self,
        content: &ContentRegistry,
        id: ColonyId,
        y: &ColonyYields,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let c = &self.colonies[&id];
        let owner = c.owner;
        let owner_species = &self.empires[&owner].race_id;
        let mut counts = BTreeMap::new();
        for r in &c.residents {
            *counts.entry(r.species.growth_key().to_owned()).or_insert(0) += 1;
        }
        let protected = if counts.contains_key(owner_species) {
            owner_species.clone()
        } else {
            counts
                .iter()
                .filter(|(s, _)| !s.starts_with('@'))
                .max_by_key(|(_, n)| *n)
                .map(|(s, _)| s.clone())
                .unwrap_or_else(|| {
                    if counts.contains_key("@android") {
                        "@android".into()
                    } else {
                        "@native".into()
                    }
                })
        };
        let shortage = (-y.food_net).max(0);
        let industry = (y.industry_demand
            - (y.gross_production - y.cleanup - 2 * y.replicated - y.tax))
            .max(0);
        let report = |report| TurnEvent::ColonyReport {
            turn: self.turn,
            owner,
            colony: id,
            report,
        };
        if shortage > 0 || industry > 0 {
            events.push(report(ColonyReport::Shortage {
                food: shortage,
                industry,
            }));
        }
        for (key, &delta) in y
            .growth
            .iter()
            .filter(|(_, d)| **d < 0)
            .chain(y.growth.iter().filter(|(_, d)| **d >= 0))
        {
            let mut fraction = self.colonies[&id]
                .growth
                .get(key)
                .copied()
                .unwrap_or(0)
                .checked_add(delta)
                .ok_or(CommandError::LimitReached)?;
            while fraction < 0 {
                if counts[key] <= i32::from(*key == protected) {
                    fraction = 0;
                    break;
                }
                let c = self.colonies.get_mut(&id).unwrap();
                let mut candidates = [0usize; 2];
                let mut selected = [0usize; 2];
                for (index, resident) in c.residents.iter().enumerate() {
                    if resident.species.growth_key() == key {
                        let group = usize::from(resident.job != Job::Farmer);
                        candidates[group] += 1;
                        if self.rng.index(candidates[group]) == 0 {
                            selected[group] = index;
                        }
                    }
                }
                let index = selected[usize::from(candidates[1] > 0)];
                events.push(report(ColonyReport::Loss(c.residents.remove(index).id)));
                *counts.get_mut(key).unwrap() -= 1;
                fraction += 1000;
            }
            while fraction >= 1000 {
                let species = Species::Stock(key.clone());
                let c = &self.colonies[&id];
                if !self.population_room(content, c, &species)? {
                    fraction = 999;
                    break;
                }
                let job = if self.farmland(content, c)?
                    && y.local_net <= 0
                    && (if *key == self.empires[&owner].race_id {
                        self.empires[&owner].race(content).diet
                    } else {
                        content.races[key].diet
                    }) == Diet::Organic
                {
                    Job::Farmer
                } else {
                    Job::Worker
                };
                let r =
                    crate::galaxy::make_resident(&mut self.next_resident_id, owner, species, job)?;
                events.push(report(ColonyReport::Birth(r.id)));
                self.colonies.get_mut(&id).unwrap().residents.push(r);
                fraction -= 1000;
            }
            self.colonies
                .get_mut(&id)
                .unwrap()
                .growth
                .insert(key.clone(), fraction);
        }
        Ok(())
    }

    fn admission(
        &self,
        content: &ContentRegistry,
        c: &Colony,
        species: &Species,
        pending: bool,
    ) -> Result<bool, CommandError> {
        let p = &self.planets[&c.planet_id];
        let limit = self.species_limit(content, p, c.owner, species)?;
        let mut used = 0;
        for r in c.residents.iter().chain(
            self.settlers
                .iter()
                .filter(|s| pending && s.destination == c.id && s.owner == c.owner)
                .map(|s| &s.resident),
        ) {
            used += u32::from(self.species_limit(content, p, c.owner, &r.species)? <= limit);
        }
        Ok(used < limit)
    }
    pub fn transfer_terms(
        &self,
        content: &ContentRegistry,
        owner: EmpireId,
        source: ColonyId,
        resident: ResidentId,
        destination: ColonyId,
    ) -> Result<TransferTerms, CommandError> {
        let c = self.owned_colony(owner, source)?;
        let d = self.owned_colony(owner, destination)?;
        if source == destination || c.outpost || d.outpost {
            return Err(CommandError::SameColony);
        }
        if c.blockaded {
            return Err(CommandError::Blockaded);
        }
        if self.colony_crisis("plague", c) {
            return Err(CommandError::Order(
                "Plague prevents residents leaving this colony",
            ));
        }
        if self.colony_crisis("time_anomaly", c) {
            return Err(CommandError::Order(
                "Residents cannot leave during a time anomaly",
            ));
        }
        let r = c
            .residents
            .iter()
            .find(|r| r.id == resident)
            .ok_or(CommandError::UnknownResident)?;
        if c.population() == 1 {
            return Err(CommandError::LastResident);
        }
        if r.conquered || r.species == Species::Native {
            return Err(CommandError::CannotTransport);
        }
        let eta = if c.star_id == d.star_id {
            0
        } else {
            if self.empires[&owner]
                .freight
                .saturating_sub(self.reserved_freight(owner))
                < 5
            {
                return Err(CommandError::InsufficientFreight);
            }
            let pc = (distance(
                self.stars[&c.star_id].position,
                self.stars[&d.star_id].position,
            ) / PARSECS_TO_WORLD)
                .ceil();
            let speed = (2. + self.movement_bonuses(content, owner)?.0).max(2.);
            (pc / speed).ceil().max(1.) as u32
        };
        let over_capacity = !self.admission(content, d, &r.species, true)?;
        let time_anomaly = self.colony_crisis("time_anomaly", d);
        Ok(TransferTerms {
            eta,
            at_risk: d.blockaded || over_capacity || time_anomaly,
            time_anomaly,
            blockaded: d.blockaded,
            over_capacity,
        })
    }
    pub(crate) fn land_settler(
        &mut self,
        content: &ContentRegistry,
        mut s: Settler,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let arrival = if let Some(d) = self.colonies.get(&s.destination) {
            d.owner == s.owner
                && !d.outpost
                && !d.blockaded
                && !self.colony_crisis("time_anomaly", d)
                && self.admission(content, d, &s.resident.species, false)?
        } else {
            false
        };
        let id = s.resident.id;
        if arrival {
            let d = &self.colonies[&s.destination];
            if s.resident.job == Job::Farmer
                && s.resident.specialty.is_none()
                && !self.farmland(content, d)?
            {
                s.resident.job = Job::Scientist;
            }
            let d = self.colonies.get_mut(&s.destination).unwrap();
            d.occupation.vacant = false;
            d.residents.push(s.resident);
        }
        events.push(TurnEvent::ColonyReport {
            turn: self.turn,
            owner: s.owner,
            colony: s.destination,
            report: if arrival {
                ColonyReport::Arrival(id)
            } else {
                ColonyReport::TransitLoss(id)
            },
        });
        Ok(())
    }
    pub(crate) fn advance_settlers(
        &mut self,
        content: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        for mut s in std::mem::take(&mut self.settlers) {
            s.eta -= 1;
            if s.eta == 0 {
                self.land_settler(content, s, events)?;
            } else {
                self.settlers.push(s);
            }
        }
        Ok(())
    }
}
impl Colony {
    pub fn is_housing(&self, c: &ContentRegistry) -> bool {
        matches!(self.build_queue.first(),Some(BuildItem::Project(id)) if c.projects.get(id).is_some_and(|p|p.kind==ProjectKind::Housing))
    }
}
