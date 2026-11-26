use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatInternals {
    pub computer: i32,
    #[serde(default)]
    pub computer_initial: i32,
    #[serde(default)]
    pub absorption_initial: i32,
    #[serde(default)]
    pub device_initial: Vec<i32>,
    pub shield: i32,
    pub shield_initial: i32,
    pub full_face: i32,
    pub computer_bonus: i32,
    pub impervious_armor: bool,
    pub weapons: Vec<i32>,
    pub unit_size: Vec<i32>,
    pub devices: Vec<i32>,
    pub broken: Vec<String>,
}

impl BattleShip {
    pub(super) fn fit_internals(&mut self, c: &ContentRegistry) {
        let hull = &c.equipment.classes[self.hull.min(c.equipment.classes.len() - 1)];
        let i = &mut self.systems.internals;
        i.computer = hull.computer_hits;
        i.computer_initial = i.computer;
        i.absorption_initial = self.absorption;
        i.shield_initial = if self.shield_max > 0 {
            hull.shield_hits
        } else {
            0
        };
        i.shield = i.shield_initial;
        i.full_face = self.shield_max;
        i.unit_size = self
            .banks
            .iter()
            .map(|b| {
                let Some(w) = c.equipment.weapons.iter().find(|w| w.id == b.fit.weapon) else {
                    return 1;
                };
                let mods = b.fit.modifications;
                let ammo = match b.fit.ammunition {
                    2 => 10,
                    5 => 20,
                    10 => 30,
                    15 => 35,
                    20 => 40,
                    _ => 0,
                };
                let mount = c
                    .equipment
                    .modifiers
                    .iter()
                    .find(|m| (m.bit == 1 || m.bit == 2) && mods & (1 << m.bit) != 0)
                    .map_or(0, |m| m.space);
                let base = (w.space + ammo) * (100 + mount) / 100;
                let extra: i32 = c
                    .equipment
                    .modifiers
                    .iter()
                    .filter(|m| m.bit >= 3 && mods & (1 << m.bit) != 0)
                    .map(|m| m.space)
                    .sum();
                let arc = match b.fit.arc {
                    FiringArc::Forward | FiringArc::Aft => 0,
                    FiringArc::All => 50,
                    _ => 25,
                };
                (base * (100 + extra + if w.kind == WeaponKind::Beam { arc } else { 0 }) / 1000)
                    .max(1)
            })
            .collect();
        i.weapons = self
            .banks
            .iter()
            .zip(&i.unit_size)
            .map(|(b, u)| i32::from(b.working) * u)
            .collect();
        i.devices = self
            .specials
            .iter()
            .map(|key| {
                if matches!(
                    key.as_str(),
                    "reinforced_hull"
                        | "battle_pods"
                        | "extended_fuel_tanks"
                        | "heavy_armor"
                        | "quantum_detonator"
                ) {
                    return 0;
                }
                c.equipment
                    .specials
                    .iter()
                    .find(|s| &s.id == key)
                    .and_then(|s| s.space.get(self.hull))
                    .copied()
                    .unwrap_or(10)
                    .div_euclid(10)
                    .max(1)
            })
            .collect();
        i.device_initial = i.devices.clone();
    }

    pub(super) fn repair(&mut self, percent: i32) {
        if percent <= 0 {
            return;
        }
        let restored = ((self.armor_max + self.structure_max) * percent / 100).max(1);
        let hull = (self.structure_max - self.structure).min(restored);
        self.structure += hull;
        self.armor = (self.armor + restored - hull).min(self.armor_max);
        let i = &mut self.systems.internals;
        let maxima = self
            .banks
            .iter()
            .zip(&i.unit_size)
            .map(|(b, u)| i32::from(b.fit.count) * u)
            .collect::<Vec<_>>();
        let total = self.engines_max / 2
            + i.computer_initial
            + i.shield_initial
            + maxima.iter().sum::<i32>()
            + i.device_initial.iter().sum::<i32>();
        let mut budget = (total * percent / 200).max(1);
        let mut restore = |value: &mut i32, max: i32| {
            let amount = (max - *value).clamp(0, budget);
            *value += amount;
            budget -= amount;
        };
        restore(&mut self.engines, self.engines_max);
        let offline = i.computer == 0;
        restore(&mut i.computer, i.computer_initial);
        if offline && i.computer > 0 {
            self.offense += i.computer_bonus;
        }
        for (j, (value, maximum)) in i.weapons.iter_mut().zip(maxima).enumerate() {
            restore(value, maximum);
            self.banks[j].working = ((*value + i.unit_size[j] - 1) / i.unit_size[j].max(1)) as u16;
        }
        restore(&mut i.shield, i.shield_initial);
        if i.shield > 0 {
            self.absorption = i.absorption_initial;
            self.shield_max = i.full_face * i.shield / i.shield_initial.max(1);
        }
        for (j, (value, maximum)) in i.devices.iter_mut().zip(&i.device_initial).enumerate() {
            restore(value, *maximum);
            if *value == *maximum && *value > 0 {
                i.broken.retain(|id| Some(id) != self.specials.get(j));
            }
        }
    }

