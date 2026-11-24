//! Empire-owned agents and observer-specific incident reports.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpyMission {
    #[default]
    Hide,
    Espionage,
    Sabotage,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    pub count: u32,
    pub mission: SpyMission,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpyIncident {
    pub id: u64,
    pub actor: EmpireId,
    pub victim: EmpireId,
    pub candidate: EmpireId,
    pub outcome: String,
    penalty: i16,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Espionage {
    pub(crate) defense: BTreeMap<EmpireId, u32>,
    networks: BTreeMap<EmpireId, BTreeMap<EmpireId, Network>>,
    suspended: BTreeMap<EmpireId, BTreeMap<EmpireId, u16>>,
    pending: BTreeMap<u64, SpyIncident>,
    next: u64,
}
fn count_bonus(n: u32) -> i32 {
    (match n {
        0..=5 => 2 * n,
        6..=10 => n + 5,
        _ => 15 + (n - 10) / 2,
    })
    .min(i32::MAX as u32) as i32
}
fn qualifies(mission: SpyMission, score: i32, natural: i32) -> bool {
    match mission {
        SpyMission::Hide => false,
        SpyMission::Espionage => score >= 80 || natural == 100,
        SpyMission::Sabotage => score >= 70 || natural == 100,
    }
}
fn can_frame(score: i32, natural: i32) -> bool {
    score >= 90 || natural == 100
}
impl GameState {
    pub fn home_agents(&self, a: EmpireId) -> u32 {
        self.espionage.defense.get(&a).copied().unwrap_or(0)
    }
    pub fn network(&self, a: EmpireId, b: EmpireId) -> Network {
        self.espionage
            .networks
            .get(&a)
            .and_then(|r| r.get(&b))
            .copied()
            .unwrap_or_default()
    }
    pub fn spy_suspension(&self, a: EmpireId, b: EmpireId) -> u16 {
        self.espionage
            .suspended
            .get(&a)
            .and_then(|r| r.get(&b))
            .copied()
            .unwrap_or(0)
    }
    pub fn agent_count(&self, a: EmpireId) -> u64 {
        u64::from(self.home_agents(a))
            + self
                .espionage
                .networks
                .get(&a)
                .into_iter()
                .flat_map(|r| r.values())
                .map(|n| u64::from(n.count))
                .sum::<u64>()
    }
    pub fn pending_frames(&self, actor: EmpireId) -> impl Iterator<Item = &SpyIncident> {
        self.espionage
            .pending
            .values()
            .filter(move |p| p.actor == actor)
    }
    pub(crate) fn validate_networks(&self) -> Result<(), SaveError> {
        let known = |id| self.empires.contains_key(&id);
        if self.espionage.defense.keys().any(|id| !known(*id))
            || self.espionage.networks.iter().any(|(a, row)| {
                !known(*a)
                    || row.iter().any(|(b, n)| {
                        a == b || !known(*b) || (n.count == 0 && n.mission == SpyMission::Hide)
                    })
            })
            || self
                .espionage
                .suspended
                .iter()
                .any(|(a, row)| !known(*a) || row.keys().any(|b| a == b || !known(*b)))
            || self.espionage.pending.iter().any(|(key, i)| {
                *key != i.id
                    || i.id >= self.espionage.next
                    || [i.actor, i.victim, i.candidate].iter().any(|e| !known(*e))
                    || i.actor == i.victim
                    || i.actor == i.candidate
                    || i.candidate == i.victim
            })
        {
            return Err(SaveError::InvalidState(
                "Invalid intelligence network or incident".into(),
            ));
        }
        Ok(())
    }
    /// Reconcile all edited foreign groups against the domestic pool in one transaction.
    pub(crate) fn deploy_spies(
        &mut self,
        a: EmpireId,
        draft: &BTreeMap<EmpireId, Network>,
    ) -> Result<(), CommandError> {
        let mut home = i128::from(self.home_agents(a));
        for (&b, n) in draft {
            if a == b
                || self.empires.get(&b).is_none_or(|e| e.eliminated)
                || self.relationship(a, b).is_none()
            {
                return Err(CommandError::Order("Select a living, contacted government"));
            }
            if n.count > 0 && self.spy_suspension(a, b) > 0 {
                return Err(CommandError::Order(
                    "Spying is suspended by diplomatic agreement",
                ));
            }
            home += i128::from(self.network(a, b).count) - i128::from(n.count);
        }
        if home < 0 {
            return Err(CommandError::Order("Train or recall another spy first"));
        }
        let home = u32::try_from(home).map_err(|_| CommandError::LimitReached)?;
        self.espionage.defense.insert(a, home);
        let row = self.espionage.networks.entry(a).or_default();
        for (&b, &network) in draft {
            if network == Network::default() {
                row.remove(&b);
            } else {
                row.insert(b, network);
            }
        }
        Ok(())
    }
    pub(crate) fn assign_spies(
        &mut self,
        a: EmpireId,
        b: EmpireId,
        count: u32,
        mission: SpyMission,
    ) -> Result<(), CommandError> {
        self.deploy_spies(a, &BTreeMap::from([(b, Network { count, mission })]))
    }
    pub(crate) fn suspend_spies(
        &mut self,
        a: EmpireId,
        b: EmpireId,
        duration: u16,
    ) -> Result<(), CommandError> {
        self.assign_spies(a, b, 0, SpyMission::Hide)?;
        self.espionage
            .suspended
            .entry(a)
            .or_default()
            .insert(b, duration);
        Ok(())
    }
    pub(crate) fn surrender_agents(
        &mut self,
        from: EmpireId,
        to: EmpireId,
    ) -> Result<(), CommandError> {
        let total = u64::from(self.home_agents(to)) + self.agent_count(from);
        self.espionage.defense.insert(
            to,
            u32::try_from(total).map_err(|_| CommandError::LimitReached)?,
        );
        self.espionage.defense.remove(&from);
        self.espionage.networks.remove(&from);
        Ok(())
    }
    pub fn spy_modifiers(&self, c: &ContentRegistry, a: EmpireId) -> (i32, i32) {
        let e = &self.empires[&a];
        let race = e.race(c);
        let traits = race.trait_levels;
        let stock = usize::try_from(traits[9])
            .ok()
            .and_then(|v| v.checked_sub(1))
            .map_or(0, |v| c.civilization.trait_bonuses[9][v] as i32);
        let research: i32 = e
            .known_techs
            .iter()
            .filter_map(|id| c.techs.get(id))
            .map(|t| match t.application {
                Some(43 | 114 | 147 | 173) => 10,
                Some(182) => 5,
                _ => 0,
            })
            .sum();
        let base = stock + research + 10 * i32::from(traits[25]);
        let (index, upgrade) = match race.government {
            Government::Feudal => (0, "confederation"),
            Government::Dictatorship => (2, "imperium"),
            Government::Democracy => (4, "federation"),
            Government::Unification => (6, "galactic_unification"),
        };
        (
            base + self.empire_skill(c, a, 14, false),
            base + self.counterspy(c, a)
                + i32::from(
                    c.civilization.spy_government_defense
                        [index + usize::from(e.known_techs.contains(upgrade))],
                ),
        )
    }
    fn theft_candidates(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
    ) -> Vec<(String, u32)> {
        let actor = &self.empires[&a];
        let active = actor
            .active_research
            .as_deref()
            .and_then(|key| c.research_field(key))
            .map(|f| &f.id);
        let mut pool: Vec<_> = self.empires[&b]
            .known_techs
            .iter()
            .filter_map(|key| {
                let t = c.techs.get(key)?;
                let f = c.research_field(key)?;
                (actor.receives_outside(c, t)
                    && f.original != 0
                    && Some(&f.id) != active
                    && f.cost > 0)
                    .then_some((t.application, key.clone(), f.cost as u32))
            })
            .collect();
        pool.sort_by_key(|p| p.0);
        pool.into_iter().map(|(_, id, cost)| (id, cost)).collect()
    }
    fn choose_spy_target<T>(&mut self, pool: Vec<(T, u32)>) -> Option<T> {
        let mut total = 0usize;
        let mut chosen = None;
        for (id, cost) in pool {
            total += cost as usize;
            if cost > 0 && self.rng.index(total) < cost as usize {
                chosen = Some(id);
            }
        }
        chosen
    }
    fn frame_candidate(
        &mut self,
        a: EmpireId,
        b: EmpireId,
        application: Option<&str>,
    ) -> Option<EmpireId> {
        let mut choices: BTreeMap<u8, (usize, EmpireId)> = BTreeMap::new();
        for e in self.empires.values().rev().filter(|e| {
            e.id != a
                && e.id != b
                && !e.eliminated
                && e.visible_empires.contains(&a)
                && e.visible_empires.contains(&b)
                && application.is_none_or(|s| !e.known_techs.contains(s))
        }) {
            let priority = if self.at_war(a, e.id) {
                0
            } else {
                match self.relationship(a, e.id).map(|r| r.pact) {
                    Some(Pact::Alliance) => 3,
                    Some(Pact::NonAggression) => 2,
                    _ => 1,
                }
            };
            let entry = choices.entry(priority).or_insert((0, e.id));
            entry.0 += 1;
            if self.rng.index(entry.0) == 0 {
                entry.1 = e.id;
            }
        }
        choices.values().next().map(|(_, id)| *id)
    }
    fn spy_notice(&self, a: EmpireId, b: EmpireId, message: String) -> TurnEvent {
        TurnEvent::Diplomatic {
            initiator: None,
            observer: a,
            other: b,
            message,
        }
    }
    fn attribute(
        &mut self,
        incident: &SpyIncident,
        culprit: EmpireId,
        events: &mut Vec<TurnEvent>,
    ) {
        let a = incident.actor;
        let b = incident.victim;
        let r = self.foreign_office(b, culprit);
        r.disposition = (r.disposition - incident.penalty).max(-100);
        r.last_incident = Some(culprit);
        let name = &self.empires[&culprit].name;
        events.push(self.spy_notice(
            b,
            culprit,
            format!("Intelligence blames {name}. {}", incident.outcome),
        ));
        let note = if culprit != a {
            format!("Evidence implicated {name}.")
        } else {
            "Our involvement was uncovered.".into()
        };
        events.push(self.spy_notice(
            a,
            b,
            format!("{} · {} {note}", self.empires[&b].name, incident.outcome),
        ));
    }
    pub(crate) fn resolve_frame(
        &mut self,
        actor: EmpireId,
        id: u64,
        frame: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let incident = self.espionage.pending.get(&id).ok_or(CommandError::Order(
            "This intelligence report has been resolved",
        ))?;
        if actor != incident.actor {
            return Err(CommandError::NotOwner);
        }
        let incident = self.espionage.pending.remove(&id).unwrap();
        self.attribute(
            &incident,
            if frame { incident.candidate } else { actor },
            events,
        );
        Ok(())
    }
    fn mission_effect(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        mission: SpyMission,
        frame: bool,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let (outcome, candidate) = match mission {
            SpyMission::Espionage => {
                let pool = self.theft_candidates(c, a, b);
                let Some(id) = self.choose_spy_target(pool) else {
                    return Ok(());
                };
                self.grant_application(c, a, &id)?;
                let candidate = if frame {
                    self.frame_candidate(a, b, Some(&id))
                } else {
                    None
                };
                (
                    format!("{} technology stolen.", c.techs[&id].name),
                    candidate,
                )
            }
            SpyMission::Sabotage => {
                let candidate = if frame {
                    self.frame_candidate(a, b, None)
                } else {
                    None
                };
                let mut pool = vec![];
                for col in self.colonies.values().filter(|col| col.owner == b) {
                    let mut buildings: Vec<_> = col
                        .buildings
                        .iter()
                        .filter_map(|s| c.buildings.get(s))
                        .filter(|bl| bl.original_product != Some(9) && bl.cost > 0)
                        .collect();
                    buildings.sort_by_key(|bl| bl.original_product);
                    pool.extend(
                        buildings
                            .into_iter()
                            .map(|bl| ((col.id, bl.id.clone()), bl.cost as u32)),
                    );
                }
                let Some((id, key)) = self.choose_spy_target(pool) else {
                    return Ok(());
                };
                let col = self.colonies.get_mut(&id).unwrap();
                col.buildings.remove(&key);
                (
                    format!("{} destroyed at {}.", c.buildings[&key].name, col.name),
                    candidate,
                )
            }
            SpyMission::Hide => return Ok(()),
        };
        let penalty = 2 + self.rng.index(15) as i16 + self.rng.index(5) as i16;
        let incident = SpyIncident {
            id: self.espionage.next,
            actor: a,
            victim: b,
            candidate: candidate.unwrap_or(a),
            outcome,
            penalty,
        };
        if candidate.is_some() && self.empires[&a].is_human {
            self.espionage.next = self
                .espionage
                .next
                .checked_add(1)
                .ok_or(CommandError::LimitReached)?;
            events.push(self.spy_notice(
                a,
                b,
                format!("{} Choose whom to implicate in Races.", incident.outcome),
            ));
            self.espionage.pending.insert(incident.id, incident);
        } else {
            self.attribute(&incident, incident.candidate, events);
        }
        Ok(())
    }
    pub(crate) fn resolve_agents(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        self.resolve_assassins(c, events);
        for row in self.espionage.suspended.values_mut() {
            row.retain(|_, n| {
                *n = n.saturating_sub(1);
                *n > 0
            });
        }
        let pairs: Vec<_> = self
            .espionage
            .networks
            .iter()
            .flat_map(|(&a, row)| row.keys().map(move |&b| (b, a)))
            .collect();
        let mut pairs = pairs;
        pairs.sort_by_key(|(b, a)| (*b, std::cmp::Reverse(*a)));
        for (b, a) in pairs {
            let n = self.network(a, b);
            if self.empires[&a].eliminated || self.empires[&b].eliminated {
                self.espionage.networks.get_mut(&a).unwrap().remove(&b);
                if !self.empires[&a].eliminated {
                    let home = self
                        .home_agents(a)
                        .checked_add(n.count)
                        .ok_or(CommandError::LimitReached)?;
                    self.espionage.defense.insert(a, home);
                }
                continue;
            }
            if n.count == 0 {
                continue;
            }
            let attack = self.spy_modifiers(c, a).0 + count_bonus(n.count);
            let defense = self.spy_modifiers(c, b).1 + count_bonus(self.home_agents(b));
            let roll = self.rng.index(100) as i32 + 1;
            let oppose = self.rng.index(100) as i32 + 1;
            let score = roll + attack - oppose - defense
                + if !self.empires[&a].is_human && self.empires[&b].is_human {
                    self.difficulty as i32 - 2
                } else {
                    0
                };
            if qualifies(n.mission, score, roll) {
                self.mission_effect(c, a, b, n.mission, can_frame(score, roll), events)?;
            }
            let roll = self.rng.index(100) as i32 + 1;
            let oppose = self.rng.index(100) as i32 + 1;
            let score = roll + attack
                - oppose
                - defense
                - if n.mission == SpyMission::Hide { 0 } else { 20 };
            if (score >= 80 || roll == 100) && self.home_agents(b) > 0 {
                *self.espionage.defense.get_mut(&b).unwrap() -= 1;
                events.push(self.spy_notice(
                    b,
                    b,
                    "A home counterintelligence agent was lost.".into(),
                ));
            }
            if score <= -80 || oppose == 100 {
                let row = self.espionage.networks.get_mut(&a).unwrap();
                if n.count == 1 {
                    row.remove(&b);
                } else {
                    row.get_mut(&b).unwrap().count -= 1;
                }
                events.push(self.spy_notice(
                    a,
                    b,
                    format!(
                        "Agent lost in {}. {} remain deployed.",
                        self.empires[&b].name,
                        n.count - 1
                    ),
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn plan_agents(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
    ) -> Result<(), CommandError> {
        let partners: Vec<_> = self.empires[&a]
            .visible_empires
            .iter()
            .copied()
            .filter(|b| !self.empires[b].eliminated && self.spy_suspension(a, *b) == 0)
            .collect();
        if partners.is_empty() {
            return Ok(());
        }
        let total = self.agent_count(a);
        let wants = 1 + partners.len() as u64;
        if total<wants && self.empires[&a].treasury>150 && !self.colonies.values().filter(|col|col.owner==a).any(|col|col.build_queue.iter().any(|i|matches!(i,BuildItem::Project(key) if c.projects[key].kind==ProjectKind::Spy))){
            let proj=c.projects.values().find(|p|p.kind==ProjectKind::Spy);
            if let Some(p)=proj && let Some(col)=self.colonies.values().filter(|col|col.owner==a&&col.build_queue.is_empty()&&!col.outpost&&!col.blockaded).max_by_key(|col|col.population()){
                self.apply_command(c,a,PlayerCommand::SetBuildQueue{colony_id:col.id,queue:vec![BuildItem::Project(p.id.clone())]})?;
            }
        }
        let home = self.home_agents(a);
        if home > 1
            && let Some(b) = partners.iter().copied().max_by_key(|b| {
                self.theft_candidates(c, a, *b)
                    .iter()
                    .map(|(_, cost)| u64::from(*cost))
                    .sum::<u64>()
            })
        {
            let n = self.network(a, b);
            let mission = if self.theft_candidates(c, a, b).is_empty() {
                SpyMission::Sabotage
            } else {
                SpyMission::Espionage
            };
            self.apply_command(
                c,
                a,
                PlayerCommand::AssignSpies {
                    target: b,
                    count: n.count + home - 1,
                    mission,
                },
            )?;
        }
        Ok(())
    }
}

impl GameState {
    fn resolve_assassins(&mut self, c: &ContentRegistry, events: &mut Vec<TurnEvent>) {
        for (owner, chance) in self.network_assassins(c) {
            if self.rng.index(100) as i32 >= chance {
                continue;
            }
            let mut incoming = 0usize;
            let mut fallback = 0usize;
            let mut victim = None;
            for &other in self.empires.keys().rev() {
                if other == owner || self.empires[&other].eliminated {
                    continue;
                }
                let n = self.network(other, owner).count as usize;
                if n > 0 {
                    incoming += n;
                    if self.rng.index(incoming) < n {
                        victim = Some((other, owner));
                    }
                }
                if incoming == 0 && self.network(owner, other).count > 0 {
                    let n = self.home_agents(other) as usize;
                    if n > 0 {
                        fallback += n;
                        if self.rng.index(fallback) < n {
                            victim = Some((other, other));
                        }
                    }
                }
            }
            if let Some((other, station)) = victim {
                if station == other {
                    *self.espionage.defense.get_mut(&other).unwrap() -= 1;
                } else if let Some(row) = self.espionage.networks.get_mut(&other) {
                    let n = row.get_mut(&station).unwrap();
                    n.count -= 1;
                    if n.count == 0 {
                        row.remove(&station);
                    }
                }
                for (observer, rival, message) in [
                    (owner, other, "An officer eliminated a foreign agent"),
                    (
                        other,
                        owner,
                        "An opposing officer eliminated one of our agents",
                    ),
                ] {
                    events.push(TurnEvent::Diplomatic {
                        initiator: None,
                        observer,
                        other: rival,
                        message: message.into(),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opposed_scores_and_empty_differential() {
        for (count, bonus) in [(5, 10), (10, 15), (12, 16)] {
            assert_eq!(count_bonus(count), bonus);
        }
        assert!(!qualifies(SpyMission::Espionage, 79, 99));
        assert!(qualifies(SpyMission::Espionage, 80, 99));
        assert!(!can_frame(89, 99));
        assert!(can_frame(90, 99));
        assert!(qualifies(SpyMission::Espionage, -30, 100));
        assert!(can_frame(-30, 100));
        assert!(!qualifies(SpyMission::Hide, 125, 100));
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = game(&c);
        let [a, b] = [0, 1].map(EmpireId);
        g.empires.get_mut(&b).unwrap().known_techs.clear();
        let before = g.clone();
        g.mission_effect(&c, a, b, SpyMission::Espionage, true, &mut vec![])
            .unwrap();
        assert_eq!(g, before);
    }
    fn game(c: &ContentRegistry) -> GameState {
        let mut g = GameState::new_campaign(
            c,
            GalaxyConfig {
                size_id: "small".into(),
                seed: 6,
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
    fn redeployment_balances_groups_before_publishing_and_preserves_empty_missions() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = game(&c);
        let [a, b, w] = [0, 1, 2].map(EmpireId);
        g.espionage.defense.insert(a, 11);
        g.assign_spies(a, w, 11, SpyMission::Espionage).unwrap();
        let mut draft = BTreeMap::from([
            (
                b,
                Network {
                    count: 12,
                    mission: SpyMission::Sabotage,
                },
            ),
            (
                w,
                Network {
                    count: 0,
                    mission: SpyMission::Espionage,
                },
            ),
        ]);
        let before = g.clone();
        assert!(
            g.apply_command(&c, a, PlayerCommand::DeploySpies(draft.clone()))
                .is_err()
        );
        assert_eq!(g, before);
        draft.get_mut(&b).unwrap().count = 5;
        g.apply_command(&c, a, PlayerCommand::DeploySpies(draft))
            .unwrap();
        assert_eq!(g.home_agents(a), 6);
        assert_eq!(g.network(a, b).count, 5);
        assert_eq!(g.empire_summary(&c, a).unwrap().spy_upkeep, 11);
        let mut resumed = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        assert_eq!(resumed.network(a, w).mission, SpyMission::Espionage);
        for game in [&mut g, &mut resumed] {
            game.apply_command(&c, a, PlayerCommand::EndTurn).unwrap();
        }
        assert_eq!(g, resumed);
    }
    #[test]
    fn frame_replay_and_recipient_specific_evidence() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = game(&c);
        let [a, b, w] = [0, 1, 2].map(EmpireId);
        let tech = "automated_factories";
        g.empires
            .get_mut(&b)
            .unwrap()
            .known_techs
            .insert(tech.into());
        for id in [a, w] {
            g.empires.get_mut(&id).unwrap().known_techs.remove(tech);
        }
        let candidates = g.theft_candidates(&c, a, b);
        assert!(candidates.iter().any(|(id, _)| id == tech));
        for (k, _) in candidates {
            if k != tech {
                g.empires.get_mut(&b).unwrap().known_techs.remove(&k);
            }
        }
        let before = g.save_to_json().unwrap();
        let mut reload = GameState::load_from_json(&before).unwrap();
        for state in [&mut g, &mut reload] {
            state
                .mission_effect(&c, a, b, SpyMission::Espionage, true, &mut vec![])
                .unwrap();
        }
        assert_eq!(g, reload);
        let pending = g.pending_frames(a).next().unwrap().clone();
        assert_eq!(pending.candidate, w);
        let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let choice = PlayerCommand::ResolveFrame {
            incident: pending.id,
            frame: true,
        };
        assert_eq!(
            g.apply_command(&c, w, choice.clone()),
            Err(CommandError::NotOwner)
        );
        let events = g.apply_command(&c, a, choice.clone()).unwrap();
        assert_eq!(replay.apply_command(&c, a, choice.clone()).unwrap(), events);
        assert_eq!(replay, g);
        assert!(g.apply_command(&c, a, choice).is_err());
        assert_eq!(g.relationship(b, w).unwrap().last_incident, Some(w));
        let victim: Vec<_> = events
            .iter()
            .filter_map(|e| Report::from_event(&g, &c, b, e))
            .collect();
        assert_eq!(victim.len(), 1);
        assert_eq!(victim[0].target, Destination::Government(w));
        assert!(!victim[0].message.contains(&g.empires[&a].name));
        assert!(
            events
                .iter()
                .all(|e| Report::from_event(&g, &c, w, e).is_none())
        );
        assert!(g.empires[&a].known_techs.contains(tech));
        g.espionage.defense.insert(a, 2);
        let balance = g.agent_count(a);
        g.assign_spies(a, b, 2, SpyMission::Sabotage).unwrap();
        assert_eq!(g.agent_count(a), balance);
        assert!(g.assign_spies(a, w, 1, SpyMission::Hide).is_err());
        g.suspend_spies(a, b, 12).unwrap();
        assert_eq!(g.home_agents(a), 2);
        assert!(g.assign_spies(a, b, 1, SpyMission::Hide).is_err());
    }
}
