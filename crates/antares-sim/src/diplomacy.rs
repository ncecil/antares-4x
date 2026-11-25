//! Political commitments are bilateral. Knowledge, timers and history belong to each ruler.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pact {
    #[default]
    None,
    NonAggression,
    Alliance,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PublicRelation {
    #[default]
    Neutral,
    NonAggression,
    Alliance,
    War,
}
impl PublicRelation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "No pact",
            Self::NonAggression => "Non-aggression pact",
            Self::Alliance => "Alliance",
            Self::War => "War",
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relationship {
    pub pact: Pact,
    #[serde(default)]
    pub trade: Option<TreatyAccount>,
    #[serde(default)]
    pub research: Option<TreatyAccount>,
    /// Twentieths of qualifying income paid to this partner.
    #[serde(default)]
    pub tribute: u8,
    #[serde(default)]
    pub reported: PublicRelation,
    pub willingness: i16,
    pub disposition: i16,
    pub ceasefire: u16,
    pub recalled: bool,
    #[serde(default)]
    pub ignored: bool,
    pub last_incident: Option<EmpireId>,
    pub war_since: Option<u32>,
    age: u16,
    pub(crate) responses: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terms {
    Trade,
    Research,
    EndTrade,
    EndResearch,
    EndTribute,
    Peace,
    NonAggression,
    Alliance,
    BreakPact,
    War,
    Recall,
    SendAmbassador,
}
impl Terms {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trade => "Trade agreement",
            Self::Research => "Research agreement",
            Self::EndTrade => "End trade agreement",
            Self::EndResearch => "End research agreement",
            Self::EndTribute => "End tribute",
            Self::Peace => "Peace treaty",
            Self::NonAggression => "Non-aggression pact",
            Self::Alliance => "Alliance",
            Self::BreakPact => "Break pact",
            Self::War => "Declare war",
            Self::Recall => "Recall ambassador",
            Self::SendAmbassador => "Send ambassador",
        }
    }
    fn proposal(self) -> bool {
        matches!(
            self,
            Self::Trade | Self::Research | Self::Peace | Self::NonAggression | Self::Alliance
        )
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Emissary {
    pub id: u64,
    pub from: EmpireId,
    pub to: EmpireId,
    pub terms: Terms,
    #[serde(default)]
    pub payment: Option<Deal>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Diplomacy {
    pairs: BTreeMap<EmpireId, BTreeMap<EmpireId, Relationship>>,
    offers: BTreeMap<u64, Emissary>,
    pub(crate) next: u64,
    #[serde(default)]
    pub(crate) transactions: BTreeMap<u64, DealOffer>,
    #[serde(default)]
    pub(crate) concessions: Vec<Concession>,
    wars: BTreeMap<EmpireId, Vec<EmpireId>>,
}
impl Empire {
    pub fn ruler(&self) -> &str {
        self.ruler_name.as_deref().unwrap_or(&self.name)
    }
    pub fn diplomatic_profile(&self) -> Option<(usize, usize)> {
        self.government_plan
            .map(|p| (usize::from(p.personality), p.objective))
    }
}
impl GameState {
    pub fn relationship(&self, a: EmpireId, b: EmpireId) -> Option<&Relationship> {
        self.diplomacy.pairs.get(&a)?.get(&b)
    }
    pub(crate) fn foreign_office(&mut self, a: EmpireId, b: EmpireId) -> &mut Relationship {
        self.diplomacy
            .pairs
            .entry(a)
            .or_default()
            .entry(b)
            .or_default()
    }
    pub fn incoming_offers(&self, owner: EmpireId) -> impl Iterator<Item = &Emissary> {
        self.diplomacy.offers.values().filter(move |o| {
            o.to == owner && !self.empires[&o.from].eliminated && !self.empires[&owner].eliminated
        })
    }
    pub fn allied(&self, a: EmpireId, b: EmpireId) -> bool {
        self.relationship(a, b)
            .is_some_and(|r| r.pact == Pact::Alliance)
            && !self.empires[&b].eliminated
            && !self.at_war(a, b)
    }
    pub(crate) fn protected(&self, a: EmpireId, b: EmpireId) -> bool {
        !self.at_war(a, b)
            && self
                .relationship(a, b)
                .is_some_and(|r| r.pact != Pact::None || r.ceasefire > 0)
    }
    pub(crate) fn register_contacts(&mut self, legacy: bool, events: &mut Vec<TurnEvent>) {
        let pairs: Vec<_> = self
            .empires
            .values()
            .flat_map(|e| {
                e.visible_empires
                    .union(&e.intel.past_contacts)
                    .copied()
                    .filter(|b| *b != e.id)
                    .map(|b| (e.id, b))
            })
            .chain(self.war_contacts().flat_map(|(a, b)| [(a, b), (b, a)]))
            .collect();
        for (a, b) in pairs {
            if self.relationship(a, b).is_none() && self.empires.contains_key(&b) {
                let war = self.at_war(a, b).then_some(self.turn);
                let r = self.foreign_office(a, b);
                r.war_since = war;
                if legacy && war.is_some() {
                    r.reported = PublicRelation::War;
                }
                if !legacy && !self.empires[&b].eliminated {
                    events.push(TurnEvent::FirstContact {
                        observer: a,
                        other: b,
                    });
                }
            }
        }
    }
    fn diplomatic_notice(&self, observer: EmpireId, other: EmpireId, message: String) -> TurnEvent {
        TurnEvent::Diplomatic {
            initiator: None,
            observer,
            other,
            message,
        }
    }
    pub(crate) fn persona(&self, a: EmpireId) -> usize {
        self.empires[&a]
            .government_plan
            .map_or(3, |p| p.personality as usize)
    }
    pub fn audience(&self, a: EmpireId, b: EmpireId) -> Result<(), CommandError> {
        let r = self
            .relationship(a, b)
            .ok_or(CommandError::Order("No contact with this ruler"))?;
        if self.empires[&b].eliminated || !self.empires[&a].visible_empires.contains(&b) {
            return Err(CommandError::Order("Communication unavailable"));
        }
        if r.recalled || self.relationship(b, a).is_some_and(|r| r.recalled) {
            return Err(CommandError::Order("Ambassador recalled"));
        }
        if self.relationship(b, a).is_some_and(|r| r.willingness < -99) {
            return Err(CommandError::Order("This ruler refuses an audience"));
        }
        Ok(())
    }
    pub fn political_actions(&self, c: &ContentRegistry, a: EmpireId, b: EmpireId) -> Vec<Terms> {
        use Terms::*;
        let Some(r) = self.relationship(a, b) else {
            return vec![];
        };
        if self.empires[&b].eliminated
            || self.empires[&a].eliminated
            || !self.empires[&a].visible_empires.contains(&b)
        {
            return vec![];
        }
        let mut result = vec![if r.recalled { SendAmbassador } else { Recall }];
        let war = self.at_war(a, b);
        if !war && !self.diplomacy.wars.get(&a).is_some_and(|w| w.contains(&b)) {
            result.push(War)
        }
        if r.pact != Pact::None {
            result.push(BreakPact)
        }
        if self.audience(a, b).is_err() {
            return result;
        }
        if war {
            result.push(Peace)
        } else if ![a, b]
            .iter()
            .any(|id| self.empires[id].race(c).trait_levels[19] > 0)
        {
            result.push(if r.trade.is_some() { EndTrade } else { Trade });
            result.push(if r.research.is_some() {
                EndResearch
            } else {
                Research
            });
            if r.tribute != 0 {
                result.push(EndTribute);
            }
            match r.pact {
                Pact::None => result.push(NonAggression),
                Pact::NonAggression => result.push(Alliance),
                Pact::Alliance => (),
            }
        }
        result
    }
    pub(crate) fn notice_pair(
        &self,
        a: EmpireId,
        b: EmpireId,
        detail: &str,
        events: &mut Vec<TurnEvent>,
    ) {
        for (observer, other) in [(a, b), (b, a)] {
            events.push(TurnEvent::Diplomatic {
                observer,
                other,
                initiator: Some(a),
                message: format!("{} · {detail}", self.empires[&other].name),
            });
        }
    }
    pub(crate) fn negotiate(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        terms: Terms,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        if !self.political_actions(c, a, b).contains(&terms) {
            return Err(CommandError::Order(
                "These diplomatic terms are unavailable",
            ));
        }
        if terms.proposal() {
            if self.diplomacy.offers.values().any(|o| {
                (o.from == a && o.to == b) || (o.payment.is_some() && o.from == b && o.to == a)
            }) {
                return Err(CommandError::Order("An emissary already awaits a reply"));
            }
            if self.empires[&b].is_human {
                let id = self.diplomacy.next;
                self.diplomacy.next = id.checked_add(1).ok_or(CommandError::LimitReached)?;
                self.diplomacy.offers.insert(
                    id,
                    Emissary {
                        id,
                        from: a,
                        to: b,
                        terms,
                        payment: None,
                    },
                );
                events.push(self.diplomatic_notice(
                    b,
                    a,
                    format!("{} proposes a {}.", self.empires[&a].name, terms.label()),
                ));
            } else {
                let score = self.proposal_score(c, a, b, terms);
                let accept = score >= 0;
                if self.empires[&a].is_human
                    && (-75..0).contains(&score)
                    && matches!(terms, Terms::Peace | Terms::Alliance | Terms::NonAggression)
                    && (terms == Terms::Peace
                        || self.rng.index(if terms == Terms::Alliance { 4 } else { 2 }) == 0)
                    && let Some(payment) =
                        self.treaty_payment(c, a, b, terms, if score < -50 { 8 } else { 4 })?
                {
                    let id = self.diplomacy.next;
                    self.diplomacy.next = id.checked_add(1).ok_or(CommandError::LimitReached)?;
                    self.diplomacy.offers.insert(
                        id,
                        Emissary {
                            id,
                            from: b,
                            to: a,
                            terms,
                            payment: Some(payment),
                        },
                    );
                    events.push(self.diplomatic_notice(
                        a,
                        b,
                        format!(
                            "{} requests a concession for {}",
                            self.empires[&b].name,
                            terms.label()
                        ),
                    ));
                    return Ok(());
                }
                self.settle_proposal(c, a, b, terms, accept, events);
            }
        } else {
            match terms {
                Terms::EndTrade | Terms::EndResearch => {
                    for (from, to) in [(a, b), (b, a)] {
                        let r = self.foreign_office(from, to);
                        if terms == Terms::EndTrade {
                            r.trade = None;
                        } else {
                            r.research = None;
                        }
                    }
                    let r = self.foreign_office(b, a);
                    r.disposition = (r.disposition - 10).max(-100);
                }
                Terms::EndTribute => self.foreign_office(a, b).tribute = 0,
                Terms::War => {
                    self.diplomacy.wars.entry(a).or_default().push(b);
                }
                Terms::BreakPact => {
                    self.breach(a, b, events);
                    self.change_pact(c, a, b, Pact::None);
                }
                Terms::Recall | Terms::SendAmbassador => {
                    self.foreign_office(a, b).recalled = terms == Terms::Recall
                }
                _ => unreachable!(),
            }
            self.notice_pair(
                a,
                b,
                if terms == Terms::War {
                    "War declaration issued for next turn"
                } else {
                    terms.label()
                },
                events,
            );
        }
        Ok(())
    }
    fn proposal_score(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        terms: Terms,
    ) -> i32 {
        let r = self.relationship(b, a).cloned().unwrap_or_default();
        let race = self.empires[&a].race(c);
        let bonus = self.empire_skill(c, a, 4, false) + 50 * i32::from(race.trait_levels[20])
            - 50 * i32::from(race.trait_levels[19])
            + 25 * i32::from(race.trait_levels[25])
            + 30 * i32::from(self.empires[&a].known_techs.contains("xeno_psychology"));
        let resistance = match terms {
            Terms::Trade => 60,
            Terms::Research => 40,
            Terms::NonAggression => 75,
            Terms::Alliance => 125,
            Terms::Peace => 50,
            _ => 0,
        };
        let score = self.rng.index(100) as i32
            + 1
            + i32::from(r.willingness)
            + i32::from(r.disposition)
            + i32::from(c.civilization.relation_modifiers[self.persona(b)])
            + bonus
            - resistance;
        let cost = 21 + self.rng.index(30) as i16;
        let other = self.foreign_office(b, a);
        other.willingness = (other.willingness - cost).max(-200);
        if terms == Terms::Alliance && r.disposition < 50
            || terms == Terms::Peace
                && !r
                    .war_since
                    .is_some_and(|t| self.turn.saturating_sub(t) >= 10)
        {
            i32::MIN
        } else {
            score
        }
    }
    pub(crate) fn answer(
        &mut self,
        c: &ContentRegistry,
        actor: EmpireId,
        id: u64,
        accept: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        if self.diplomacy.transactions.contains_key(&id) {
            return self.answer_deal(c, actor, id, accept, events);
        }
        let o = self
            .diplomacy
            .offers
            .get(&id)
            .cloned()
            .ok_or(CommandError::Order("This offer has expired"))?;
        if o.to != actor {
            return Err(CommandError::NotOwner);
        }
        let (proposer, recipient) = if o.payment.is_some() {
            (o.to, o.from)
        } else {
            (o.from, o.to)
        };
        if accept
            && !self
                .political_actions(c, proposer, recipient)
                .contains(&o.terms)
        {
            return Err(CommandError::Order(
                "The terms changed. Dismiss this offer.",
            ));
        }
        if accept && let Some(payment) = &o.payment {
            self.pay_counteroffer(c, proposer, recipient, payment, events)?;
        }
        self.diplomacy.offers.remove(&id);
        self.settle_proposal(c, proposer, recipient, o.terms, accept, events);
        Ok(())
    }
    fn settle_proposal(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        terms: Terms,
        accept: bool,
        events: &mut Vec<TurnEvent>,
    ) {
        if accept && matches!(terms, Terms::Trade | Terms::Research) {
            self.open_accounts(c, a, b, terms == Terms::Research);
        } else if accept {
            if terms == Terms::Peace {
                self.encounters.wars.remove(&(a.min(b), a.max(b)));
            }
            self.change_pact(
                c,
                a,
                b,
                match terms {
                    Terms::NonAggression => Pact::NonAggression,
                    Terms::Alliance => Pact::Alliance,
                    _ => Pact::None,
                },
            );
            for (from, to) in [(a, b), (b, a)] {
                let duration = c.civilization.peace_duration[self.persona(from)];
                let r = self.foreign_office(from, to);
                r.war_since = None;
                r.ceasefire = r.ceasefire.saturating_add(match terms {
                    Terms::NonAggression => duration + duration / 2,
                    Terms::Alliance => 2 * duration,
                    _ => duration,
                });
            }
            self.retire_invasions();
            self.refresh_blockades();
        }
        let r = self.foreign_office(a, b);
        r.responses = r.responses.saturating_add(1);
        if !accept {
            r.disposition = (r.disposition - 5).max(-100);
        }
        self.notice_pair(
            a,
            b,
            &format!(
                "{} {}",
                terms.label(),
                if accept { "accepted" } else { "refused" }
            ),
            events,
        );
    }
    fn breach(&mut self, a: EmpireId, b: EmpireId, events: &mut Vec<TurnEvent>) {
        let witnesses: Vec<_> = self
            .empires
            .values()
            .filter(|e| {
                e.id != a
                    && !e.eliminated
                    && (e.id == b
                        || e.visible_empires.contains(&a) && e.visible_empires.contains(&b))
            })
            .map(|e| e.id)
            .collect();
        for w in witnesses {
            let r = self.foreign_office(w, a);
            r.last_incident = Some(a);
            r.disposition = (r.disposition - if w == b { 50 } else { 20 }).max(-100);
            events.push(self.diplomatic_notice(
                w,
                a,
                format!(
                    "{} broke its pact with {}.",
                    self.empires[&a].name, self.empires[&b].name
                ),
            ));
        }
    }
    pub(crate) fn change_pact(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        pact: Pact,
    ) {
        let lost = self.allied(a, b) && pact != Pact::Alliance;
        for (from, to) in [(a, b), (b, a)] {
            let r = self.foreign_office(from, to);
            r.pact = pact;
            if pact == Pact::None {
                r.ceasefire = 0;
            }
        }
        if lost {
            self.revalidate_courses(c, &[a, b]);
        }
        self.retire_invasions();
    }
    pub(crate) fn revalidate_courses(&mut self, c: &ContentRegistry, owners: &[EmpireId]) {
        let invalid: Vec<_> = self
            .fleets
            .values()
            .filter_map(|f| {
                let FleetLocation::InTransit {
                    origin,
                    destination,
                } = f.location
                else {
                    return None;
                };
                (owners.contains(&f.owner)
                    && !f.returning
                    && !self.is_star_in_fuel_range(c, f.owner, f.id, destination))
                .then_some((f.id, origin, destination))
            })
            .collect();
        for (id, origin, destination) in invalid {
            let f = self.fleets.get_mut(&id).unwrap();
            f.location = FleetLocation::InTransit {
                origin: destination,
                destination: origin,
            };
            f.jump_lane = false;
            f.returning = true;
            for s in &f.ships {
                self.missions.remove(s);
                self.ships.get_mut(s).unwrap().ai_mission = 0;
            }
        }
    }
    pub(crate) fn advance_relations(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        self.execute_concessions(c, events)?;
        for row in self.diplomacy.pairs.values_mut() {
            for r in row.values_mut() {
                r.age = r.age.saturating_add(1);
                r.ceasefire = r.ceasefire.saturating_sub(1);
                if r.willingness < 0 {
                    r.willingness = (r.willingness + 10).min(0);
                }
                if r.pact != Pact::None {
                    r.disposition = (r.disposition + 1).min(100);
                }
            }
        }
        for (a, targets) in std::mem::take(&mut self.diplomacy.wars) {
            for b in targets {
                if self.empires[&a].eliminated || self.empires[&b].eliminated || self.at_war(a, b) {
                    continue;
                }
                if self
                    .relationship(a, b)
                    .is_some_and(|r| r.pact != Pact::None)
                {
                    self.breach(a, b, events);
                }
                self.change_pact(c, a, b, Pact::None);
                self.declare_war(a, b);
                self.notice_pair(a, b, "At war", events);
            }
        }
        self.refresh_blockades();
        Ok(())
    }
    pub(crate) fn publish_relations(&mut self, events: &mut Vec<TurnEvent>) {
        let pairs: Vec<_> = self
            .diplomacy
            .pairs
            .iter()
            .flat_map(|(&a, row)| row.keys().filter(move |&&b| a < b).map(move |&b| (a, b)))
            .collect();
        for (a, b) in pairs {
            if self.empires[&a].eliminated || self.empires[&b].eliminated {
                continue;
            }
            let r = &self.diplomacy.pairs[&a][&b];
            let actual = if self.at_war(a, b) {
                PublicRelation::War
            } else {
                match r.pact {
                    Pact::None => PublicRelation::Neutral,
                    Pact::NonAggression => PublicRelation::NonAggression,
                    Pact::Alliance => PublicRelation::Alliance,
                }
            };
            if actual == r.reported {
                continue;
            }
            self.foreign_office(a, b).reported = actual;
            self.foreign_office(b, a).reported = actual;
            for e in self
                .empires
                .values()
                .filter(|e| !e.eliminated && e.id != a && e.id != b)
            {
                let known = &e.visible_empires;
                if !known.contains(&a) && !known.contains(&b) {
                    continue;
                }
                let name = |id| {
                    if known.contains(&id) {
                        self.empires[&id].name.as_str()
                    } else {
                        "an unidentified empire"
                    }
                };
                events.push(TurnEvent::Diplomatic {
                    observer: e.id,
                    other: if known.contains(&a) { a } else { b },
                    initiator: Some(a),
                    message: format!("{} and {} · {}", name(a), name(b), actual.label()),
                });
            }
        }
    }
    pub(crate) fn emissaries(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        self.diplomacy
            .offers
            .retain(|_, o| !self.empires[&o.from].eliminated && !self.empires[&o.to].eliminated);
        self.diplomacy
            .transactions
            .retain(|_, o| !self.empires[&o.from].eliminated && !self.empires[&o.to].eliminated);
        if self.conventional_winner().is_some() {
            return Ok(());
        }
        let pairs: Vec<_> = self
            .empires
            .values()
            .filter(|e| !e.is_human && !e.eliminated)
            .flat_map(|e| e.visible_empires.iter().map(|b| (e.id, *b)))
            .collect();
        for (a, b) in pairs {
            let Some(r) = self.relationship(a, b).cloned() else {
                continue;
            };
            if self.empires[&b].eliminated
                || self
                    .diplomacy
                    .offers
                    .values()
                    .any(|o| o.from == a && o.to == b)
                || self.incoming_deals(b).any(|o| o.from == a)
                || self.relationship(b, a).is_some_and(|rel| rel.ignored)
                || r.age < 2
            {
                continue;
            }
            let actions = self.political_actions(c, a, b);
            let personality = self.persona(a);
            let modifier = i32::from(c.civilization.relation_modifiers[personality]);
            let resistance = (10 - i32::from(r.willingness) / 20 + i32::from(r.responses) * 3
                - modifier / 5
                + self.difficulty as i32 * 4)
                .clamp(0, 40);
            let bound = i32::from(r.age) / (1 + resistance * resistance / 50);
            if self.rng.index(100) as i32 + 1 > bound {
                continue;
            }
            let strength = |id| {
                self.ship_worths(c, id)
                    .values()
                    .map(|n| i64::from(*n))
                    .sum::<i64>()
                    + 1
            };
            let mut ratio = (strength(a) * 100 / strength(b)).min(800);
            for _ in self
                .empires
                .keys()
                .filter(|e| **e != b && self.at_war(a, **e))
            {
                ratio /= 2;
            }
            let mut choice = None;
            for _ in 0..3 {
                let term = match self.rng.index(20) + 1 {
                    1..=3 => Terms::Trade,
                    4..=5 => Terms::Research,
                    6..=9 => Terms::NonAggression,
                    16..=18 => Terms::Alliance,
                    _ => continue,
                };
                if actions.contains(&term) {
                    choice = Some(term)
                }
            }
            let war = self.at_war(a, b);
            if war
                && actions.contains(&Terms::Peace)
                && r.war_since
                    .is_some_and(|t| self.turn.saturating_sub(t) >= 10)
                && ratio < 120
            {
                choice = Some(Terms::Peace);
            }
            if !war
                && !self.protected(a, b)
                && actions.contains(&Terms::War)
                && (r.disposition < -35 || personality <= 2 && ratio >= 100)
            {
                choice = Some(Terms::War);
            }
            if choice.is_none() && !war && r.pact != Pact::None {
                let exchange = self
                    .deal_choices(c, a, b)
                    .into_iter()
                    .find(|d| matches!(d, Deal::Exchange { .. }));
                if let Some(deal) = exchange {
                    self.foreign_office(a, b).age = 0;
                    events.extend(self.apply_command(
                        c,
                        a,
                        PlayerCommand::OfferDeal { other: b, deal },
                    )?);
                }
            }
            let Some(terms) = choice else { continue };
            if terms.proposal()
                && !war
                && ((self
                    .rng
                    .index((500 - 50 * self.difficulty as i32 + 2 * modifier).max(1) as usize)
                    + 1) as i64)
                    < ratio
            {
                continue;
            }
            self.foreign_office(a, b).age = 0;
            events.extend(self.apply_command(
                c,
                a,
                PlayerCommand::Negotiate { other: b, terms },
            )?);
        }
        Ok(())
    }
    pub(crate) fn validate_diplomacy(&self) -> Result<(), SaveError> {
        let valid = |a: EmpireId, b: EmpireId| {
            a != b && self.empires.contains_key(&a) && self.empires.contains_key(&b)
        };
        if !self.valid_deals()
            || self.diplomacy.pairs.iter().any(|(a, row)| {
                row.iter().any(|(b, r)| {
                    !valid(*a, *b)
                        || r.tribute > 2
                        || [r.trade, r.research]
                            .into_iter()
                            .flatten()
                            .any(|v| v.target < 0 || v.current > v.target)
                        || self.relationship(*b, *a).is_none_or(|v| {
                            r.pact != v.pact
                                || r.trade.is_some() != v.trade.is_some()
                                || r.research.is_some() != v.research.is_some()
                        }) && (r.pact != Pact::None || r.trade.is_some() || r.research.is_some())
                })
            })
            || self.diplomacy.offers.iter().any(|(id, o)| {
                *id != o.id
                    || *id >= self.diplomacy.next
                    || !valid(o.from, o.to)
                    || !o.terms.proposal()
                    || o.payment.as_ref().is_some_and(|d| match d {
                        Deal::GiftCash(n) => !(1..=32000).contains(n),
                        Deal::GiftTech(t) => t.is_empty(),
                        Deal::GiveSystem(s) => {
                            o.terms != Terms::Peace || !self.stars.contains_key(s)
                        }
                        Deal::PayTribute(n) => o.terms != Terms::Peace || !(1..=2).contains(n),
                        _ => true,
                    })
            })
            || self
                .diplomacy
                .wars
                .iter()
                .any(|(a, v)| v.iter().any(|b| !valid(*a, *b)))
        {
            return Err(SaveError::InvalidState(
                "Invalid diplomatic parties, pact or offer".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(c: &ContentRegistry) -> GameState {
        let mut g = GameState::new_campaign(
            c,
            GalaxyConfig {
                seed: 6,
                size_id: "small".into(),
                empire_count: 3,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
        )
        .unwrap();
        for e in g.empires.values_mut() {
            e.visible_empires = (0..3).map(EmpireId).filter(|id| *id != e.id).collect();
        }
        g.register_contacts(true, &mut vec![]);
        g
    }
    #[test]
    fn conditional_treaty_is_paid_once_and_can_be_refused_after_reload() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b] = [0, 1].map(EmpireId);
        g.empires.get_mut(&a).unwrap().treasury = 1000;
        g.diplomacy.offers.insert(
            0,
            Emissary {
                id: 0,
                from: b,
                to: a,
                terms: Terms::NonAggression,
                payment: Some(Deal::GiftCash(400)),
            },
        );
        g.diplomacy.next = 1;
        let mut refused = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        refused
            .apply_command(
                &c,
                a,
                PlayerCommand::Answer {
                    offer: 0,
                    accept: false,
                },
            )
            .unwrap();
        assert_eq!(refused.empires[&a].treasury, 1000);
        assert_eq!(refused.relationship(a, b).unwrap().pact, Pact::None);
        let before = g.empires[&b].treasury;
        let answer = PlayerCommand::Answer {
            offer: 0,
            accept: true,
        };
        g.apply_command(&c, a, answer.clone()).unwrap();
        assert_eq!(g.empires[&a].treasury, 600);
        assert_eq!(g.empires[&b].treasury, before + 400);
        assert_eq!(g.relationship(a, b).unwrap().pact, Pact::NonAggression);
        assert!(g.apply_command(&c, a, answer).is_err());
    }
    #[test]
    fn competing_emissaries_witnessed_breach_and_restricted_audience() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b, w] = [0, 1, 2].map(EmpireId);
        let mut prefs = g.empires[&b].government_plan.unwrap();
        prefs.personality = 5;
        g.empires.get_mut(&b).unwrap().government_plan = Some(prefs);
        g.foreign_office(b, a).ceasefire = 33;
        for sender in [b, w] {
            g.apply_command(
                &c,
                sender,
                PlayerCommand::Negotiate {
                    other: a,
                    terms: Terms::NonAggression,
                },
            )
            .unwrap();
        }
        let offers = g.incoming_offers(a).cloned().collect::<Vec<_>>();
        assert_eq!(offers.len(), 2);
        let base = g.clone();
        let accept = PlayerCommand::Answer {
            offer: offers[0].id,
            accept: true,
        };
        assert_eq!(
            g.apply_command(&c, w, accept.clone()),
            Err(CommandError::NotOwner)
        );
        assert_eq!(g, base);
        let mut reloaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for game in [&mut g, &mut reloaded] {
            game.apply_command(&c, a, accept.clone()).unwrap();
            assert!(game.apply_command(&c, a, accept.clone()).is_err());
            assert_eq!(game.relationship(b, a).unwrap().ceasefire, 93);
            assert_eq!(game.incoming_offers(a).count(), 1);
            game.apply_command(&c, a, PlayerCommand::EndTurn).unwrap();
            assert_eq!(game.relationship(b, a).unwrap().ceasefire, 92);
            game.apply_command(
                &c,
                a,
                PlayerCommand::Negotiate {
                    other: b,
                    terms: Terms::War,
                },
            )
            .unwrap();
            assert!(!game.at_war(a, b));
            let events = game.apply_command(&c, a, PlayerCommand::EndTurn).unwrap();
            assert!(game.at_war(a, b));
            assert_eq!(game.relationship(w, a).unwrap().last_incident, Some(a));
            assert!(events.iter().any(|e|matches!(e,TurnEvent::Diplomatic{observer,other,..} if *observer==w && *other==a)));
        }
        assert_eq!(g, reloaded);
        let mut fresh = base;
        fresh.empires.get_mut(&w).unwrap().eliminated = true;
        assert!(
            fresh
                .apply_command(
                    &c,
                    a,
                    PlayerCommand::Answer {
                        offer: offers[1].id,
                        accept: true
                    }
                )
                .is_err()
        );
        assert_eq!(fresh.incoming_offers(a).count(), 1);
        fresh.empires.get_mut(&b).unwrap().race_id = "silicoid".into();
        assert!(!fresh.political_actions(&c, a, b).contains(&Terms::Alliance));
        assert!(
            !fresh
                .political_actions(&c, a, b)
                .contains(&Terms::NonAggression)
        );
        assert!(fresh.political_actions(&c, a, b).contains(&Terms::War));
        let mut events = vec![];
        fresh.register_contacts(false, &mut events);
        assert!(events.is_empty());
    }
    #[test]
    fn allied_ports_extend_routes_until_break_and_protect_objective() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let (a, b) = (EmpireId(0), EmpireId(1));
        let port = g.colonies.values().find(|v| v.owner == b).unwrap().star_id;
        assert!(!g.supply_stars(a).contains(&port));
        g.change_pact(&c, a, b, Pact::Alliance);
        assert!(g.supply_stars(a).contains(&port));
        assert!(g.protected(a, b));
        g.apply_command(
            &c,
            a,
            PlayerCommand::Negotiate {
                other: b,
                terms: Terms::BreakPact,
            },
        )
        .unwrap();
        assert!(!g.supply_stars(a).contains(&port));
        assert!(!g.protected(a, b));
    }
}