    pub(super) fn penetrate(
        &mut self,
        rng: &mut SimRng,
        mut amount: i32,
        bypass: bool,
        drive: bool,
    ) {
        while amount > 0 && self.structure > 0 {
            let i = &mut self.systems.internals;
            let system_hits = i.weapons.iter().sum::<i32>()
                + i.devices.iter().sum::<i32>()
                + i.computer
                + i.shield
                + self.engines / 2;
            if !drive
                && (system_hits == 0
                    || !bypass
                        && roll(rng, 100)
                            > system_hits * 100 / (system_hits + self.structure).max(1))
            {
                self.structure = (self.structure - amount).max(0);
                break;
            }
            let weights = [self.engines, i.computer, i.shield]
                .into_iter()
                .chain(i.weapons.iter().copied())
                .chain(i.devices.iter().copied());
            let total = weights.clone().sum::<i32>();
            if total <= 0 {
                self.structure = (self.structure - amount).max(0);
                break;
            }
            let mut pick = if drive {
                0
            } else {
                rng.index(total as usize) as i32
            };
            let slot = if drive {
                0
            } else {
                weights
                    .enumerate()
                    .find_map(|(slot, w)| {
                        pick -= w;
                        (pick < 0).then_some(slot)
                    })
                    .unwrap_or(0)
            };
            let pool = match slot {
                0 => &mut self.engines,
                1 => &mut i.computer,
                2 => &mut i.shield,
                n if n < 3 + i.weapons.len() => &mut i.weapons[n - 3],
                n => &mut i.devices[n - 3 - i.weapons.len()],
            };
            let spent = amount.min(*pool);
            *pool -= spent;
            amount -= spent;
            match slot {
                0 => {
                    self.movement = self.movement.min(self.current_speed());
                    self.structure = (self.structure - amount).max(0);
                    break;
                }
                1 if i.computer == 0 => {
                    self.offense -= i.computer_bonus;
                }
                2 => {
                    self.shield_max = i.full_face * i.shield / i.shield_initial.max(1);
                    self.shields
                        .iter_mut()
                        .for_each(|v| *v = (*v).min(self.shield_max));
                    if i.shield == 0 {
                        self.absorption = 0;
                    }
                }
                n if (3..3 + i.weapons.len()).contains(&n) => {
                    let j = n - 3;
                    let Some(size) = i.unit_size.get(j).copied().filter(|n| *n > 0) else {
                        continue;
                    };
                    if j >= self.banks.len() {
                        continue;
                    }
                    let surviving = (i.weapons[j] + size - 1) / size;
                    self.banks[j].working = self.banks[j].working.min(surviving as u16);
                    if surviving == 0 {
                        self.banks[j].ready = false;
                        match self.banks[j].fit.weapon.as_str() {
                            "stasis_field" => self.systems.stasis = None,
                            "tractor_beam" => self.systems.tractor = None,
                            _ => {}
                        }
                    }
                }
                n if n >= 3 + i.weapons.len() => {
                    let idx = n - 3 - i.weapons.len();
                    if i.devices[idx] == 0
                        && let Some(id) = self.specials.get(idx)
                    {
                        i.broken.push(id.clone());
                    }
                }
                _ => {}
            }
        }
    }
}
