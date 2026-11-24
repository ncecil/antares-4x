//! Boarding and planetary landings use the same opposed rolls and unit health.
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundStats {
    pub equipment: i32,
    pub race: i32,
    pub gravity_hp: u16,
    pub powered_armor: bool,
    pub battleoids: bool,
}

impl GroundStats {
    pub(crate) fn new(c: &ContentRegistry, e: &Empire, defending: bool) -> Self {
        let race = e.race(c);
        let gear = &c.equipment.ground_gear;
        let best = |group: &str| {
            gear.iter()
                .filter(|r| r.family == group && e.known_techs.contains(&r.tech))
                .map(|r| r.attack)
                .max()
                .unwrap_or(0)
        };
        Self {
            equipment: best("armor")
                + best("rifle")
                + best("shield")
                + 10 * i32::from(e.known_techs.contains("anti_grav_harness")),
            race: crate::strength::racial_bonus(c, e, 8)
                - 10 * i32::from(race.gravity == Gravity::Low)
                + 10 * i32::from(defending && race.subterranean),
            gravity_hp: u16::from(race.gravity == Gravity::High),
            powered_armor: e.known_techs.contains("powered_armor"),
            battleoids: e.known_techs.contains("battleoids"),
        }
    }
    pub(crate) fn marine_attack(self) -> i32 {
        self.race + self.equipment + 10 * i32::from(self.powered_armor)
    }
}

#[derive(Debug, Deserialize)]
pub struct GroundGear {
    pub family: String,
    pub tech: String,
    pub attack: i32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundForce {
    /// Armor, marines, militia and insurgents, in combat order.
    pub units: [u32; 4],
    pub stats: GroundStats,
}
impl GroundForce {
    fn attack(&self, phase: usize, enemy: GroundStats) -> i32 {
        self.stats.race
            + if phase == 3 {
                enemy.equipment
            } else {
                self.stats.equipment
            }
            + match phase {
                0 => 10 + 10 * i32::from(self.stats.battleoids),
                1 => 10 * i32::from(self.stats.powered_armor),
                2 => -10,
                _ => -20,
            }
    }
    fn hit(&mut self, phase: usize, wounds: &mut u16) {
        let health = 1
            + self.stats.gravity_hp
            + match phase {
                0 => 1 + u16::from(self.stats.battleoids),
                1 => u16::from(self.stats.powered_armor),
                _ => 0,
            };
        *wounds += 1;
        if *wounds >= health {
            self.units[phase] -= 1;
            *wounds = 0;
        }
    }
}
pub(crate) fn resolve_ground(a: &mut GroundForce, d: &mut GroundForce, rng: &mut SimRng) {
    observe_ground(a, d, rng, |_, _| {});
}
pub(crate) fn observe_ground(
    a: &mut GroundForce,
    d: &mut GroundForce,
    rng: &mut SimRng,
    mut after: impl FnMut(&GroundForce, &GroundForce),
) {
    let (mut aw, mut dw) = (0, 0);
    while let (Some(i), Some(j)) = (
        a.units.iter().position(|n| *n > 0),
        d.units.iter().position(|n| *n > 0),
    ) {
        let attack = a.attack(i, d.stats) + rng.index(100) as i32 + 1;
        let defense = d.attack(j, a.stats) + rng.index(100) as i32 + 1;
        if attack <= defense {
            a.hit(i, &mut aw)
        }
        if defense <= attack {
            d.hit(j, &mut dw)
        }
        after(a, d);
    }
}
