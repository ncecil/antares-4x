use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deal {
    GiftCash(i32),
    GiftTech(String),
    Exchange { give: String, receive: String },
    GiveSystem(StarId),
    DemandSystem(StarId),
    PayTribute(u8),
    DemandTribute(u8),
    StopSpying,
    Withdraw,
    JointWar(EmpireId),
    Surrender,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealOffer {
    pub id: u64,
    pub from: EmpireId,
    pub to: EmpireId,
    pub deal: Deal,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Concession {
    from: EmpireId,
    to: EmpireId,
    star: Option<StarId>,
}
impl Deal {
    pub fn describe(&self, g: &GameState, c: &ContentRegistry, a: EmpireId, b: EmpireId) -> String {
        let source = &g.empires[&a].name;
        let target = &g.empires[&b].name;
        let tech = |id: &String| {
            c.techs
                .get(id)
                .map_or_else(|| id.clone(), |t| t.name.clone())
        };
        match self {
            Self::GiftCash(bc) => format!("{source} gives {target} {bc} BC"),
            Self::GiftTech(id) => format!("{source} shares {} with {target}", tech(id)),
            Self::Exchange { give, receive } => format!(
                "{source} gives {} for {} from {target}",
                tech(give),
                tech(receive)
            ),
            Self::GiveSystem(id) => {
                format!("{source} cedes {} to {target} next turn", g.stars[id].name)
            }
            Self::DemandSystem(id) => {
                format!("{target} cedes {} to {source} next turn", g.stars[id].name)
            }
            Self::PayTribute(rate) => {
                format!("{source} pays {target} {}% of income each turn", rate * 5)
            }
            Self::DemandTribute(rate) => {
                format!("{target} pays {source} {}% of income each turn", rate * 5)
            }
            Self::StopSpying => format!("{target} suspends spying against {source}"),
            Self::Withdraw => format!("{target} withdraws its fleets from {source} systems"),
            Self::JointWar(id) => {
                format!("{target} joins {source} in war with {}", g.empires[id].name)
            }
            Self::Surrender => format!("{source} surrenders its empire to {target} next turn"),
        }
    }
}
impl GameState {
    pub(crate) fn valid_deals(&self) -> bool {
        let valid = |a, b| a != b && self.empires.contains_key(&a) && self.empires.contains_key(&b);
        self.diplomacy
            .concessions
            .iter()
            .all(|o| valid(o.from, o.to) && o.star.is_none_or(|s| self.stars.contains_key(&s)))
            && self.diplomacy.transactions.iter().all(|(key, o)| {
                *key == o.id
                    && o.id < self.diplomacy.next
                    && valid(o.from, o.to)
                    && match &o.deal {
                        Deal::JointWar(t) => {
                            self.empires.contains_key(t) && *t != o.to && *t != o.from
                        }
                        Deal::DemandSystem(s) => self.stars.contains_key(s),
                        Deal::DemandTribute(rate) => (1..=2).contains(rate),
                        Deal::StopSpying | Deal::Withdraw | Deal::Exchange { .. } => true,
                        _ => false,
                    }
            })
    }
    pub fn incoming_deals(&self, owner: EmpireId) -> impl Iterator<Item = &DealOffer> {
        self.diplomacy.transactions.values().filter(move |o| {
            o.to == owner && !self.empires[&o.from].eliminated && !self.empires[&owner].eliminated
        })
    }
    fn transferable(&self, c: &ContentRegistry, a: EmpireId, b: EmpireId) -> Vec<String> {
        self.empires[&a]
            .known_techs
            .iter()
            .filter(|id| {
                c.techs
                    .get(*id)
                    .is_some_and(|t| self.empires[&b].receives_outside(c, t))
            })
            .cloned()
            .collect()
    }
    fn deal_value(&self, c: &ContentRegistry, b: EmpireId, key: &str) -> u64 {
        let t = &c.techs[key];
        let e = &self.empires[&b];
        let cat = t.category as usize;
        if !e.is_human && t.application == Some(52) {
            return 0;
        }
        let rank = |s: &str| {
            c.research_field(s)
                .map_or(0, |f| f.rank.min(c.civilization.level_values.len() - 1))
        };
        let level = rank(key);
        let weight = e.government_plan.map_or_else(
            || {
                let d = self.difficulty as u32;
                (50 + d * d * 25)
                    * if matches!(cat, 21 | 26 | 27 | 29 | 30 | 33) {
                        4
                    } else {
                        1
                    }
            },
            |p| p.weight(&e.race(c), t, c.civilization.category_weights[cat]),
        );
        let mut value = u64::from(weight) * u64::from(c.civilization.level_values[level]);
        if c.civilization.category_additive[cat] == 0 {
            let known = e
                .known_techs
                .iter()
                .filter_map(|id| c.techs.get(id))
                .filter(|t| t.category as usize == cat)
                .max_by_key(|t| t.application)
                .map_or(0, |t| rank(&t.id));
            value = if level >= known + 3 {
                value * (level - known) as u64 / 3
            } else if matches!(cat, 14 | 16 | 18 | 24 | 25 | 32 | 39) {
                0
            } else {
                value * 2 / (known + 3 - level) as u64
            };
        }
        let level_for = |owner: &Empire, category| {
            owner
                .known_techs
                .iter()
                .filter_map(|key| c.techs.get(key))
                .filter(|t| t.category == category && t.application.is_some_and(|app| app < 75))
                .map(|t| rank(&t.id))
                .max()
                .unwrap_or(0)
        };
        let competitor = |category| {
            self.empires
                .values()
                .filter(|e| e.id != b)
                .map(|e| level_for(e, category))
                .max()
                .unwrap_or(0)
        };
        let boost = |category| {
            competitor(category)
                .saturating_sub(c.civilization.level_values[level] as usize)
                .max(1) as u64
        };
        match cat {
            25 => value *= boost(18),
            18 => value *= boost(25),
            19 => value *= boost(10),
            10 => value *= boost(19),
            12 => value *= boost(12),
            15 => value *= boost(15),
            _ => (),
        }
        if cat == 8 && level_for(e, 15) + level_for(e, 16) < 2 * competitor(15) {
            value *= 2;
        }
        if let Some(p) = e.government_plan {
            if p.combat == 2 && cat == 24 {
                value *= boost(28);
            }
            if matches!((p.combat, cat), (0, 26) | (1, 26 | 19) | (2, 21)) {
                value *= boost(33);
            }
        }
        if cat == 18 && self.turn <= 150 {
            value *= 2;
        }
        if let Some(f) = c.research_field(key) {
            if e.research_fields
                .as_ref()
                .is_some_and(|set| set.contains(&f.id))
            {
                value = value * 5 / 4;
            } else if value == 0
                && e.can_research(c, t)
                && f.members
                    .iter()
                    .all(|id| id == key || e.known_techs.contains(id))
            {
                value = u64::from(c.civilization.level_values[level]) * 10;
            }
        }
        value
    }
    pub(crate) fn treaty_payment(
        &mut self,
        c: &ContentRegistry,
        payer: EmpireId,
        receiver: EmpireId,
        terms: Terms,
        severity: usize,
    ) -> Result<Option<Deal>, CommandError> {
        let rank = |owner| {
            self.empires[&owner]
                .known_techs
                .iter()
                .filter_map(|t| c.research_field(t))
                .map(|f| f.rank)
                .max()
                .unwrap_or(1)
                .max(1)
        };
        let relative = (rank(payer).saturating_mul(10) / rank(receiver)).clamp(1, 10);
        let mut techs = self.transferable(c, payer, receiver);
        techs.sort_by_cached_key(|t| std::cmp::Reverse(self.deal_value(c, receiver, t)));
        let technology = severity <= relative && !techs.is_empty();
        let costs = self.empire_summary(c, receiver)?;
        let facilities = self
            .forecast(c, receiver)?
            .colonies
            .values()
            .map(|v| i64::from(v.maintenance))
            .sum::<i64>();
        let expense = facilities
            + [
                costs.command_cost,
                costs.freight_upkeep,
                costs.spy_upkeep,
                costs.officer_upkeep,
            ]
            .into_iter()
            .map(i64::from)
            .sum::<i64>();
        let price = expense.max(10) * severity as i64 * 10;
        let gold = price <= i64::from(self.empires[&payer].treasury);
        let tribute = terms == Terms::Peace && severity <= 6;
        if terms == Terms::Peace
            && severity >= 6
            && (self.rng.index(3) == 0 || !(technology || gold))
        {
            let sites: Vec<_> = self
                .stars
                .keys()
                .copied()
                .filter(|s| self.cession_possible(c, payer, receiver, *s))
                .collect();
            return Ok(
                (!sites.is_empty()).then(|| Deal::GiveSystem(sites[self.rng.index(sites.len())]))
            );
        }
        if technology && (self.rng.index(3) == 0 || !(tribute || gold)) {
            let offset =
                (techs.len() * severity / relative) as isize + self.rng.index(3) as isize - 1;
            let index =
                (techs.len() as isize - 1 - offset).clamp(0, techs.len() as isize - 1) as usize;
            return Ok(Some(Deal::GiftTech(techs.swap_remove(index))));
        }
        if tribute && (self.rng.index(2) == 0 || !gold) {
            return Ok(Some(Deal::PayTribute(2)));
        }
        Ok(gold.then(|| Deal::GiftCash((price / 100 * 100).min(32000) as i32)))
    }
    pub(crate) fn pay_counteroffer(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        payment: &Deal,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let eligible = match payment {
            Deal::GiftCash(n) => *n > 0 && self.empires[&a].treasury >= *n,
            Deal::GiftTech(t) => self.transferable(c, a, b).contains(t),
            Deal::GiveSystem(s) => self.cession_possible(c, a, b, *s),
            Deal::PayTribute(rate) => (1..=2).contains(rate),
            _ => false,
        };
        if !eligible {
            return Err(CommandError::Order("The requested payment is unavailable"));
        }
        self.resolve_deal(c, a, b, payment, true, events)
    }
    fn exchange_choices(&self, c: &ContentRegistry, a: EmpireId, b: EmpireId) -> Vec<Deal> {
        let r = &self.empires[&a];
        let rel = self.relationship(a, b).unwrap();
        let reaction = i32::from(rel.disposition) + i32::from(rel.willingness) + 150
            - 50 * self.difficulty as i32
            + self.empire_skill(c, a, 4, false)
            + 50 * i32::from(r.race(c).trait_levels[20])
            + 50 * i32::from(r.known_techs.contains("xeno_psychology"))
            + i32::from(c.civilization.relation_modifiers[self.persona(b)])
            + self.rng.clone().index(150) as i32;
        let factor = if reaction < 0 {
            10000 / (100 - reaction)
        } else {
            100 + reaction
        } as u64;
        let mut prices: Vec<_> = self
            .transferable(c, a, b)
            .into_iter()
            .map(|id| (self.deal_value(c, b, &id) * factor / 100, id))
            .filter(|(v, _)| *v > 0)
            .collect();
        prices.sort();
        let mut receives: Vec<_> = self
            .transferable(c, b, a)
            .into_iter()
            .map(|id| (self.deal_value(c, a, &id), id))
            .filter(|(v, _)| *v > 0)
            .collect();
        receives.sort_by_key(|(v, id)| (std::cmp::Reverse(*v), id.clone()));
        receives
            .into_iter()
            .filter_map(|(cost, receive)| {
                prices
                    .iter()
                    .find(|(v, _)| *v >= cost)
                    .map(|(_, give)| Deal::Exchange {
                        give: give.clone(),
                        receive,
                    })
            })
            .collect()
    }
    fn cession_possible(
        &self,
        c: &ContentRegistry,
        from: EmpireId,
        to: EmpireId,
        star: StarId,
    ) -> bool {
        let owned = |s| {
            self.colonies
                .values()
                .any(|col| col.owner == from && col.star_id == s)
        };
        owned(star)
            && self
                .colonies
                .values()
                .any(|col| col.owner == from && col.star_id != star && !col.outpost)
            && !self.colonies.values().any(|col| {
                col.owner == from && col.star_id == star && col.buildings.contains("capitol")
            })
            && !self.diplomacy.concessions.iter().any(|v| {
                v.from == from && (v.star == Some(star) || v.star.is_none())
                    || v.from == to && v.to == from && v.star == Some(star)
            })
            && self
                .movement_bonuses(c, to)
                .is_ok_and(|(_, bonus)| self.in_range(to, star, 3. + bonus))
    }
    fn withdrawing(&self, a: EmpireId, b: EmpireId) -> Vec<(FleetId, StarId, StarId)> {
        self.fleets
            .values()
            .filter(|f| f.owner == b)
            .filter_map(|f| {
                let FleetLocation::Orbiting(site) = f.location else {
                    return None;
                };
                let owns = |id| {
                    self.colonies
                        .values()
                        .any(|col| col.owner == id && col.star_id == site)
                };
                (owns(a) && !owns(b))
                    .then(|| self.retreat_destination(b, site))
                    .flatten()
                    .map(|home| (f.id, site, home))
            })
            .collect()
    }
    pub fn deal_choices(&self, c: &ContentRegistry, a: EmpireId, b: EmpireId) -> Vec<Deal> {
        if self.audience(a, b).is_err() || self.empires[&a].eliminated {
            return vec![];
        }
        let mut choices = vec![];
        if !self
            .diplomacy
            .concessions
            .iter()
            .any(|x| x.star.is_none() && (x.from == a || x.from == b))
        {
            choices.push(Deal::Surrender);
        }
        if [a, b]
            .iter()
            .any(|id| self.empires[id].race(c).trait_levels[19] > 0)
        {
            return choices;
        }
        let cash = self.empires[&a].treasury.clamp(0, 32000) / 20 * 20;
        for k in 1..=(cash / 20).min(5) {
            choices.push(Deal::GiftCash(if cash < 100 {
                k * 20
            } else {
                cash * k / 5 / 20 * 20
            }));
        }
        choices.extend(self.transferable(c, a, b).into_iter().map(Deal::GiftTech));
        choices.extend(self.exchange_choices(c, a, b));
        for (from, to, gift) in [(a, b, true), (b, a, false)] {
            let stars: BTreeSet<_> = self
                .colonies
                .values()
                .filter(|col| col.owner == from)
                .map(|col| col.star_id)
                .collect();
            choices.extend(
                stars
                    .into_iter()
                    .filter(|s| {
                        (gift || self.charted(a, *s)) && self.cession_possible(c, from, to, *s)
                    })
                    .map(|s| {
                        if gift {
                            Deal::GiveSystem(s)
                        } else {
                            Deal::DemandSystem(s)
                        }
                    }),
            );
            if !self.at_war(a, b) && self.relationship(from, to).is_none_or(|r| r.tribute == 0) {
                for rate in [1, 2] {
                    choices.push(if gift {
                        Deal::PayTribute(rate)
                    } else {
                        Deal::DemandTribute(rate)
                    });
                }
            }
        }
        if self
            .relationship(a, b)
            .is_some_and(|r| r.last_incident == Some(b))
            && self.spy_suspension(b, a) == 0
        {
            choices.push(Deal::StopSpying);
        }
        if !self.withdrawing(a, b).is_empty() {
            choices.push(Deal::Withdraw);
        }
        choices.extend(
            self.empires[&a]
                .visible_empires
                .intersection(&self.empires[&b].visible_empires)
                .filter(|id| {
                    self.at_war(a, **id)
                        && !self.at_war(b, **id)
                        && self.political_actions(c, b, **id).contains(&Terms::War)
                })
                .copied()
                .map(Deal::JointWar),
        );
        choices
    }
    pub(crate) fn offer_deal(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        deal: Deal,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        if !self.deal_choices(c, a, b).contains(&deal) {
            return Err(CommandError::Order(
                "These goods or terms are no longer available",
            ));
        }
        let negotiated = matches!(
            deal,
            Deal::Exchange { .. }
                | Deal::DemandSystem(_)
                | Deal::DemandTribute(_)
                | Deal::JointWar(_)
                | Deal::StopSpying
                | Deal::Withdraw
        );
        if negotiated && self.empires[&b].is_human {
            if self.incoming_deals(b).any(|o| o.from == a) {
                return Err(CommandError::Order("An exchange already awaits a reply"));
            }
            let id = self.diplomacy.next;
            self.diplomacy.next = id.checked_add(1).ok_or(CommandError::LimitReached)?;
            self.diplomacy.transactions.insert(
                id,
                DealOffer {
                    id,
                    from: a,
                    to: b,
                    deal,
                },
            );
            self.notice_pair(a, b, "An emissary awaits a decision", events);
            return Ok(());
        }
        let accepted = if matches!(deal, Deal::Exchange { .. }) {
            self.rng.index(150);
            true
        } else {
            !negotiated || self.deliver_demand(c, a, b, &deal, events)?
        };
        self.resolve_deal(c, a, b, &deal, accepted, events)
    }
    fn deliver_demand(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        deal: &Deal,
        events: &mut Vec<TurnEvent>,
    ) -> Result<bool, CommandError> {
        let population = |owner| {
            self.colonies
                .values()
                .filter(|col| col.owner == owner)
                .map(|col| i64::from(col.population()))
                .sum::<i64>()
        };
        let ratio = |n: i64, d: i64| {
            if d == 0 {
                300
            } else {
                (n * 100 / d).clamp(-300, 300) as i32
            }
        };
        let pop = ratio(population(a) - population(b), population(a));
        let tech = |owner: EmpireId| {
            self.empires[&owner]
                .research_fields
                .iter()
                .flatten()
                .filter_map(|f| c.fields.get(f))
                .map(|f| i64::from(f.cost) / 25)
                .max()
                .unwrap_or(0)
        };
        let technology = ratio(tech(b) - tech(a), tech(a));
        let fleet = |a, b| {
            let estimate = |owner, opponent| {
                self.ship_worths(c, opponent)
                    .iter()
                    .filter(|(s, _)| {
                        self.fleet_of(**s)
                            .is_some_and(|f| self.detected_ships(c, owner, f).contains(s))
                    })
                    .map(|(_, n)| i64::from(*n))
                    .sum::<i64>()
                    + 1
            };
            let r = estimate(a, b) * 100 / estimate(b, a);
            (if r < 100 { -100 / (r + 1) } else { r + 1 }).clamp(-300, 300) as i32
        };
        let fleet_balance = fleet(a, b);
        let penalty = match deal {
            Deal::JointWar(d) => {
                let r = self.relationship(b, *d);
                (match r.map(|r| r.pact) {
                    Some(Pact::Alliance) => 150,
                    Some(Pact::NonAggression) => 75,
                    _ => 25,
                }) + i32::from(r.map_or(0, |r| r.disposition)) / 2
                    + fleet(b, *d) / 4
                    + 25 * i32::from(!self.empires[d].is_human)
            }
            Deal::DemandSystem(star) => {
                let residents: i64 = self
                    .colonies
                    .values()
                    .filter(|col| col.owner == b && col.star_id == *star)
                    .map(|col| i64::from(col.population()))
                    .sum();
                (residents * 1000 / population(b).max(1)).min(300) as i32
            }
            Deal::DemandTribute(2) => 150,
            _ => 50,
        };
        let sampled_pop = if pop == 0 {
            0
        } else {
            pop.signum() * (1 + self.rng.index(pop.unsigned_abs() as usize) as i32)
        };
        let r = self.relationship(a, b).cloned().unwrap_or_default();
        let personality = self.persona(b);
        let score = (fleet_balance + sampled_pop + technology) / 3
            + 1
            + self.rng.index(200) as i32
            + i32::from(r.willingness)
            + 2 * i32::from(c.civilization.relation_modifiers[personality])
            - penalty;
        let outcome = demand_reply(score, r.pact, personality);
        let r = self.foreign_office(a, b);
        r.willingness = (r.willingness - 60).max(-200);
        match outcome {
            DemandReply::War => {
                if !self.at_war(b, a) && self.political_actions(c, b, a).contains(&Terms::War) {
                    self.negotiate(c, b, a, Terms::War, events)?;
                }
            }
            DemandReply::Break => {
                self.change_pact(c, a, b, Pact::None);
                self.clear_accounts(a, b);
                self.notice_pair(a, b, "Agreements broken in response to the demand", events);
            }
            DemandReply::Threat => {
                let r = self.foreign_office(b, a);
                r.disposition = (r.disposition - 10).max(-100);
                self.notice_pair(a, b, "Threats have worsened relations", events);
            }
            _ => (),
        }
        Ok(outcome == DemandReply::Accept)
    }
    pub(crate) fn answer_deal(
        &mut self,
        c: &ContentRegistry,
        actor: EmpireId,
        id: u64,
        accept: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let o = self
            .diplomacy
            .transactions
            .get(&id)
            .cloned()
            .ok_or(CommandError::Order("This exchange has expired"))?;
        if actor != o.to {
            return Err(CommandError::NotOwner);
        }
        if accept {
            let valid = match &o.deal {
                Deal::Exchange { give, receive } => {
                    self.audience(o.from, o.to).is_ok()
                        && self.transferable(c, o.from, o.to).contains(give)
                        && self.transferable(c, o.to, o.from).contains(receive)
                }
                other => self.deal_choices(c, o.from, o.to).contains(other),
            };
            if !valid {
                return Err(CommandError::Order(
                    "Terms have changed. Dismiss this offer.",
                ));
            }
        }
        self.diplomacy.transactions.remove(&id);
        self.resolve_deal(c, o.from, o.to, &o.deal, accept, events)
    }
    pub(crate) fn grant_application(
        &mut self,
        c: &ContentRegistry,
        id: EmpireId,
        key: &str,
    ) -> Result<(), CommandError> {
        let t = c.techs.get(key).ok_or_else(|| missing("tech", key))?;
        if !self.empires[&id].receives_outside(c, t) {
            return Err(CommandError::Order(
                "Application is already known or unavailable",
            ));
        }
        self.empires.get_mut(&id).unwrap().grant_outside(c, t);
        self.refresh_equipment(c, id)
    }
    fn resolve_deal(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        deal: &Deal,
        accept: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let description = deal.describe(self, c, a, b);
        if accept {
            match deal {
                Deal::GiftCash(n) => {
                    let new = self.empires[&b]
                        .treasury
                        .checked_add(*n)
                        .ok_or(CommandError::LimitReached)?;
                    self.empires.get_mut(&a).unwrap().treasury -= n;
                    self.empires.get_mut(&b).unwrap().treasury = new;
                }
                Deal::GiftTech(id) => self.grant_application(c, b, id)?,
                Deal::Exchange { give, receive } => {
                    self.grant_application(c, b, give)?;
                    self.grant_application(c, a, receive)?;
                }
                Deal::PayTribute(rate) => self.foreign_office(a, b).tribute = *rate,
                Deal::DemandTribute(rate) => self.foreign_office(b, a).tribute = *rate,
                Deal::JointWar(third) => self.negotiate(c, b, *third, Terms::War, events)?,
                Deal::StopSpying => {
                    let duration = 12 + self.rng.index(50) as u16 + self.rng.index(50) as u16;
                    self.suspend_spies(b, a, duration)?;
                }
                Deal::Withdraw => {
                    for (id, origin, destination) in self.withdrawing(a, b) {
                        let f = self.fleets.get_mut(&id).unwrap();
                        f.location = FleetLocation::InTransit {
                            origin,
                            destination,
                        };
                        f.jump_lane = false;
                        f.returning = true;
                        for s in &f.ships {
                            self.missions.remove(s);
                            self.ships.get_mut(s).unwrap().ai_mission = 0;
                        }
                    }
                }
                Deal::GiveSystem(star) | Deal::DemandSystem(star) => {
                    let (from, to) = if matches!(deal, Deal::GiveSystem(_)) {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    self.diplomacy.concessions.push(Concession {
                        from,
                        to,
                        star: Some(*star),
                    });
                }
                Deal::Surrender => self.diplomacy.concessions.push(Concession {
                    from: a,
                    to: b,
                    star: None,
                }),
            }
        }
        let r = self.foreign_office(b, a);
        let gain = match deal {
            Deal::GiftCash(n) => (*n / 100).min(8) as i16,
            Deal::GiftTech(_) | Deal::GiveSystem(_) | Deal::PayTribute(_) => 5,
            _ => 0,
        };
        r.disposition = (r.disposition
            + if accept {
                gain
            } else if matches!(deal, Deal::Exchange { .. }) {
                -5
            } else {
                0
            })
        .clamp(-100, 100);
        self.notice_pair(
            a,
            b,
            &format!(
                "{} · {}",
                if accept { "Accepted" } else { "Refused" },
                description
            ),
            events,
        );
        Ok(())
    }
    pub(crate) fn council_surrender(&mut self, from: EmpireId, to: EmpireId) {
        if !self
            .diplomacy
            .concessions
            .iter()
            .any(|c| c.star.is_none() && (c.from == from || c.from == to && c.to == from))
        {
            self.diplomacy.concessions.push(Concession {
                from,
                to,
                star: None,
            });
        }
    }

    pub(crate) fn execute_concessions(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        for Concession { from, to, star } in std::mem::take(&mut self.diplomacy.concessions) {
            if self.empires[&from].eliminated || self.empires[&to].eliminated {
                continue;
            }
            let ids: Vec<_> = self
                .colonies
                .values()
                .filter(|col| col.owner == from && star.is_none_or(|s| s == col.star_id))
                .map(|col| col.id)
                .collect();
            for id in ids {
                self.vacate_system(from, self.colonies[&id].star_id);
                self.redirect_settlers(id, from);
                let col = self.colonies.get_mut(&id).unwrap();
                col.owner = to;
                col.build_queue.clear();
                col.paid_work = 0;
                col.production_stored = 0;
                col.repeat = false;
                col.auto_build = false;
                col.relocation = None;
                col.buildings.remove("capitol");
                col.occupation.eradicate = false;
                for resident in &mut col.residents {
                    if resident.allegiance == from {
                        resident.allegiance = to;
                    }
                }
                self.empires
                    .get_mut(&to)
                    .unwrap()
                    .explored_stars
                    .insert(col.star_id);
            }
            for (planet, owner) in &mut self.outposts {
                if *owner == from && star.is_none_or(|s| s == self.planets[planet].star_id) {
                    *owner = to;
                }
            }
            self.missions.retain(|_, p| {
                self.planets[p].colony_id.is_none() && !self.outposts.contains_key(p)
            });
            if star.is_none() {
                for f in self.fleets.values_mut().filter(|f| f.owner == from) {
                    f.owner = to;
                    for id in &f.ships {
                        let s = self.ships.get_mut(id).unwrap();
                        s.builder.get_or_insert(from);
                        s.owner = to;
                        s.ai_mission = 0;
                        s.captain_attack = 0;
                        self.missions.remove(id);
                    }
                }
                for tech in self.transferable(c, from, to) {
                    self.grant_application(c, to, &tech)?;
                }
                let cash = self.empires[&from].treasury;
                let freight = self.empires[&from].freight;
                let explored = self.empires[&from].explored_stars.clone();
                let surveys = self.empires[&from].surveys.clone();
                let recipient = self.empires.get_mut(&to).unwrap();
                recipient.explored_stars.extend(explored);
                for (planet, survey) in surveys {
                    if recipient
                        .surveys
                        .get(&planet)
                        .is_none_or(|known| survey.turn > known.turn)
                    {
                        recipient.surveys.insert(planet, survey);
                    }
                }
                recipient.treasury = recipient
                    .treasury
                    .checked_add(cash)
                    .ok_or(CommandError::LimitReached)?;
                recipient.freight = recipient
                    .freight
                    .checked_add(freight)
                    .ok_or(CommandError::LimitReached)?;
                self.empires.get_mut(&from).unwrap().treasury = 0;
                self.surrender_agents(from, to)?;
                self.council.surrenders.insert(from, to);
                self.check_elimination(from);
                for ally in self
                    .empires
                    .keys()
                    .copied()
                    .filter(|e| *e != from)
                    .collect::<Vec<_>>()
                {
                    if self.relationship(from, ally).is_some() {
                        self.clear_accounts(from, ally);
                    }
                }
            }
            let owners: Vec<_> = self
                .empires
                .keys()
                .copied()
                .filter(|id| {
                    *id == from || *id == to || self.allied(from, *id) || self.allied(to, *id)
                })
                .collect();
            self.revalidate_courses(c, &owners);
            self.retire_invasions();
            self.refresh_blockades();
            self.refresh_contacts(c);
            self.notice_pair(from, to, "Diplomatic transfer completed", events);
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
enum DemandReply {
    War,
    Break,
    Threat,
    Refuse,
    Accept,
}

fn demand_reply(score: i32, pact: Pact, personality: usize) -> DemandReply {
    let pact = pact != Pact::None;
    if personality == 6 || score < if pact { -100 } else { -150 } {
        DemandReply::War
    } else if pact && score < -50 {
        DemandReply::Break
    } else if score < if pact { -25 } else { -75 } {
        DemandReply::Threat
    } else if score < 0 || score == 0 && !pact {
        DemandReply::Refuse
    } else {
        DemandReply::Accept
    }
}
#[cfg(test)]
mod demand_tests {
    use super::*;
    #[test]
    fn delivered_demand_boundaries() {
        for pact in [Pact::None, Pact::NonAggression, Pact::Alliance] {
            assert_eq!(demand_reply(-1, pact, 3), DemandReply::Refuse);
            assert_eq!(
                demand_reply(0, pact, 3),
                if pact == Pact::None {
                    DemandReply::Refuse
                } else {
                    DemandReply::Accept
                }
            );
            assert_eq!(demand_reply(1, pact, 3), DemandReply::Accept);
            for score in [-1, 0, 1] {
                assert_eq!(demand_reply(score, pact, 6), DemandReply::War);
            }
        }
    }
}
