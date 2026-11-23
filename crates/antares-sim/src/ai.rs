//! Owner-scoped orders chosen at the start of a fresh turn. Encounter continuation
//! resumes after movement and therefore never enters this phase a second time.
use crate::*;
use std::collections::BTreeSet;

impl GameState {
    pub(crate) fn plan_governments(&mut self, c: &ContentRegistry) -> Result<(), CommandError> {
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
                if let Some(order) = self.yard_order(c, owner, id)? {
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
        owner: EmpireId,
        id: ColonyId,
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
        let mut queue = Vec::new();
        let surveyor = BuildItem::Ship("scout".into());
        if !self.ships.values().any(|s| s.owner == owner)
            && self.check_product(c, col, &surveyor).is_ok()
            && !self
                .colonies
                .values()
                .filter(|v| v.owner == owner)
                .any(|v| {
                    v.build_queue
                        .iter()
                        .any(|i| matches!(i, BuildItem::Reserved(_)))
                })
        {
            queue.push(surveyor);
        }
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
        let mut score = trial.staff_score(c, owner, rw, iw)?;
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
                        let candidate = trial.staff_score(c, owner, rw, iw)?;
                        trial.colonies.get_mut(&id).unwrap().residents[index].job = from;
                        if candidate > best_score {
                            best_score = candidate;
                            best = Some(PlayerCommand::AssignResident {
                                colony_id: id,
                                resident_id: person,
                                job,
                            });
                        }
                    }
                }
            }
            let Some(order) = best else {
                break;
            };
            trial.apply_command(c, owner, order.clone())?;
            self.apply_command(c, owner, order)?;
            score = best_score;
        }
        Ok(())
    }

    fn staff_score(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        rw: u32,
        iw: u32,
    ) -> Result<[i64; 5], CommandError> {
        let mut deficit = 0;
        let mut minimum = 0;
        let mut farmers = 0;
        let mut science = 0;
        let mut industry = 0;
        for (id, y) in self.forecast(c, owner)?.colonies {
            let col = &self.colonies[&id];
            deficit += i64::from(y.food_net.min(0));
            minimum -= i64::from(
                col.population()
                    .div_ceil(5)
                    .saturating_sub(col.jobs(Job::Worker)),
            );
            minimum -= i64::from((y.industry_demand - y.gross_production + y.cleanup).max(0));
            farmers += i64::from(col.jobs(Job::Farmer));
            science += i64::from(y.research);
            industry += i64::from(y.production);
        }
        Ok([
            deficit,
            minimum,
            -farmers,
            -(science * i64::from(rw) - industry * i64::from(iw)).abs(),
            science + industry,
        ])
    }
}
