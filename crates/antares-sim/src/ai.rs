//! Owner-scoped orders chosen at the start of a fresh turn. Encounter continuation
//! resumes after movement and therefore never enters this phase a second time.
use crate::*;
use std::collections::BTreeSet;

impl GameState {
    pub(crate) fn plan_governments(&mut self, c: &ContentRegistry) -> Result<(), CommandError> {
        if self.ending().is_some() {
            return Ok(());
        }
        // A migrated staging order can predate a ceasefire or a transfer.
        self.retire_invasions();
        let owners: Vec<_> = self
            .empires
            .values()
            .rev()
            .filter(|e| !e.is_human && !e.eliminated)
            .map(|e| e.id)
            .collect();
        if owners.is_empty() {
            return Ok(());
        }
        let zero_output = self.empire_summary(c, EmpireId(0))?.research_per_turn;
        for owner in owners {
            let prefs = self.empires[&owner]
                .government_plan
                .ok_or(CommandError::Order("Missing rival government"))?;
            if self.empires[&owner].active_research.is_none()
                && let Some(tech_id) =
                    self.choose_application(c, owner, prefs, Some(zero_output))?
            {
                self.apply_command(c, owner, PlayerCommand::SelectResearch { tech_id })?;
            }
            self.plan_agents(c, owner)?;
            let sites = if self.flux_blocks(c, owner) {
                vec![]
            } else {
                self.plan_defense(c, owner)?;
                self.plan_offense(c, owner)?;
                self.plan_frontier(c, owner)?
            };
            let colonies: Vec<_> = self.forecast(c, owner)?.colonies.into_keys().collect();
            let [mut rw, mut iw] = c.civilization.balance_weights;
            rw += self.empires[&owner]
                .last_income
                .saturating_neg()
                .max(0)
                .isqrt() as u32;
            if prefs.objective == 3 {
                iw += 2;
            } else if prefs.objective == 4 {
                rw += 2;
            }
            if !self.empires[&owner].hyper_levels.is_empty() {
                iw = 0;
            }
            self.staff_colonies(c, owner, &colonies, rw, iw)?;
            let summary = self.empire_summary(c, owner)?;
            let reserve = (i64::from(summary.treasury) * 3 / 4).clamp(50, 1500);
            let upkeep = self
                .forecast(c, owner)?
                .colonies
                .values()
                .map(|y| i64::from(y.maintenance))
                .sum::<i64>()
                + i64::from(summary.freight_upkeep)
                + i64::from(summary.command_cost);
            for id in colonies {
                if let Some(order) = self.yard_order(c, id, &sites)? {
                    self.apply_command(c, owner, order)?;
                }
                if let Ok((head, price)) = self.buy_quote(c, id)
                    && i64::from(self.empires[&owner].treasury) - i64::from(price) - upkeep
                        >= reserve
                {
                    self.apply_command(
                        c,
                        owner,
                        PlayerCommand::Buy {
                            colony_id: id,
                            head,
                            price,
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    fn yard_order(
        &self,
        c: &ContentRegistry,
        id: ColonyId,
        sites: &[PlanetId],
    ) -> Result<Option<PlayerCommand>, CommandError> {
        let col = &self.colonies[&id];
        let head = col.build_queue.first();
        let perpetual=head.is_some_and(|i| matches!(i,BuildItem::Project(k) if matches!(c.projects[k].kind,ProjectKind::TradeGoods | ProjectKind::Housing)));
        if head.is_some() && !perpetual || col.paid_work > 0 {
            return Ok(None);
        }
        // Finite construction retains its reservation; reevaluate ongoing goods and housing
        // as applications, available freight and the colony population change.
        if col.build_queue.len() > 1 {
            return Ok(None);
        }
        let project = match self.invasion_build(c, col)? {
            Some(order) => Some(order),
            None => self.expansion_build(c, col, sites)?,
        };
        let queue = project.into_iter().collect();
        Ok(Some(PlayerCommand::ConfigureQueue {
            colony_id: id,
            queue,
            auto_build: true,
            repeat: false,
        }))
    }

    fn staff_colonies(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        colonies: &[ColonyId],
        rw: u32,
        iw: u32,
    ) -> Result<(), CommandError> {
        // Evaluate adjacent legal assignments with the same local rounding and freight
        // routing used on End Turn. Specialty and conquered status affect the marginal yield.
        let mut trial = self.clone();
        let freight = i64::from(
            self.empires[&owner]
                .freight
                .saturating_sub(self.reserved_freight(owner)),
        );
        let mut rows = std::collections::BTreeMap::new();
        let mut total = [0; 7];
        for &id in colonies {
            let row = trial.staff_row(c, id)?;
            for (sum, value) in total.iter_mut().zip(row) {
                *sum += value;
            }
            rows.insert(id, row);
        }
        let mut score = staff_score(total, freight, rw, iw);
        loop {
            let mut best = None;
            let mut best_score = score;
            for &id in colonies {
                let mut seen = BTreeSet::new();
                for index in 0..trial.colonies[&id].residents.len() {
                    let col = &trial.colonies[&id];
                    let resident = &col.residents[index];
                    let from = resident.job;
                    if resident.specialty.is_some()
                        || !seen.insert((
                            resident.species.clone(),
                            resident.conquered,
                            from as usize,
                        ))
                    {
                        continue;
                    }
                    let person = resident.id;
                    for job in Job::ALL {
                        let col = &trial.colonies[&id];
                        if from == job
                            || trial
                                .check_assignment(c, col, &col.residents[index], job)
                                .is_err()
                        {
                            continue;
                        }
                        trial.colonies.get_mut(&id).unwrap().residents[index].job = job;
                        let row = trial.staff_row(c, id)?;
                        let next = std::array::from_fn(|i| total[i] - rows[&id][i] + row[i]);
                        let candidate = staff_score(next, freight, rw, iw);
                        trial.colonies.get_mut(&id).unwrap().residents[index].job = from;
                        if candidate > best_score {
                            best_score = candidate;
                            best = Some((
                                id,
                                row,
                                next,
                                PlayerCommand::AssignResident {
                                    colony_id: id,
                                    resident_id: person,
                                    job,
                                },
                            ));
                        }
                    }
                }
            }
            let Some((id, row, next, order)) = best else {
                break;
            };
            trial.apply_command(c, owner, order.clone())?;
            self.apply_command(c, owner, order)?;
            rows.insert(id, row);
            total = next;
            score = best_score;
        }
        Ok(())
    }

    fn staff_row(&self, c: &ContentRegistry, id: ColonyId) -> Result<[i64; 7], CommandError> {
        let col = &self.colonies[&id];
        let y = self.local_yields(c, id)?;
        let food = i64::from(y.local_net);
        let minimum = col.population().div_ceil(5).saturating_sub(col.workers());
        Ok([
            if col.blockaded { food.min(0) } else { 0 },
            if col.blockaded { 0 } else { food.min(0) },
            if col.blockaded { 0 } else { food.max(0) },
            -i64::from(minimum)
                - i64::from((y.industry_demand - y.gross_production + y.cleanup).max(0)),
            -i64::from(col.farmers()),
            i64::from(y.research),
            i64::from(y.production),
        ])
    }
}

// Freight can cover only unblocked deficits, up to both the surplus and the free fleet.
fn staff_score(
    [
        isolated,
        deficit,
        surplus,
        minimum,
        farmers,
        science,
        industry,
    ]: [i64; 7],
    freight: i64,
    rw: u32,
    iw: u32,
) -> [i64; 5] {
    [
        isolated + (deficit + surplus.min(freight)).min(0),
        minimum,
        farmers,
        -(science * i64::from(rw) - industry * i64::from(iw)).abs(),
        science + industry,
    ]
}
