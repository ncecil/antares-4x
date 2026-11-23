//! Normal (shielded) strength used by maintenance. Bombardment and nebula
//! ratings have separate consumers and do not contribute to a forced sale.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

fn best_tier<'a>(keys: impl DoubleEndedIterator<Item = &'a String>, empire: &Empire) -> usize {
    keys.enumerate()
        .filter(|(_, key)| empire.known_techs.contains(*key))
        .map(|(i, _)| i)
        .last()
        .unwrap_or(0)
}
pub(crate) fn racial_bonus(c: &ContentRegistry, e: &Empire, trait_id: usize) -> i32 {
    let level = e.race(c).trait_levels[trait_id];
    if level == 0 {
        0
    } else {
        i32::from(c.civilization.trait_bonuses[trait_id][level as usize - 1])
    }
}
impl GameState {
    /// turn_contacts.c makes visibility mutual when either empire can reach a
    /// settlement using extended fuel, including fuel supplied by a direct ally.
    pub(crate) fn refresh_contacts(&mut self, c: &ContentRegistry) {
        let sources: Vec<_> = self
            .empires
            .values()
            .filter(|e| !e.eliminated)
            .map(|e| {
                let fuel = c
                    .equipment
                    .fuel
                    .iter()
                    .rev()
                    .find(|f| e.known_techs.contains(&f.tech))
                    .map_or(0, |f| f.range);
                let radius = if fuel == 255 {
                    f32::INFINITY
                } else {
                    (fuel * 3 / 2) as f32 * PARSECS_TO_WORLD
                };
                let sites = self
                    .supply_stars(e.id)
                    .into_iter()
                    .map(|s| self.stars[&s].position)
                    .collect::<Vec<_>>();
                let owned = self
                    .colonies
                    .values()
                    .filter(|v| v.owner == e.id)
                    .map(|v| self.stars[&v.star_id].position)
                    .chain(
                        self.outposts
                            .iter()
                            .filter(|(_, id)| **id == e.id)
                            .map(|(p, _)| self.stars[&self.planets[p].star_id].position),
                    )
                    .collect::<Vec<_>>();
                (e.id, radius, sites, owned)
            })
            .collect();
        let mut contacts: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        let reaches = |ports: &[[f32; 2]], colony: &[[f32; 2]], range: f32| {
            ports
                .iter()
                .any(|p| colony.iter().any(|q| distance(*p, *q) <= range))
        };
        for (i, (a, range_a, sites_a, owned_a)) in sources.iter().enumerate() {
            for (b, range_b, sites_b, owned_b) in &sources[..i] {
                if reaches(sites_a, owned_b, *range_a) || reaches(sites_b, owned_a, *range_b) {
                    contacts.entry(*a).or_default().insert(*b);
                    contacts.entry(*b).or_default().insert(*a);
                }
            }
        }
        // Meeting a fleet or settlement at the same system opens communication.
        for fleet in self.fleets.values() {
            if let FleetLocation::Orbiting(star) = fleet.location {
                for e in self.empires.values().filter(|e| {
                    e.id != fleet.owner
                        && !e.eliminated
                        && self.observes_system(e.id, star)
                        && !self.detected_ships(c, e.id, fleet).is_empty()
                }) {
                    contacts.entry(e.id).or_default().insert(fleet.owner);
                    contacts.entry(fleet.owner).or_default().insert(e.id);
                }
            }
        }
        for (a, b) in self.war_contacts() {
            contacts.entry(a).or_default().insert(b);
            contacts.entry(b).or_default().insert(a);
        }
        for (id, e) in &mut self.empires {
            let current = contacts.remove(id).unwrap_or_default();
            if let Some(new) = current.symmetric_difference(&e.visible_empires).max()
                && current.contains(new)
            {
                e.intel.past_contacts.insert(*new);
            }
            e.visible_empires = current;
        }
    }
    pub(crate) fn valuation_opponents(&self, owner: EmpireId) -> Vec<&Empire> {
        let empire = &self.empires[&owner];
        let others = || self.empires.values().filter(|e| e.id != owner);
        let visible: Vec<_> = others()
            .filter(|e| empire.visible_empires.contains(&e.id))
            .collect();
        if !visible.is_empty() {
            return visible;
        }
        let humans: Vec<_> = others().filter(|e| !e.eliminated && e.is_human).collect();
        if !humans.is_empty() {
            humans
        } else {
            others().filter(|e| !e.eliminated).collect()
        }
    }

