//! Council turns and final accounting operate on the same empires and colonies as play.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Council {
    pub meeting: Option<Meeting>,
    #[serde(default)]
    pub(crate) size_rank: Option<u32>,
    next_turn: u32,
    last_vote: BTreeMap<EmpireId, EmpireId>,
    pub accepted: Option<EmpireId>,
    pub final_war: Option<EmpireId>,
    pub(crate) surrenders: BTreeMap<EmpireId, EmpireId>,
    eliminations: BTreeMap<EmpireId, EmpireId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    elimination_turns: BTreeMap<EmpireId, u32>,
    pub(crate) captives: BTreeMap<EmpireId, u64>,
}
impl Council {
    pub(crate) fn for_size(size_rank: u32) -> Self {
        Self {
            size_rank: Some(size_rank),
            ..Default::default()
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    pub nominees: [EmpireId; 2],
    /// Cast AI ballots in speaking order. The human speaks last.
    pub ballots: Vec<Ballot>,
    pub human_votes: u64,
    pub total: u64,
    pub tally: [u64; 2],
    pub voted: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ballot {
    pub voter: EmpireId,
    pub votes: u64,
    pub choice: Option<EmpireId>,
}
impl Meeting {
    pub fn threshold(&self) -> u64 {
        (self.total * 2).div_ceil(3)
    }
    pub fn winner(&self) -> Option<EmpireId> {
        self.voted
            .then(|| self.tally.iter().position(|v| *v >= self.threshold()))
            .flatten()
            .map(|i| self.nominees[i])
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CouncilDecision {
    Accept,
    Refuse,
    Return,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Council(EmpireId),
    Conquest(EmpireId),
    Antares(EmpireId),
    Surrender(EmpireId),
    Defeat,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GameScore {
    pub population: i64,
    pub fields: i64,
    pub hyper: i64,
    pub eliminated: i64,
    pub captives: i64,
    pub captive_points: i64,
    pub time: i64,
    pub orion: i64,
    pub antares: i64,
    pub council: i64,
    pub modifier: i64,
    pub subtotal: i64,
    pub total: i64,
}

impl GameState {
    pub fn council(&self) -> &Council {
        &self.council
    }
    pub fn ending(&self) -> Option<Ending> {
        if self.encounter().is_some() {
            return None;
        }
        if self.empires[&self.player_empire].eliminated {
            return Some(
                self.council
                    .surrenders
                    .get(&self.player_empire)
                    .copied()
                    .map_or(Ending::Defeat, Ending::Surrender),
            );
        }
        self.conventional_winner()
            .map(Ending::Conquest)
            .or_else(|| self.council.accepted.map(Ending::Council))
            .or_else(|| self.antarans.victor.map(Ending::Antares))
    }
    /// Older saves know the victim and victor but did not record an elimination date.
    pub fn credited_eliminations(
        &self,
        victor: EmpireId,
    ) -> impl Iterator<Item = (EmpireId, Option<u32>)> + '_ {
        self.council
            .eliminations
            .iter()
            .filter(move |(_, by)| **by == victor)
            .map(|(id, _)| (*id, self.council.elimination_turns.get(id).copied()))
    }
    pub(crate) fn credit_elimination(&mut self, defeated: EmpireId, by: EmpireId) {
        let alive = !self.empires[&defeated].eliminated;
        self.check_elimination(defeated);
        if alive
            && self.empires[&defeated].eliminated
            && self.empires.contains_key(&by)
            && !self.monsters.forces.contains_key(&by)
        {
            self.council.eliminations.insert(defeated, by);
            self.council.elimination_turns.insert(defeated, self.turn);
        }
    }
    fn population(&self, owner: EmpireId) -> u64 {
        self.colonies
            .values()
            .filter(|c| c.owner == owner)
            .map(|c| c.residents.len() as u64)
            .sum()
    }
    pub(crate) fn convene_council(&mut self, c: &ContentRegistry) {
        let elapsed = self.turn - 1;
        if elapsed < 25.max(self.council.next_turn)
            || self.ending().is_some()
            || self.council.final_war.is_some()
            || self.council.meeting.is_some()
        {
            return;
        }
        let mut delegates: Vec<_> = self
            .empires
            .values()
            .filter(|e| !e.eliminated && !self.monsters.forces.contains_key(&e.id))
            .map(|e| (e.id, self.population(e.id).div_ceil(10)))
            .collect();
        if delegates.len() < 3 {
            return;
        }
        let claimed: BTreeSet<_> = self
            .colonies
            .values()
            .map(|c| c.star_id)
            .chain(self.outposts.keys().map(|p| self.planets[p].star_id))
            .collect();
        if claimed.len() < self.stars.len() / 2 {
            return;
        }
        delegates.sort_by_key(|(_, votes)| std::cmp::Reverse(*votes));
        if delegates[1].1 == 0 {
            return;
        }
        let nominees = [delegates[0].0, delegates[1].0];
        let mut meeting = Meeting {
            nominees,
            ballots: Vec::new(),
            tally: [0; 2],
            human_votes: self.population(self.player_empire).div_ceil(10),
            total: delegates.iter().map(|d| d.1).sum(),
            voted: false,
        };
        for &(voter, votes) in delegates[2..].iter().chain(&delegates[..2]) {
            if voter == self.player_empire {
                continue;
            }
            let choice = if nominees.contains(&voter) {
                Some(voter)
            } else {
                let a = self.vote_check(c, voter, nominees[0], nominees[1]);
                let b = self.vote_check(c, voter, nominees[1], nominees[0]);
                match (a, b) {
                    (true, false) => Some(nominees[0]),
                    (false, true) => Some(nominees[1]),
                    _ => None,
                }
            };
            self.record_ballot(
                c,
                &mut meeting,
                Ballot {
                    voter,
                    votes,
                    choice,
                },
            );
        }
        self.council.meeting = Some(meeting);
    }
    fn vote_check(
        &mut self,
        c: &ContentRegistry,
        voter: EmpireId,
        nominee: EmpireId,
        rival: EmpireId,
    ) -> bool {
        let r = self
            .relationship(voter, nominee)
            .cloned()
            .unwrap_or_default();
        let score = if self.at_war(voter, nominee) {
            -1
        } else if r.pact == Pact::Alliance {
            200
        } else {
            let race = self.empires[&nominee].race(c);
            let orion = self.monsters.orion.is_some_and(|s| {
                self.colonies
                    .values()
                    .any(|c| c.owner == nominee && c.star_id == s && !c.outpost)
            });
            let mut n = i32::from(r.disposition) - 20 * i32::from(r.responses)
                + 100 * i32::from(self.at_war(voter, rival))
                + 40 * i32::from(orion)
                + 40 * i32::from(race.trait_levels[20])
                - 100 * i32::from(race.trait_levels[19])
                + 30 * i32::from(
                    self.empires[&nominee]
                        .known_techs
                        .contains("xeno_psychology"),
                )
                + 50 * i32::from(self.council.last_vote.get(&voter) == Some(&nominee))
                + 50 * i32::from(r.pact == Pact::NonAggression)
                + 25 * i32::from(r.trade.is_some())
                + 25 * i32::from(r.research.is_some());
            if nominee == self.player_empire && self.difficulty as i32 > 2 {
                n = n * 6 / (self.difficulty as i32 + 6);
            }
            n
        };
        (self.rng.index(200) as i32) < score
    }
    fn record_ballot(&mut self, c: &ContentRegistry, m: &mut Meeting, b: Ballot) {
        for (i, &n) in m.nominees.iter().enumerate() {
            if b.choice == Some(n) {
                m.tally[i] += b.votes
            }
            if n != b.voter
                && n != self.player_empire
                && self.empires[&n].visible_empires.contains(&b.voter)
                && self.empires[&b.voter].visible_empires.contains(&n)
                && !self.at_war(b.voter, n)
            {
                let amount: i32 = match b.choice {
                    None => -6,
                    Some(id) if id == n => 24,
                    _ => -12,
                };
                let r = self.relationship(n, b.voter).cloned().unwrap_or_default();
                let disposition = i32::from(r.disposition);
                let mut delta = if amount > 0 && disposition < 0 {
                    (2 * amount).min(10 - disposition)
                } else if amount < 0 && disposition > 0 {
                    2 * amount
                } else {
                    amount / (1 + disposition.abs() / 25)
                };
                match self.persona(n) {
                    4 if delta < 0 => delta *= 2,
                    0 if delta < 0 => delta = 3 * delta / 2,
                    0 => delta = 3 * delta / 4,
                    _ => {}
                }
                if self.empires[&b.voter].race(c).trait_levels[20] == 1 {
                    delta = if delta > 0 { 2 * delta } else { delta / 2 };
                }
                if b.voter != self.player_empire && self.turn > 101 {
                    delta = if delta > 0 {
                        2 * delta
                    } else {
                        delta / (self.difficulty as i32 / 2 + 1)
                    };
                }
                let value = (disposition + delta)
                    .clamp(-100, if r.pact == Pact::Alliance { 100 } else { 65 })
                    as i16;
                self.foreign_office(n, b.voter).disposition = value;
                self.foreign_office(b.voter, n).disposition = value;
            }
        }
        if let Some(n) = b.choice {
            self.council.last_vote.insert(b.voter, n);
        } else {
            self.council.last_vote.remove(&b.voter);
        }
        m.ballots.push(b);
    }
    pub(crate) fn council_command(
        &mut self,
        c: &ContentRegistry,
        cmd: PlayerCommand,
    ) -> Result<Vec<TurnEvent>, CommandError> {
        let mut m = self
            .council
            .meeting
            .take()
            .ok_or(CommandError::Order("No Council is in session"))?;
        let mut events = vec![];
        match cmd {
            PlayerCommand::CastBallot(choice)
                if !m.voted && choice.is_none_or(|n| m.nominees.contains(&n)) =>
            {
                let votes = m.human_votes;
                self.record_ballot(
                    c,
                    &mut m,
                    Ballot {
                        voter: self.player_empire,
                        votes,
                        choice,
                    },
                );
                m.voted = true;
                self.council.meeting = Some(m);
            }
            PlayerCommand::CouncilRuling(d) if m.voted => {
                if d != CouncilDecision::Return {
                    let winner = m
                        .winner()
                        .ok_or(CommandError::Order("No nominee was elected"))?;
                    if d == CouncilDecision::Accept {
                        self.council.accepted = Some(winner)
                    } else {
                        let human = self.player_empire;
                        let enemy = if winner == human {
                            m.nominees.iter().copied().find(|id| *id != human).unwrap()
                        } else {
                            winner
                        };
                        let others: Vec<_> = self
                            .empires
                            .values()
                            .filter(|e| !e.eliminated && e.id != human && e.id != enemy)
                            .map(|e| e.id)
                            .collect();
                        for id in others {
                            self.council_surrender(id, enemy)
                        }
                        self.execute_concessions(c, &mut events)?;
                        self.declare_war(enemy, human);
                        self.refresh_blockades();
                        self.reconcile_officers();
                        self.council.final_war = Some(enemy);
                        self.publish_relations(&mut events);
                        self.archive_reports(c, &events);
                    }
                }
                self.council.next_turn = (self.turn - 1).saturating_add(25);
            }
            _ => return Err(CommandError::Order("Choose an available ballot or ruling")),
        }
        Ok(events)
    }
    pub(crate) fn validate_council(&self) -> Result<(), SaveError> {
        let council = &self.council;
        let valid = |id: &EmpireId| self.empires.contains_key(id);
        let pairs_valid =
            |map: &BTreeMap<EmpireId, EmpireId>| map.iter().all(|(a, b)| valid(a) && valid(b));
        let corrupt =
            || SaveError::InvalidState("Invalid Council participants, ballot or accounting".into());
        if council.size_rank == Some(0)
            || !pairs_valid(&council.last_vote)
            || !pairs_valid(&council.surrenders)
            || !pairs_valid(&council.eliminations)
            || council.elimination_turns.iter().any(|(id, turn)| {
                !council.eliminations.contains_key(id) || !(1..=self.turn).contains(turn)
            })
            || !council.captives.keys().all(valid)
            || council
                .accepted
                .iter()
                .chain(council.final_war.iter())
                .any(|id| !valid(id))
            || council.accepted.is_some() && council.final_war.is_some()
        {
            return Err(corrupt());
        }
        if let Some(m) = &council.meeting {
            if council.accepted.is_some()
                || council.final_war.is_some()
                || m.nominees[0] == m.nominees[1]
                || m.nominees.iter().any(|id| !valid(id))
            {
                return Err(corrupt());
            }
            let mut seen = BTreeSet::new();
            let mut total = 0u64;
            let mut tally = [0u64; 2];
            for ballot in &m.ballots {
                if !valid(&ballot.voter)
                    || self.empires[&ballot.voter].eliminated
                    || !seen.insert(ballot.voter)
                    || ballot.votes != self.population(ballot.voter).div_ceil(10)
                {
                    return Err(corrupt());
                }
                total += ballot.votes;
                if let Some(id) = ballot.choice {
                    let i = m
                        .nominees
                        .iter()
                        .position(|n| *n == id)
                        .ok_or_else(corrupt)?;
                    tally[i] += ballot.votes;
                }
            }
            if !m.voted {
                total += self.population(self.player_empire).div_ceil(10);
            }
            if seen.contains(&self.player_empire) != m.voted
                || m.human_votes != self.population(self.player_empire).div_ceil(10)
                || m.total == 0
                || total != m.total
                || tally != m.tally
                || seen.len() + usize::from(!m.voted)
                    != self.empires.values().filter(|e| !e.eliminated).count()
            {
                return Err(corrupt());
            }
        }
        Ok(())
    }
    pub fn game_score(&self, c: &ContentRegistry, id: EmpireId) -> GameScore {
        let e = &self.empires[&id];
        let fields = e
            .research_fields
            .iter()
            .flatten()
            .filter(|k| {
                c.fields
                    .get(*k)
                    .is_some_and(|f| f.kind != FieldKind::Repeatable)
            })
            .count() as i64;
        let hyper = e.hyper_levels.values().filter(|l| **l > 0).count() as i64;
        let population = self.population(id) as i64;
        let size = i64::from(
            self.council
                .size_rank
                .unwrap_or_else(|| c.score_rank(self.stars.len() as u32)),
        );
        let time = if population == 0 {
            0
        } else {
            (size * 20 + 80) * self.empires.len() as i64 - i64::from(self.turn - 1)
        };
        let captives = self.council.captives.get(&id).copied().unwrap_or(0) as i64;
        let captive_points = captives * 2 / size;
        let eliminated = self.credited_eliminations(id).count() as i64;
        let orion = i64::from(self.orion_score(id));
        let antares = 250 * i64::from(self.antarans.victor == Some(id));
        let council = 100 * i64::from(self.council.accepted == Some(id));
        let t = e.race(c).trait_levels;
        let costs = &c.civilization.pick_costs;
        let mut picks = c.civilization.base_picks - costs[27 + t[0] as usize / 2]
            + 4 * i32::from(e.known_techs.contains("evolutionary_mutation"));
        for (i, &level) in t[1..10].iter().enumerate() {
            if level > 0 {
                picks -= costs[i * 3 + level as usize - 1];
            }
        }
        for (i, &v) in t[10..].iter().enumerate() {
            if v == 1 || i == 5 && v == -1 {
                picks -= costs[31 + i + usize::from(i > 5 || v == -1)];
            }
        }
        let modifier = 100 + 10 * i64::from(picks.max(0));
        let subtotal = population
            + time
            + fields * 3
            + hyper * 5
            + captive_points
            + 50 * eliminated
            + orion
            + antares
            + council;
        GameScore {
            population,
            fields,
            hyper,
            eliminated,
            captives,
            captive_points,
            time,
            orion,
            antares,
            council,
            modifier,
            subtotal,
            total: (subtotal * modifier + 50) / 100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(c: &ContentRegistry, size: &str, empires: usize) -> GameState {
        GameState::new_game(
            c,
            GalaxyConfig {
                seed: 42,
                size_id: size.into(),
                empire_count: empires,
                player_race_id: "human".into(),
            },
        )
        .unwrap()
    }
    #[test]
    fn expanded_council_counts_unique_systems_and_reloads_both_decisions() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = world(&c, "huge", 10);
        let human = g.player_empire;
        let mut claimed: BTreeSet<_> = g.colonies.values().map(|col| col.star_id).collect();
        let empty: Vec<_> = g
            .stars
            .values()
            .filter(|s| !claimed.contains(&s.id))
            .filter_map(|s| Some((s.id, *s.planets.first()?)))
            .collect();
        for (star, planet) in empty {
            g.outposts.insert(planet, human);
            claimed.insert(star);
            if claimed.len() == 59 {
                g.turn = 26;
                g.convene_council(&c);
                assert!(g.council.meeting.is_none());
            }
            if claimed.len() == 60 {
                break;
            }
        }
        g.turn = 25;
        g.convene_council(&c);
        assert!(g.council.meeting.is_none());
        g.turn = 26;
        g.convene_council(&c);
        let meeting = g.council.meeting.as_ref().unwrap();
        assert_eq!(meeting.ballots.len(), 9);
        assert_eq!(meeting.nominees, [EmpireId(0), EmpireId(1)]);
        let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let before = g.clone();
        assert!(
            g.apply_command(&c, human, PlayerCommand::CastBallot(Some(EmpireId(2))))
                .is_err()
        );
        assert_eq!(g, before);
        for cmd in [
            PlayerCommand::CastBallot(None),
            PlayerCommand::CouncilRuling(CouncilDecision::Return),
        ] {
            for state in [&mut g, &mut loaded] {
                state.apply_command(&c, human, cmd.clone()).unwrap();
            }
            loaded = GameState::load_from_json(&loaded.save_to_json().unwrap()).unwrap();
            assert_eq!(loaded, g);
        }
        g.turn = 50;
        g.convene_council(&c);
        assert!(g.council.meeting.is_none());
        g.turn = 51;
        g.convene_council(&c);
        assert!(g.council.meeting.is_some());
    }
    #[test]
    fn seventeen_votes_and_a_mixed_score() {
        let mut meeting = Meeting {
            nominees: [EmpireId(0), EmpireId(1)],
            ballots: vec![],
            human_votes: 3,
            total: 17,
            tally: [11, 3],
            voted: true,
        };
        assert_eq!(meeting.threshold(), 12);
        assert_eq!(meeting.winner(), None);
        meeting.tally[0] = 12;
        assert_eq!(meeting.winner(), Some(EmpireId(0)));
        let mut c = ContentRegistry::vanilla().unwrap();
        // Dictatorship costs zero. With no other picks spent the multiplier is 200%.
        let traits = &mut c.races.get_mut("human").unwrap().trait_levels;
        *traits = [0; 31];
        traits[0] = 2;
        let mut g = world(&c, "medium", 3);
        g.turn = 101;
        let a = g.player_empire;
        let e = g.empires.get_mut(&a).unwrap();
        e.research_fields = Some(
            c.fields
                .values()
                .filter(|f| f.kind == FieldKind::Ordinary)
                .take(4)
                .map(|f| f.id.clone())
                .collect(),
        );
        e.hyper_levels.insert("hyper_one".into(), 3);
        g.monsters.victor = Some(a);
        g.antarans.victor = Some(a);
        g.council.captives.insert(a, 9);
        g.council.eliminations.insert(EmpireId(1), a);
        let score = g.game_score(&c, a);
        assert_eq!(score.population, 8);
        assert_eq!(score.time, 260);
        assert_eq!(score.modifier, 200);
        // 8 population + 260 time + 12 tech + 5 hyper + 9 captives + 50 elimination + 100 Orion + 250 Antares.
        assert_eq!((score.subtotal, score.total), (694, 1388));
    }
    #[test]
    fn earned_ballot_accept_refuse_and_next_turn_survive_reload() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_campaign_with_options(
            &c,
            GalaxyConfig {
                seed: 2,
                size_id: "small".into(),
                empire_count: 3,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions {
                random_events: false,
                antaran_attacks: false,
            },
        )
        .unwrap();
        let a = g.player_empire;
        for _ in 0..220 {
            if let Some(m) = g.council.meeting.as_ref() {
                if m.nominees
                    .iter()
                    .enumerate()
                    .any(|(i, n)| *n != a && m.tally[i] + m.human_votes >= m.threshold())
                {
                    break;
                }
                g.apply_command(&c, a, PlayerCommand::CastBallot(None))
                    .unwrap();
                g.apply_command(&c, a, PlayerCommand::CouncilRuling(CouncilDecision::Return))
                    .unwrap();
            } else {
                let cmd = match g.encounter() {
                    Some(Encounter::Targets(t)) => PlayerCommand::DecideBattle {
                        target: t[0],
                        engage: true,
                    },
                    Some(Encounter::Result(_)) => PlayerCommand::AcknowledgeBattle,
                    Some(Encounter::Orbit(o)) => PlayerCommand::Orbit(if o.result.is_some() {
                        OrbitOrder::Continue
                    } else {
                        OrbitOrder::Refrain
                    }),
                    _ => PlayerCommand::EndTurn,
                };
                g.apply_command(&c, a, cmd).unwrap();
            }
        }
        let enemy = g.council.meeting.as_ref().unwrap().nominees[0];
        assert_ne!(enemy, a);
        g.apply_command(&c, a, PlayerCommand::CastBallot(Some(enemy)))
            .unwrap();
        let mut accepted = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        accepted
            .apply_command(&c, a, PlayerCommand::CouncilRuling(CouncilDecision::Accept))
            .unwrap();
        assert_eq!(accepted.ending(), Some(Ending::Council(enemy)));
        assert_eq!(accepted.game_score(&c, enemy).council, 100);
        assert!(
            accepted
                .apply_command(&c, a, PlayerCommand::EndTurn)
                .is_err()
        );
        let mut other = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for state in [&mut g, &mut other] {
            state
                .apply_command(&c, a, PlayerCommand::CouncilRuling(CouncilDecision::Refuse))
                .unwrap();
            assert!(state.at_war(a, enemy));
            assert_eq!(state.empires.values().filter(|e| !e.eliminated).count(), 2);
            state.apply_command(&c, a, PlayerCommand::EndTurn).unwrap();
        }
        assert_eq!(
            g,
            GameState::load_from_json(&other.save_to_json().unwrap()).unwrap()
        );
    }
}

#[cfg(test)]
mod legacy_identity_tests {
    use super::*;
    #[test]
    fn legacy_map_fingerprint_ignores_campaign_progress_and_persists() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 11,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let legacy = |g: &GameState| {
            let mut v: serde_json::Value =
                serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
            v["save_version"] = 14.into();
            v["state"].as_object_mut().unwrap().remove("campaign_id");
            GameState::load_from_json(&v.to_string()).unwrap()
        };
        let start = legacy(&g);
        g.apply_command(&c, g.player_empire, PlayerCommand::EndTurn)
            .unwrap();
        g.stars.values_mut().next().unwrap().name = "Another name".into();
        let later = legacy(&g);
        assert_eq!(start.campaign_id(), later.campaign_id());
        assert_eq!(
            later,
            GameState::load_from_json(&later.save_to_json().unwrap()).unwrap()
        );
        assert_ne!(later.campaign_id(), g.campaign_id());
    }
}

#[cfg(test)]
mod terminal_order_tests {
    use super::*;
    #[test]
    fn voluntary_surrender_to_the_last_other_empire_finishes_the_turn() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = GameState::new_campaign(
            &c,
            GalaxyConfig {
                seed: 2,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
        )
        .unwrap();
        let human = g.player_empire;
        let other = EmpireId(1);
        g.empires
            .get_mut(&human)
            .unwrap()
            .visible_empires
            .insert(other);
        g.empires
            .get_mut(&other)
            .unwrap()
            .visible_empires
            .insert(human);
        g.register_contacts(false, &mut vec![]);
        g.apply_command(
            &c,
            human,
            PlayerCommand::OfferDeal {
                other,
                deal: Deal::Surrender,
            },
        )
        .unwrap();
        let mut resumed = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for state in [&mut g, &mut resumed] {
            state
                .apply_command(&c, human, PlayerCommand::EndTurn)
                .unwrap();
            assert_eq!(state.ending(), Some(Ending::Surrender(other)));
            assert_eq!(state.game_score(&c, human).time, 0);
        }
        assert_eq!(g, resumed);
    }
}
