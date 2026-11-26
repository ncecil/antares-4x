//! Ordinary empire Quick combat. Ships killed by a salvo finish the current round.
//! Civilian companions remain in the fleet and take part in the aftermath.
use crate::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq)]
enum Fire {
    Missile,
    Special,
    Beam,
    Bomb,
}
#[derive(Clone, Copy)]
struct Battery {
    fire: Fire,
    low: i32,
    high: i32,
    count: u16,
}
#[derive(Clone)]
enum Object {
    Ship(ShipId),
    Base(String),
    Surface(Vec<String>),
}
struct Unit {
    object: Object,
    owner: EmpireId,
    capacity: i32,
    damage: i32,
    shield: i32,
    antaran: bool,
    accuracy: i32,
    dodge: i32,
    ecm: i32,
    scanner: i32,
    battery: Vec<Battery>,
    net_chance: i32,
}
impl Unit {
    fn alive(&self) -> bool {
        self.damage < self.capacity
    }
    fn hit(&mut self, raw: i32) {
        self.damage = self.damage.saturating_add(if self.antaran {
            raw / 4
        } else {
            (raw - self.shield).max(0)
        });
    }
}
fn roll(rng: &mut SimRng, n: i32) -> i32 {
    1 + rng.index(n.max(1) as usize) as i32
}
fn battery(w: &Weapon, count: u16) -> Battery {
    let fire = match w.kind {
        WeaponKind::Beam => Fire::Beam,
        WeaponKind::Missile | WeaponKind::Torpedo => Fire::Missile,
        WeaponKind::Bomb => Fire::Bomb,
        _ => Fire::Special,
    };
    let count = match w.id.as_str() {
        "stellar_converter" => count.div_ceil(4),
        "black_hole_generator" => count.div_ceil(2),
        _ => count,
    };
    Battery {
        fire,
        low: w.min_damage,
        high: w.max_damage,
        count,
    }
}
fn targets(units: &[Unit], owner: EmpireId, attacker: EmpireId, rng: &mut SimRng) -> Option<usize> {
    let ships: Vec<_> = units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.owner != owner && u.alive() && !matches!(u.object, Object::Surface(_)))
        .map(|(i, _)| i)
        .collect();
    if !ships.is_empty() {
        Some(ships[rng.index(ships.len())])
    } else if owner == attacker {
        units
            .iter()
            .position(|u| matches!(u.object, Object::Surface(_)) && u.alive())
    } else {
        None
    }
}
fn salvo(
    units: &mut [Unit],
    source: usize,
    initial: usize,
    b: Battery,
    attacker: EmpireId,
    rng: &mut SimRng,
) {
    let owner = units[source].owner;
    let threshold = match b.fire {
        Fire::Beam => (40 - units[source].accuracy + units[initial].dodge).min(95),
        Fire::Missile => units[initial].ecm - units[source].scanner,
        _ => 0,
    };
    let mut target = initial;
    for _ in 0..b.count {
        if matches!(b.fire, Fire::Beam | Fire::Missile) {
            let roll = roll(rng, 100);
            if roll < threshold && !(b.fire == Fire::Missile && roll > 95) {
                continue;
            }
        }
        let amount = if b.fire == Fire::Missile {
            b.high
        } else {
            b.low + roll(rng, b.high - b.low + 1) - 1
        };
        units[target].hit(amount);
        if !units[target].alive() && b.fire != Fire::Bomb {
            let Some(next) = targets(units, owner, attacker, rng) else {
                break;
            };
            target = next;
        }
    }
}
fn rounds(
    units: &mut [Unit],
    attacker: EmpireId,
    rng: &mut SimRng,
    lost: &mut Vec<String>,
) -> (u32, bool) {
    let mut round = 0;
    let present = |side: bool, us: &[Unit]| {
        us.iter()
            .any(|u| (u.owner == attacker) == side && u.alive())
    };
    while round < 50 && present(true, units) && present(false, units) {
        round += 1;
        let firing: Vec<_> = units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.alive())
            .map(|(i, _)| i)
            .collect();
        for i in firing {
            let owner = units[i].owner;
            let antaran = units[i].antaran;
            let Some(mut target) = targets(units, owner, attacker, rng) else {
                continue;
            };
            let surface = matches!(units[i].object, Object::Surface(_));
            if let Object::Surface(ref structures) = units[i].object
                && structures.iter().any(|s| s == "stellar_converter")
            {
                if let Some((strong, _)) = units
                    .iter()
                    .enumerate()
                    .filter(|(_, u)| u.owner != owner && u.alive())
                    .max_by_key(|(idx, u)| (u.capacity - u.damage, std::cmp::Reverse(*idx)))
                {
                    for _ in 0..4 {
                        units[strong].hit(400)
                    }
                }
                let Some(next) = targets(units, owner, attacker, rng) else {
                    continue;
                };
                target = next;
            }
            for phase in [Fire::Missile, Fire::Special, Fire::Beam, Fire::Bomb] {
                let ok = match phase {
                    Fire::Missile => round <= 3 || !matches!(units[i].object, Object::Ship(_)),
                    Fire::Beam | Fire::Special => round >= 3 || surface,
                    Fire::Bomb => round >= 4 && owner == attacker,
                };
                if !ok {
                    continue;
                }
                let aim = if phase == Fire::Bomb {
                    units
                        .iter()
                        .position(|u| matches!(u.object, Object::Surface(_)) && u.alive())
                } else {
                    Some(target)
                };
                if let Some(aim) = aim {
                    for b in units[i].battery.clone().into_iter().filter(|b| {
                        b.fire
                            == if phase == Fire::Missile && antaran {
                                Fire::Beam
                            } else {
                                phase
                            }
                    }) {
                        salvo(units, i, aim, b, attacker, rng)
                    }
                }
            }
        }
        for unit in units.iter_mut() {
            if let Object::Surface(structures) = &mut unit.object {
                while unit.damage >= 40 && !structures.is_empty() {
                    let key = structures.remove(0);
                    let removed = match key.as_str() {
                        "missile_base" => Some(Fire::Missile),
                        "ground_batteries" => Some(Fire::Beam),
                        "fighter_garrison" => Some(Fire::Special),
                        _ => None,
                    };
                    unit.battery.retain(|b| Some(b.fire) != removed);
                    lost.push(key);
                    unit.damage -= 40;
                }
                if structures.is_empty() {
                    unit.damage = unit.capacity
                }
            }
        }
    }
    (round, !present(false, units) && present(true, units))
}
impl GameState {
    pub(crate) fn strategic_bombing(
        &mut self,
        c: &ContentRegistry,
        t: BattleTarget,
        ships: &[ShipId],
        shield: i32,
    ) -> Result<u32, CommandError> {
        let mut us = vec![Unit {
            antaran: false,
            object: Object::Surface(vec![]),
            owner: t.defender,
            capacity: i32::MAX,
            damage: 0,
            shield,
            accuracy: 0,
            dodge: 0,
            ecm: 0,
            scanner: 0,
            battery: vec![],
            net_chance: 0,
        }];
        self.quick_ships(c, ships, &mut us)?;
        for _ in 0..3 {
            for i in 1..us.len() {
                for fire in [Fire::Missile, Fire::Beam, Fire::Bomb] {
                    for b in us[i].battery.clone().into_iter().filter(|b| b.fire == fire) {
                        salvo(&mut us, i, 0, b, t.attacker, &mut self.rng);
                    }
                }
                if us[0].damage > 30000 {
                    return Ok((us[0].damage / 40) as u32);
                }
            }
        }
        Ok((us[0].damage / 40) as u32)
    }
    fn quick_ships(
        &self,
        c: &ContentRegistry,
        ids: &[ShipId],
        units: &mut Vec<Unit>,
    ) -> Result<(), CommandError> {
        let mut bonuses = [0; 5];
        let best = |bit| {
            ids.iter()
                .map(|id| self.local_skill(c, self.ships[id].owner, OfficerPost::Ship(*id), bit))
                .max()
                .unwrap_or(0)
        };
        let weaponry = best(14);
        let helmsman = best(6);
        let ordnance = best(10);
        for &id in ids {
            let s = &self.ships[&id];
            let Some(f) = &s.fitted else { continue };
            let eq = &c.equipment;
            let h = eq
                .classes
                .iter()
                .find(|h| h.id == f.fit.hull)
                .ok_or_else(|| missing("combat hull", &f.fit.hull))?;
            let owner = &self.empires[&s.owner];
            let mut battery_list = vec![];
            for b in &f.fit.banks {
                let w = eq
                    .weapons
                    .iter()
                    .find(|w| w.id == b.weapon)
                    .ok_or_else(|| missing("weapon", &b.weapon))?;
                battery_list.push(battery(w, b.count));
            }
            for id in &f.fit.specials {
                let system = eq
                    .specials
                    .iter()
                    .find(|s| s.id == *id)
                    .ok_or_else(|| missing("special", id))?;
                for (i, bonus) in bonuses.iter_mut().enumerate() {
                    let group = i as i32 + 1;
                    if system.group == group
                        || system.group == 6 && matches!(group, 3 | 4)
                        || system.group == 7 && matches!(group, 2 | 5)
                    {
                        *bonus = (*bonus).max(system.value)
                    }
                }
            }
            for b in &mut battery_list {
                let bonus = match b.fire {
                    Fire::Missile => bonuses[4] + ordnance,
                    Fire::Beam => bonuses[1] + ordnance,
                    _ => 0,
                };
                b.low = b.low * (100 + bonus) / 100;
                b.high = b.high * (100 + bonus) / 100;
            }
            let armor = eq
                .armor
                .iter()
                .find(|a| a.tech == f.quote.armor)
                .ok_or_else(|| missing("armor", &f.quote.armor))?;
            let drive = eq
                .drives
                .iter()
                .position(|d| d.tech == f.quote.drive)
                .unwrap_or(1) as i32;
            let scanner = [
                ("sensors", 70),
                ("neutron_scanner", 40),
                ("tachyon_scanner", 20),
            ]
            .into_iter()
            .find(|(id, _)| owner.known_techs.contains(*id))
            .map_or(0, |(_, v)| v);
            units.push(Unit {
                object: Object::Ship(id),
                owner: s.owner,
                capacity: (h.hits * (100 + armor.protection) / 100).max(1),
                damage: s.structure_damage.min(i32::MAX as u32) as i32,
                antaran: self
                    .monsters
                    .forces
                    .get(&s.owner)
                    .is_some_and(|f| matches!(f.kind.as_str(), "antaran_raid" | "antares_defense")),
                shield: f.quote.absorption,
                accuracy: f.quote.attack + bonuses[0] + s.captain_attack + weaponry,
                dodge: h.dodge
                    + (drive - 1) * 10
                    + crate::strength::racial_bonus(c, owner, 6)
                    + bonuses[2]
                    + helmsman,
                ecm: bonuses[3],
                scanner,
                battery: battery_list,
                net_chance: h.net_chance,
            });
        }
        Ok(())
    }
    fn defenses(&self, c: &ContentRegistry, col: &Colony) -> Vec<Unit> {
        let e = &self.empires[&col.owner];
        let eq = &c.equipment;
        let best = |kind: WeaponKind, fallback: &str| {
            eq.weapons
                .iter()
                .filter(|w| {
                    w.kind == kind
                        && w.access == EquipmentAccess::Player
                        && (e.known_techs.contains(&w.id) || w.id == fallback)
                })
                .max_by_key(|w| w.damage)
        };
        let beam = best(WeaponKind::Beam, "laser_cannon");
        let missile = best(WeaponKind::Missile, "nuclear_missile");
        let electronics = |rows: &[Electronics]| {
            rows.iter()
                .rev()
                .find(|x| e.known_techs.contains(&x.tech))
                .map_or(0, |x| x.value)
        };
        let base_unit = |object, capacity, battery| Unit {
            object,
            capacity,
            battery,
            owner: col.owner,
            damage: 0,
            antaran: false,
            shield: 0,
            accuracy: 0,
            dodge: 0,
            ecm: 0,
            scanner: 0,
            net_chance: 0,
        };
        let mut units = vec![];
        let installations: Vec<_> = [
            "stellar_converter",
            "missile_base",
            "ground_batteries",
            "fighter_garrison",
        ]
        .into_iter()
        .filter(|s| col.buildings.contains(*s))
        .map(String::from)
        .collect();
        if !installations.is_empty() {
            let mut banks = vec![];
            if col.buildings.contains("missile_base")
                && let Some(w) = missile
            {
                banks.push(battery(w, 4))
            }
            if col.buildings.contains("ground_batteries")
                && let Some(w) = beam
            {
                banks.push(battery(w, 6))
            }
            if col.buildings.contains("fighter_garrison")
                && let Some(w) = best(WeaponKind::Device, "")
            {
                banks.push(battery(w, 3))
            }
            let mut surface = base_unit(
                Object::Surface(installations),
                40 * (col.population() as i32 + col.buildings.len() as i32),
                banks,
            );
            for (shield, v) in [
                ("radiation_shield", 10),
                ("barrier_shield", 30),
                ("flux_shield", 20),
            ] {
                if col.buildings.contains(shield) {
                    surface.ecm += v;
                }
            }
            units.push(surface)
        }
        if let Some(base) = eq
            .orbitals
            .iter()
            .find(|b| col.buildings.contains(&b.building))
        {
            let mut banks = vec![];
            if let Some(w) = missile {
                banks.push(battery(w, base.missiles))
            }
            if let Some(w) = beam {
                banks.push(battery(w, base.beams))
            }
            let armor = eq
                .armor
                .iter()
                .rev()
                .find(|a| e.known_techs.contains(&a.tech))
                .map_or(0, |a| a.protection);
            let mut unit = base_unit(
                Object::Base(base.building.clone()),
                base.hits * (100 + armor) / 100,
                banks,
            );
            unit.shield = electronics(&eq.shields);
            unit.accuracy = electronics(&eq.computers);
            unit.dodge = base.dodge;
            units.push(unit)
        }
        units
    }
    pub(crate) fn installation_firepower(&self, c: &ContentRegistry, col: &Colony) -> i32 {
        self.defenses(c, col)
            .iter()
            .flat_map(|unit| &unit.battery)
            .map(|b| i32::from(b.count) * b.high)
            .sum()
    }
    pub(crate) fn strategic_battle(
        &mut self,
        c: &ContentRegistry,
        t: BattleTarget,
    ) -> Result<BattleReport, CommandError> {
        let attackers = self.fleets[&t.fleet].ships.clone();
        let defenders: Vec<_> = self
            .defending_fleets(t)
            .flat_map(|f| f.ships.iter().copied())
            .collect();
        let colony = t.planet.and_then(|p| self.planets[&p].colony_id);
        let mut units = colony.map_or_else(Vec::new, |id| self.defenses(c, &self.colonies[&id]));
        let orbital = units
            .iter()
            .position(|u| matches!(u.object, Object::Base(_)))
            .map(|i| units.remove(i));
        self.quick_ships(c, &attackers, &mut units)?;
        if colony.is_some_and(|id| self.colonies[&id].buildings.contains("artemis_system_net")) {
            for u in units.iter_mut().filter(|u| u.owner == t.attacker) {
                if roll(&mut self.rng, 100) <= u.net_chance {
                    u.damage += 74 + roll(&mut self.rng, 201)
                }
            }
        }
        self.quick_ships(c, &defenders, &mut units)?;
        units.extend(orbital);
        let mut lost_buildings = vec![];
        let (rounds, attacker_won) =
            rounds(&mut units, t.attacker, &mut self.rng, &mut lost_buildings);
        let mut dead = BTreeSet::new();
        for unit in &units {
            match &unit.object {
                Object::Ship(id) => {
                    if !unit.alive() {
                        dead.insert(*id);
                        continue;
                    }
                    let e = &self.empires[&unit.owner];
                    let s = self.ships.get_mut(id).unwrap();
                    s.structure_damage = if e.known_techs.contains("advanced_damage_control")
                        || e.race(c).diet == Diet::Cybernetic
                    {
                        0
                    } else if e.ship_rules == ShipRules::Strategic {
                        unit.damage as u32
                    } else {
                        ((unit.damage * 100 / unit.capacity)
                            * s.fitted.as_ref().unwrap().quote.structure
                            / 100) as u32
                    };
                }
                Object::Base(key) if !unit.alive() => lost_buildings.push(key.clone()),
                _ => {}
            }
        }
        if let Some(col) = colony {
            let yard = self.colonies.get_mut(&col).unwrap();
            for key in &lost_buildings {
                yard.buildings.remove(key);
                if c.equipment.orbitals.iter().any(|b| b.building == *key) {
                    let large = |b: &BuildItem| matches!(b,BuildItem::Reserved(r) if c.hulls.get(&r.hull).is_some_and(|h|h.command_points>=3));
                    if yard.build_queue.first().is_some_and(large) {
                        yard.paid_work = 0
                    }
                    yard.build_queue.retain(|b| !large(b));
                }
            }
        }
        let unescorted = defenders.iter().all(|id| self.ships[id].fitted.is_none())
            && units.iter().all(|u| u.owner != t.defender);
        if unescorted {
            dead.extend(&defenders)
        }
        let loser = if attacker_won { t.defender } else { t.attacker };
        let destination = if self.is_antares(t) && loser == t.attacker {
            Some(t.star)
        } else {
            self.retreat_destination(loser, t.star)
        };
        let mut ships = vec![];
        for id in defenders.into_iter().chain(attackers) {
            let s = &self.ships[&id];
            let fate = if dead.contains(&id) {
                ShipFate::Destroyed
            } else if s.owner == loser {
                destination.map_or(ShipFate::Stranded, ShipFate::Retreated)
            } else {
                ShipFate::Holding
            };
            ships.push(ShipOutcome {
                hull_id: Some(s.hull_id.clone()),
                captured_from: None,
                id,
                name: s.name.clone(),
                owner: s.owner,
                structure_damage: s.structure_damage,
                armor_damage: s.armor_damage,
                fate: fate.clone(),
            });
            match fate {
                ShipFate::Stranded | ShipFate::Destroyed => {
                    self.take_ship(id);
                }
                ShipFate::Retreated(destination) => {
                    self.missions.remove(&id);
                    let f = self.fleet_of(id).unwrap().id;
                    self.fleets.get_mut(&f).unwrap().returning = true;
                    self.fleets.get_mut(&f).unwrap().location = FleetLocation::InTransit {
                        origin: t.star,
                        destination,
                    };
                }
                ShipFate::Holding => {}
            }
        }
        Ok(BattleReport {
            mutual_elimination: false,
            surface_losses: Default::default(),
            target: t,
            attacker_won,
            rounds,
            ships,
            lost_buildings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ship(id: u32, owner: u32) -> Unit {
        Unit {
            object: Object::Ship(ShipId(id)),
            owner: EmpireId(owner),
            capacity: 100,
            damage: 0,
            antaran: false,
            shield: 1,
            accuracy: 100,
            dodge: 0,
            ecm: 0,
            scanner: 0,
            battery: vec![],
            net_chance: 0,
        }
    }
    #[test]
    fn per_hit_absorption_and_round_limit() {
        let mut victim = ship(1, 1);
        victim.hit(3);
        assert_eq!(victim.damage, 2);
        victim.hit(1);
        victim.hit(1);
        assert_eq!(victim.damage, 2);
        let mut us = [ship(0, 0), victim];
        assert_eq!(
            rounds(&mut us, EmpireId(0), &mut SimRng::new(4), &mut vec![]),
            (50, false)
        );
    }
    #[test]
    fn opponents_marked_lost_fire_before_cleanup() {
        let mut units = [ship(0, 0), ship(1, 1)];
        for u in &mut units {
            u.battery.push(Battery {
                fire: Fire::Beam,
                count: 1,
                low: 101,
                high: 101,
            });
        }
        assert_eq!(
            rounds(&mut units, EmpireId(0), &mut SimRng::new(4), &mut vec![]),
            (3, false)
        );
        assert!(units.iter().all(|u| !u.alive()));
    }
}
