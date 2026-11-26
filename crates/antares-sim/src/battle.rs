//! The encounter decision interrupts a turn after movement. Orders and acknowledgments
//! resume the saved continuation, including any other attackers still at this star.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BattleTarget {
    pub fleet: FleetId,
    pub attacker: EmpireId,
    pub star: StarId,
    pub defender: EmpireId,
    pub planet: Option<PlanetId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipFate {
    Holding,
    Retreated(StarId),
    Stranded,
    Destroyed,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipOutcome {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hull_id: Option<String>,
    #[serde(default)]
    pub captured_from: Option<EmpireId>,
    pub id: ShipId,
    pub name: String,
    pub owner: EmpireId,
    pub structure_damage: u32,
    #[serde(default)]
    pub armor_damage: u32,
    pub fate: ShipFate,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceCasualties {
    pub population: u32,
    pub marines: u32,
    pub armor: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleReport {
    pub target: BattleTarget,
    pub attacker_won: bool,
    #[serde(default)]
    pub mutual_elimination: bool,
    #[serde(default)]
    pub surface_losses: SurfaceCasualties,
    pub rounds: u32,
    pub ships: Vec<ShipOutcome>,
    pub lost_buildings: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encounter {
    Tactical(Box<TacticalBattle>),
    Targets(Vec<BattleTarget>),
    Result(BattleReport),
    Orbit(Box<OrbitalDecision>),
}
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Encounters {
    #[serde(default)]
    pub(crate) officer_reports: Vec<TurnEvent>,
    #[serde(default)]
    pub(crate) initiative: bool,
    pub(crate) wars: BTreeSet<(EmpireId, EmpireId)>,
    blockades: BTreeSet<ColonyId>,
    queue: Vec<BattleTarget>,
    pending: Option<Encounter>,
    turn_events: Option<Vec<TurnEvent>>,
}
impl GameState {
    pub(crate) fn migrate_tactical_grid(&mut self, c: &ContentRegistry) -> Result<(), SaveError> {
        if let Some(Encounter::Tactical(b)) = &mut self.encounters.pending {
            b.expand_legacy(self.player_empire, c)?;
        }
        Ok(())
    }
    pub fn ship_initiative(&self) -> bool {
        self.encounters.initiative
    }
    pub fn encounter(&self) -> Option<&Encounter> {
        self.encounters.pending.as_ref()
    }
    pub fn at_war(&self, a: EmpireId, b: EmpireId) -> bool {
        self.encounters.wars.contains(&(a.min(b), a.max(b)))
    }
    pub fn battle_targets(&self, fleet: FleetId) -> Vec<BattleTarget> {
        let Some(f) = self.fleets.get(&fleet) else {
            return self.incoming_monster_targets(fleet);
        };
        let FleetLocation::Orbiting(star) = f.location else {
            return vec![];
        };
        if let Some(e) = self
            .antarans
            .expedition
            .as_ref()
            .filter(|e| e.fleet == fleet)
        {
            return vec![BattleTarget {
                fleet,
                star,
                attacker: f.owner,
                defender: e.defender,
                planet: None,
            }];
        }
        if let Some(npc) = self.guarded_by(star) {
            return vec![BattleTarget {
                fleet,
                star,
                attacker: f.owner,
                defender: npc.fleet.owner,
                planet: None,
            }];
        }
        if !f.ships.iter().any(|id| self.ships[id].fitted.is_some()) {
            return vec![];
        }
        let mut targets = Vec::new();
        for defender in self
            .empires
            .keys()
            .copied()
            .filter(|e| *e != f.owner && !self.protected(f.owner, *e))
        {
            let target = BattleTarget {
                fleet,
                attacker: f.owner,
                star,
                defender,
                planet: None,
            };
            let start = targets.len();
            for &p in &self.stars[&star].planets {
                if self.planets[&p]
                    .colony_id
                    .is_some_and(|id| self.colonies[&id].owner == defender)
                    || self.outposts.get(&p) == Some(&defender)
                {
                    targets.push(BattleTarget {
                        planet: Some(p),
                        ..target
                    });
                }
            }
            if targets.len() == start && self.defending_fleets(target).next().is_some() {
                targets.push(target);
            }
        }
        targets
    }
    pub fn defending_fleets(&self, t: BattleTarget) -> impl Iterator<Item = &Fleet> {
        self.fleets
            .values()
            .filter(move |f| f.owner == t.defender && f.location == FleetLocation::Orbiting(t.star))
    }
    pub fn retreat_destination(&self, owner: EmpireId, star: StarId) -> Option<StarId> {
        let from = self.stars.get(&star)?.position;
        self.colonies
            .values()
            .rev()
            .filter(|c| c.owner == owner && c.star_id != star)
            .min_by(|a, b| {
                distance(self.stars[&a.star_id].position, from)
                    .total_cmp(&distance(self.stars[&b.star_id].position, from))
            })
            .map(|c| c.star_id)
    }
    pub(crate) fn start_encounter_phase(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let arrivals: BTreeSet<_> = events
            .iter()
            .filter_map(|e| match e {
                TurnEvent::FleetArrived { fleet_id, .. } => Some(*fleet_id),
                _ => None,
            })
            .collect();
        self.monsters_advance(c)?;
        let sources: Vec<_> = self
            .monsters
            .forces
            .values()
            .filter(|f| f.roaming && f.eta == 0 && !f.ships.is_empty())
            .map(|f| (f.fleet.id, self.antarans.raids.contains_key(&f.fleet.owner)))
            .collect();
        let mut roaming = Vec::new();
        for (fleet, raid) in sources {
            let mut possible = self.incoming_monster_targets(fleet);
            if raid {
                // The raid already selected its victim and system. On arrival the
                // nonplayer chooser samples that government's inhabited orbits.
                possible.sort_by_key(|t| t.planet.map(|p| self.planets[&p].orbit));
                let mut picked = None;
                for (i, t) in possible.into_iter().enumerate() {
                    if self.galaxy_events.draw(i + 1) == 1 {
                        picked = Some(t);
                    }
                }
                roaming.extend(picked);
            } else {
                roaming.extend(possible);
            }
        }
        if arrivals.is_empty() && self.encounters.wars.is_empty() && roaming.is_empty() {
            return self.finish_turn(c, events);
        }
        let mut queue: Vec<_> = self
            .fleets
            .keys()
            .flat_map(|id| self.battle_targets(*id))
            .filter(|t| {
                let hostile = self.at_war(t.attacker, t.defender);
                hostile
                    || (arrivals.contains(&t.fleet)
                        && (t.attacker == self.player_empire || self.monster_target(*t).is_some()))
            })
            .collect();
        queue.extend(roaming);
        let incoming: Vec<_> = self
            .invasions
            .iter()
            .filter_map(|(&attacker, mission)| {
                let fleet = mission.fleet?;
                let star = self.planets[&mission.target].star_id;
                (self.fleets.get(&fleet)?.location == FleetLocation::Orbiting(star)).then_some(
                    BattleTarget {
                        fleet,
                        attacker,
                        star,
                        defender: mission.defender,
                        planet: Some(mission.target),
                    },
                )
            })
            .filter(|target| queue.contains(target))
            .collect();
        // The ordered fleet attacks its intended planet. Its defenders cannot
        // preempt that attack by becoming the first attacker by fleet ID.
        queue.retain(|t| {
            !incoming.iter().any(|attack| {
                attack.star == t.star
                    && ((attack.defender == t.attacker && attack.attacker == t.defender)
                        || (attack.fleet == t.fleet && attack != t))
            })
        });
        queue.sort_by_key(|t| !incoming.contains(t));
        self.encounters.queue = queue;
        self.encounters.turn_events = Some(std::mem::take(events));
        *events = self.next_encounter(c)?;
        Ok(())
    }
    fn next_encounter(&mut self, c: &ContentRegistry) -> Result<Vec<TurnEvent>, CommandError> {
        loop {
            let old = std::mem::take(&mut self.encounters.queue);
            self.encounters.queue = old
                .into_iter()
                .filter(|t| self.battle_targets(t.fleet).contains(t))
                .collect();
            let Some(&first) = self.encounters.queue.first() else {
                break;
            };
            if [first.attacker, first.defender]
                .iter()
                .any(|a| self.empires.get(a).is_some_and(|e| e.eliminated))
            {
                self.encounters.queue.remove(0);
                continue;
            }
            let targets: Vec<_> = self
                .encounters
                .queue
                .iter()
                .copied()
                .filter(|t| {
                    t.fleet == first.fleet
                        && (t.attacker == self.player_empire || t.defender == self.player_empire)
                })
                .collect();
            if !targets.is_empty() {
                self.encounters.pending = Some(Encounter::Targets(targets));
                return Ok(vec![]);
            }
            self.encounters.queue.retain(|t| t.fleet != first.fleet);
            let witnesses: Vec<_> =
                self.empires
                    .keys()
                    .copied()
                    .filter(|e| {
                        *e != first.attacker
                            && *e != first.defender
                            && self.observes_system(*e, first.star)
                            && self
                                .combat_fleet(first.fleet)
                                .is_some_and(|f| !self.detected_ships(c, *e, f).is_empty())
                            && (first.planet.is_some()
                                || self.monsters.forces.get(&first.defender).is_some_and(|f| {
                                    !self.detected_ships(c, *e, &f.fleet).is_empty()
                                })
                                || self
                                    .defending_fleets(first)
                                    .any(|f| !self.detected_ships(c, *e, f).is_empty()))
                    })
                    .collect();
            if let Some(events) = &mut self.encounters.turn_events {
                events.extend(
                    witnesses
                        .into_iter()
                        .map(|observer| TurnEvent::ObservedBattle {
                            observer,
                            star: first.star,
                        }),
                );
            }
            let report = self.fight(c, first)?;
            let orbit = self.open_orbit(c, &report)?;
            let mut reports = vec![];
            self.monster_aftermath(c, &report, &mut reports)?;
            reports.push(TurnEvent::Battle(Box::new(report)));
            if let Some(o) = orbit {
                reports.push(TurnEvent::Occupation {
                    alert: o.loss_alert(self),
                    colony: o.colony,
                    star: first.star,
                    owner: first.attacker,
                    previous: first.defender,
                    message: o.summary(self),
                });
            }
            self.archive_reports(c, &reports);
        }
        self.encounters.pending = None;
        self.refresh_blockades();
        if let Some(mut events) = self.encounters.turn_events.take() {
            self.finish_turn(c, &mut events)?;
            return Ok(events);
        }
        Ok(vec![])
    }
    pub(crate) fn encounter_command(
        &mut self,
        c: &ContentRegistry,
        empire: EmpireId,
        cmd: PlayerCommand,
    ) -> Result<Vec<TurnEvent>, CommandError> {
        if empire != self.player_empire {
            return Err(CommandError::NotOwner);
        }
        match cmd {
            PlayerCommand::ShipInitiative(on)
                if matches!(self.encounter(), None | Some(Encounter::Targets(_))) =>
            {
                self.encounters.initiative = on
            }
            PlayerCommand::Tactical(cmd) => {
                let Some(Encounter::Tactical(mut battle)) = self.encounters.pending.take() else {
                    return Err(CommandError::Order("No tactical battle in progress"));
                };
                let instant = cmd == TacticalCommand::Finish;
                match cmd {
                    TacticalCommand::Order { ship, action } => {
                        if battle.active().is_none_or(|s| s.owner != empire) {
                            return Err(CommandError::NotOwner);
                        }
                        battle.act(c, &mut self.rng, ship, action)?;
                    }
                    TacticalCommand::Pilot | TacticalCommand::Finish => loop {
                        let ship = battle
                            .active()
                            .ok_or(CommandError::Order("No active ship"))?
                            .id;
                        let action = battle.pilot(c)?;
                        battle.act(c, &mut self.rng, ship, action)?;
                        if cmd == TacticalCommand::Pilot || battle.winner().is_some() {
                            break;
                        }
                    },
                }
                let cues = battle.take_cues();
                let mut events = Vec::new();
                if !cues.is_empty() {
                    events.push(TurnEvent::CombatFeedback(cues));
                }
                if !instant && battle.winner().is_some() {
                    events.push(TurnEvent::CombatEnded(battle.clone()));
                }
                self.install_battle(c, battle)?;
                return Ok(events);
            }
            PlayerCommand::LaunchPortal {
                fleet,
                include_local_warships,
            } if self.encounter().is_none() => {
                let t = self.launch_portal(c, empire, fleet, include_local_warships)?;
                self.encounters.queue = vec![t];
                self.encounters.pending = Some(Encounter::Targets(vec![t]));
            }
            PlayerCommand::InspectTargets { fleet } if self.encounter().is_none() => {
                if self.fleets.get(&fleet).is_none_or(|f| f.owner != empire) {
                    return Err(CommandError::NotOwner);
                }
                let targets = self.battle_targets(fleet);
                if targets.is_empty() {
                    return Err(CommandError::Order("No opposing force at this star"));
                }
                self.encounters.queue = targets.clone();
                self.encounters.pending = Some(Encounter::Targets(targets));
            }
            PlayerCommand::BribeDragon {
                target,
                destination,
            } => {
                if !matches!(self.encounter(),Some(Encounter::Targets(ts)) if ts.contains(&target))
                    || target.defender != empire
                    || target.planet.is_none()
                    || !self
                        .monsters
                        .forces
                        .get(&target.attacker)
                        .is_some_and(|f| f.kind == "space_dragon" && f.roaming)
                    || target.star == destination
                    || !self.stars.contains_key(&destination)
                {
                    return Err(CommandError::Order(
                        "Choose another system for the attacking dragon",
                    ));
                }
                if self.empires[&empire].treasury < 500 {
                    return Err(CommandError::Order("The dragon demands 500 BC"));
                }
                self.empires.get_mut(&empire).unwrap().treasury -= 500;
                self.monster_route(target.attacker, destination);
                self.encounters.queue.retain(|t| t.fleet != target.fleet);
                return self.next_encounter(c);
            }
            PlayerCommand::DecideBattle { target, engage } => {
                if !matches!(self.encounter(),Some(Encounter::Targets(ts)) if ts.contains(&target))
                    || !self.battle_targets(target.fleet).contains(&target)
                {
                    return Err(CommandError::Order(
                        "That engagement is no longer available",
                    ));
                }
                if !engage && target.attacker != empire {
                    return Err(CommandError::Order("An incoming attack must be resolved"));
                }
                self.encounters.queue.retain(|t| {
                    if engage {
                        t.fleet != target.fleet
                    } else {
                        *t != target
                    }
                });
                if engage {
                    if self.empires[&empire].ship_rules == ShipRules::Tactical {
                        self.begin_war(target);
                        let mut battle = self.with_combat_roster(target, |g| {
                            TacticalBattle::deploy(g, c, target, g.encounters.initiative)
                        })?;
                        battle.apply_net(self, c);
                        self.install_battle(c, Box::new(battle))?;
                    } else {
                        let report = self.fight(c, target)?;
                        self.encounters.pending = Some(Encounter::Result(report));
                    }
                } else {
                    if self.is_antares(target) {
                        self.close_expedition();
                    }
                    return self.next_encounter(c);
                }
            }
            PlayerCommand::Orbit(order) => {
                let Some(Encounter::Orbit(mut o)) = self.encounters.pending.take() else {
                    return Err(CommandError::Order("No colony decision pending"));
                };
                // A saved turn may already be parked at an empty pre-fix orbital decision.
                if order == OrbitOrder::Refrain && self.empty_orbital_decision(c, &o) {
                    return self.next_encounter(c);
                }
                if self.orbit_order(c, &mut o, order)? {
                    let event = TurnEvent::Occupation {
                        alert: o.loss_alert(self),
                        colony: o.colony,
                        star: o.target.star,
                        owner: o.target.attacker,
                        previous: o.target.defender,
                        message: o.summary(self),
                    };
                    self.refresh_blockades();
                    if let Some(events) = &mut self.encounters.turn_events {
                        events.push(event);
                        return self.next_encounter(c);
                    }
                    self.event_log.push(event.clone());
                    self.next_encounter(c)?;
                    return Ok(vec![event]);
                }
                self.encounters.pending = Some(Encounter::Orbit(o));
            }
            PlayerCommand::AcknowledgeBattle => {
                let Some(Encounter::Result(report)) = self.encounters.pending.take() else {
                    return Err(CommandError::Order("No battle report to acknowledge"));
                };
                let mut extra = vec![];
                self.monster_aftermath(c, &report, &mut extra)?;
                self.archive_reports(c, &extra);
                if let Some(events) = &mut self.encounters.turn_events {
                    events.extend(extra);
                }
                let orbit = self.open_orbit(c, &report)?;
                let event = TurnEvent::Battle(Box::new(report));
                if let Some(events) = &mut self.encounters.turn_events {
                    events.push(event)
                } else {
                    self.event_log.push(event.clone());
                    if let Some(o) = orbit {
                        self.encounters.pending = Some(Encounter::Orbit(o));
                        return Ok(vec![event]);
                    }
                    self.next_encounter(c)?;
                    return Ok(vec![event]);
                }
                if let Some(o) = orbit {
                    self.encounters.pending = Some(Encounter::Orbit(o));
                    return Ok(vec![]);
                }
                return self.next_encounter(c);
            }
            _ => return Err(CommandError::Order("Finish the current encounter first")),
        }
        Ok(vec![])
    }
    fn fight(
        &mut self,
        c: &ContentRegistry,
        t: BattleTarget,
    ) -> Result<BattleReport, CommandError> {
        self.begin_war(t);
        let report = self.with_combat_roster(t, |g| g.strategic_battle(c, t))?;
        self.battle_officers(c, &report, None);
        self.refresh_blockades();
        Ok(report)
    }
    fn install_battle(
        &mut self,
        c: &ContentRegistry,
        battle: Box<TacticalBattle>,
    ) -> Result<(), CommandError> {
        self.encounters.pending = Some(if let Some(winner) = battle.winner() {
            let report =
                self.with_combat_roster(battle.target, |g| g.tactical_return(c, &battle, winner))?;
            let xp = (battle
                .ships
                .iter()
                .filter(|s| {
                    Some(s.owner) != winner.victor() && s.status == TacticalStatus::Destroyed
                })
                .map(|s| s.hull as u32 + 1)
                .sum::<u32>()
                / 2)
            .max(1);
            self.battle_officers(c, &report, Some(xp));
            self.refresh_blockades();
            Encounter::Result(report)
        } else {
            Encounter::Tactical(battle)
        });
        Ok(())
    }
    fn begin_war(&mut self, t: BattleTarget) {
        if self.monster_target(t).is_none() {
            self.declare_war(t.attacker, t.defender);
        }
    }
    pub(crate) fn declare_war(&mut self, attacker: EmpireId, defender: EmpireId) {
        if self.at_war(attacker, defender) {
            return;
        }
        self.clear_accounts(attacker, defender);
        self.encounters
            .wars
            .insert((attacker.min(defender), attacker.max(defender)));
        for (a, b) in [(attacker, defender), (defender, attacker)] {
            self.empires.get_mut(&a).unwrap().visible_empires.insert(b);
            let turn = self.turn;
            let r = self.foreign_office(a, b);
            r.war_since = Some(turn);
            r.willingness = -200;
            r.ceasefire = 0;
            r.pact = Pact::None;
        }
    }
    pub(crate) fn refresh_blockades(&mut self) {
        let blockades: BTreeSet<_> = self
            .colonies
            .values()
            .filter(|col| {
                self.fleets.values().any(|f| {
                    f.location == FleetLocation::Orbiting(col.star_id)
                        && self.at_war(f.owner, col.owner)
                        && f.ships.iter().any(|s| self.ships[s].fitted.is_some())
                })
            })
            .map(|c| c.id)
            .collect();
        for id in self.encounters.blockades.difference(&blockades) {
            if let Some(c) = self.colonies.get_mut(id) {
                c.blockaded = false
            }
        }
        for id in &blockades {
            self.colonies.get_mut(id).unwrap().blockaded = true
        }
        self.encounters.blockades = blockades;
    }
    pub(crate) fn train_crews(&mut self, c: &ContentRegistry) {
        let mut gains = Vec::new();
        for fleet in self.fleets.values() {
            let academies = match fleet.location {
                FleetLocation::Orbiting(star) => self
                    .colonies
                    .values()
                    .filter(|col| {
                        col.owner == fleet.owner
                            && col.star_id == star
                            && col.buildings.contains("space_academy")
                    })
                    .count() as u32,
                FleetLocation::InTransit { .. } => 0,
            };
            let instructor = self.ship_instructor(c, fleet.owner);
            gains.extend(
                fleet
                    .ships
                    .iter()
                    .map(|id| (*id, 1 + academies + instructor)),
            );
        }
        for (id, gain) in gains {
            let ship = self.ships.get_mut(&id).unwrap();
            ship.crew_experience = ship
                .crew_experience
                .saturating_add(gain)
                .min(c.equipment.strength.crew_thresholds[2]);
        }
    }
    pub(crate) fn war_contacts(&self) -> impl Iterator<Item = (EmpireId, EmpireId)> + '_ {
        self.encounters.wars.iter().copied()
    }
    pub(crate) fn validate_encounters(&self) -> Result<(), SaveError> {
        let valid = |t: &BattleTarget| {
            [t.attacker, t.defender]
                .iter()
                .all(|a| self.empires.contains_key(a) || self.monsters.forces.contains_key(a))
                && t.attacker != t.defender
                && self.stars.contains_key(&t.star)
                && t.planet
                    .is_none_or(|p| self.planets.get(&p).is_some_and(|p| p.star_id == t.star))
        };
        let e = &self.encounters;
        if e.wars
            .iter()
            .any(|(a, b)| a >= b || !self.empires.contains_key(a) || !self.empires.contains_key(b))
            || e.queue.iter().any(|t| !valid(t))
            || match &e.pending {
                None => !e.queue.is_empty() || e.turn_events.is_some(),
                Some(Encounter::Targets(ts)) => {
                    ts.is_empty()
                        || ts.iter().any(|t| {
                            !valid(t)
                                || !e.queue.contains(t)
                                || !self.battle_targets(t.fleet).contains(t)
                        })
                }
                Some(Encounter::Orbit(o)) => !valid(&o.target) || !o.valid(self),
                Some(Encounter::Tactical(b)) => !valid(&b.target) || !b.valid(self),
                Some(Encounter::Result(r)) => !valid(&r.target) || r.ships.iter().any(|s| {
                    !(self.empires.contains_key(&s.owner)
                        || self.monsters.forces.contains_key(&s.owner))
                        || matches!(s.fate,ShipFate::Retreated(id) if !self.stars.contains_key(&id))
                }),
            }
        {
            return Err(SaveError::InvalidState(
                "Invalid pending encounter or hostilities".into(),
            ));
        }
        Ok(())
    }
}