    pub(crate) fn ship_worths(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> BTreeMap<ShipId, i32> {
        let opponents = self.valuation_opponents(owner);
        let empire = &self.empires[&owner];
        self.ships
            .values()
            .filter(|s| s.owner == owner)
            .map(|ship| {
                let worth = ship
                    .fitted
                    .as_ref()
                    .filter(|_| !opponents.is_empty())
                    .map_or(0, |fit| {
                        let total: i64 = opponents
                            .iter()
                            .map(|e| i64::from(normal_strength(c, empire, ship, fit, e)))
                            .sum();
                        let command = c.hulls.get(&ship.hull_id).map_or(1, |h| h.command_points);
                        (total / (opponents.len() as i64 * i64::from(command.max(1)))) as i32
                    });
                (ship.id, worth)
            })
            .collect()
    }
}
pub(crate) fn normal_strength(
    c: &ContentRegistry,
    owner: &Empire,
    ship: &Ship,
    installed: &FittedShip,
    observer: &Empire,
) -> i32 {
    let eq = &c.equipment;
    let rules = &eq.strength;
    let strategic = owner.ship_rules == ShipRules::Strategic;
    let blueprint = if strategic {
        owner
            .stock_design(&installed.fit.hull)
            .map_or(&installed.fit, |d| &d.current.fit)
    } else {
        &installed.fit
    };
    let shield_tier = |e: &Empire| best_tier(eq.shields.iter().map(|j| &j.tech), e);
    let drive = best_tier(eq.drives.iter().map(|j| &j.tech), observer);
    let dodge = rules.drive_speed[drive] * 5
        + racial_bonus(c, observer, 6)
        + 20 * i32::from(observer.race(c).trait_levels[29] == 1);
    let shield = eq.shields[shield_tier(observer)].value;
    let accuracy = if strategic {
        eq.computers[best_tier(eq.computers.iter().map(|j| &j.tech), owner)].value
            + racial_bonus(c, owner, 7)
    } else {
        let rank = (rules
            .crew_thresholds
            .iter()
            .take_while(|t| ship.crew_experience >= **t)
            .count()
            + usize::from(owner.race(c).warlord))
        .min(4);
        installed.quote.attack + rules.crew_attack[rank] + ship.captain_attack
    };
    let mut total = 0i64;
    for bank in &blueprint.banks {
        let Some(mut weapon) = eq.weapons.iter().find(|w| w.id == bank.weapon) else {
            continue;
        };
        let flags = bank.modifications;
        let mut count = i64::from(bank.count);
        let mut damage = weapon.damage;
        if flags & 64 == 0
            && !matches!(
                weapon.id.as_str(),
                "gyro_destabilizer" | "spatial_compressor"
            )
        {
            let substitute = match weapon.id.as_str() {
                "fighter_bays" => eq
                    .weapons
                    .iter()
                    .filter(|w| {
                        w.kind == WeaponKind::Beam
                            && w.modifications & 4 != 0
                            && owner.known_techs.contains(&w.id)
                    })
                    .max_by_key(|w| w.damage)
                    .or_else(|| eq.weapons.iter().find(|w| w.id == "laser_cannon")),
                "bomber_bays" | "heavy_fighter_bays" => eq
                    .weapons
                    .iter()
                    .filter(|w| w.kind == WeaponKind::Bomb && owner.known_techs.contains(&w.id))
                    .max_by_key(|w| w.damage)
                    .or_else(|| eq.weapons.iter().find(|w| w.id == "nuclear_bomb")),
                "assault_shuttles" => eq.weapons.iter().find(|w| w.id == "mauler_device"),
                _ => None,
            };
            if let Some(w) = substitute {
                weapon = w;
                count *= 3;
            } else if weapon.id == "pulsar" {
                count *= 3;
            }
            damage = weapon.damage;
            if flags & 2 != 0 {
                damage += (damage * 50 + 50) / 100;
            } else if flags & 4 != 0 {
                damage = (damage * 50 + 50) / 100;
            }
            damage = (damage - shield).max(0);
        }
        let weighted = count * i64::from(damage);
        let weighted = match weapon.kind {
            WeaponKind::Beam => {
                weighted
                    * i64::from((accuracy + 50 - dodge + 25 * i32::from(flags != 0)).clamp(10, 100))
                    / 100
            }
            WeaponKind::Missile if bank.ammunition == 2 => weighted * 3 / 4,
            WeaponKind::Torpedo => weighted * 3 / 4,
            WeaponKind::Bomb => 0,
            _ => weighted,
        };
        let percent: i32 = [2, 4, 32, 128, 256, 512, 1024, 2048, 4096, 8192, 16384]
            .iter()
            .zip(rules.damage_modifiers)
            .filter(|(bit, _)| flags & **bit != 0)
            .map(|(_, p)| p)
            .sum();
        total += (weighted * i64::from(100 + percent) / 100).min(64000);
    }
    if strategic {
        return total.min(64000) as i32;
    }
    let actual = eq
        .shields
        .iter()
        .position(|x| x.tech == installed.quote.shield)
        .unwrap_or(0);
    let diff = shield_tier(owner) as i32 - actual as i32;
    total = total * i64::from((100 + diff.min(0) * 10).max(10)) / 100;
    let hits = (i64::from(installed.quote.structure) + i64::from(installed.quote.plating)
        - i64::from(ship.structure_damage)
        - i64::from(ship.armor_damage))
    .max(0);
    let compressed = if hits <= 100 {
        hits + (100 - hits) / 10
    } else {
        100 + (hits - 100) / 4
    };
    (total * compressed / 100)
        .max(i64::from(total > 0))
        .min(64000) as i32
}
