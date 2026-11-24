use crate::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TraitChoice {
    Rating { group: u8, level: u8 },
    Toggle(u8),
}

#[derive(Debug, Clone)]
pub struct EvolutionDraft {
    pub ratings: [u8; 9],
    pub toggles: [bool; 22],
    pub picks: i32,
    negatives: i32,
    baseline: [i8; 31],
    initial_picks: i32,
}

impl EvolutionDraft {
    pub fn begin(e: &Empire, c: &ContentRegistry) -> Result<Self, CommandError> {
        if !e.can_evolve() {
            return Err(CommandError::Order("Evolutionary Mutation is unavailable"));
        }
        let baseline = e.race(c).trait_levels;
        let mut draft = Self {
            ratings: std::array::from_fn(|i| baseline[1 + i] as u8),
            toggles: std::array::from_fn(|i| match i {
                6 => baseline[15] < 0,
                _ => baseline[10 + i - usize::from(i > 6)] == 1,
            }),
            picks: 0,
            negatives: 0,
            baseline,
            initial_picks: 0,
        };
        draft.recalculate(c);
        draft.initial_picks = draft.picks;
        Ok(draft)
    }
    fn recalculate(&mut self, c: &ContentRegistry) {
        let costs = &c.civilization.pick_costs;
        let ratings = self
            .ratings
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0)
            .map(|(i, v)| costs[i * 3 + *v as usize - 1]);
        let toggles = self
            .toggles
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(i, _)| costs[31 + i]);
        self.picks = c.civilization.base_picks + 4 - costs[27 + self.baseline[0] as usize / 2];
        self.negatives = costs[27 + self.baseline[0] as usize / 2].min(0);
        for cost in ratings.chain(toggles) {
            self.picks -= cost;
            self.negatives += cost.min(0);
        }
    }
    pub fn permitted(&self, c: &ContentRegistry, choice: TraitChoice) -> bool {
        let costs = &c.civilization.pick_costs;
        match choice {
            TraitChoice::Rating { group, level } if group < 9 && (1..=3).contains(&level) => {
                let i = usize::from(group);
                let current = self.baseline[i + 1] as u8;
                let cost = costs[i * 3 + usize::from(level) - 1];
                // A maximum positive baseline cannot change. In particular, Sakkra growth
                // never needs the original editor's out-of-bounds prior-cost lookup.
                if current == 3 {
                    return false;
                }
                let old = if current == 0 {
                    0
                } else {
                    let offset = (i * 3) as isize + isize::from(self.baseline[i]) - 1;
                    let Some(old) = usize::try_from(offset).ok().and_then(|k| costs.get(k)) else {
                        return false;
                    };
                    *old
                };
                (cost < 0 && current == 1
                    || cost > 0 && (current <= level || self.ratings[i] > current))
                    && cost - old <= self.initial_picks
            }
            TraitChoice::Toggle(i) if i < 22 => {
                let i = usize::from(i);
                let original = self.baseline[10 + i - usize::from(i > 6)];
                !(4..=7).contains(&i)
                    && !(costs[31 + i] < 0 && original == 0 || costs[31 + i] > 0 && original == 1)
                    && costs[31 + i] <= self.initial_picks
            }
            _ => false,
        }
    }
    pub fn edit(&mut self, c: &ContentRegistry, choice: TraitChoice) -> Result<(), CommandError> {
        if !self.permitted(c, choice) {
            return Err(CommandError::Order(
                "This trait is fixed at its existing level",
            ));
        }
        let costs = &c.civilization.pick_costs;
        match choice {
            TraitChoice::Rating { group, level } => {
                let i = usize::from(group);
                let cost = costs[i * 3 + usize::from(level) - 1];
                if i == 1 && self.toggles[9] {
                    return Err(CommandError::LithovoreFarmer);
                }
                let next = if self.ratings[i] == level {
                    0
                } else {
                    if self.negatives + cost < -10 {
                        return Err(CommandError::Order(
                            "Negative traits are limited to ten picks",
                        ));
                    }
                    level
                };
                self.ratings[i] = if cost >= 0 {
                    next.max(self.baseline[i + 1] as u8)
                } else {
                    next
                };
            }
            TraitChoice::Toggle(i) => {
                let i = usize::from(i);
                if !self.toggles[i] && self.negatives + costs[31 + i].min(0) < -10 {
                    return Err(CommandError::Order(
                        "Negative traits are limited to ten picks",
                    ));
                }
                self.toggles[i] = !self.toggles[i] || costs[31 + i] < 0;
                if self.toggles[i] {
                    if let Some(other) = match i {
                        0 => Some(1),
                        1 => Some(0),
                        8 => Some(9),
                        9 => Some(8),
                        10 => Some(11),
                        11 => Some(10),
                        12 => Some(13),
                        13 => Some(12),
                        _ => None,
                    } {
                        self.toggles[other] = false;
                    }
                    if i == 9 {
                        self.ratings[1] = 0;
                    }
                }
            }
        }
        self.recalculate(c);
        Ok(())
    }
    pub(crate) fn finish(&self) -> Result<[i8; 31], CommandError> {
        if self.picks < 0 {
            return Err(CommandError::Order(
                "The trait choices exceed the available picks",
            ));
        }
        let mut levels = self.baseline;
        for (i, level) in self.ratings.iter().enumerate() {
            levels[1 + i] = *level as i8;
        }
        for i in 0..21 {
            levels[10 + i] = i8::from(self.toggles[i + usize::from(i > 5)]);
        }
        levels[15] = i8::from(self.toggles[5]) - i8::from(self.toggles[6]);
        Ok(levels)
    }
}
impl Empire {
    pub fn can_evolve(&self) -> bool {
        self.known_techs.contains("evolutionary_mutation") && self.evolved_traits.is_none()
    }
    pub fn race<'a>(&self, c: &'a ContentRegistry) -> Cow<'a, Race> {
        let stock = &c.races[&self.race_id];
        if let Some(draft) = &self.custom_race {
            let base = draft.race(c);
            return Cow::Owned(match self.evolved_traits {
                Some(t) => base.with_traits(c, t),
                None => base,
            });
        }
        match self.evolved_traits {
            Some(t) => Cow::Owned(stock.with_traits(c, t)),
            None => Cow::Borrowed(stock),
        }
    }
}
impl Race {
    pub fn rating(&self, c: &ContentRegistry, slot: usize) -> i32 {
        self.trait_levels
            .get(slot)
            .and_then(|level| usize::try_from(*level).ok()?.checked_sub(1))
            .and_then(|i| c.civilization.trait_bonuses.get(slot)?.get(i))
            .copied()
            .map(i32::from)
            .unwrap_or(0)
    }
    pub(crate) fn with_traits(&self, c: &ContentRegistry, t: [i8; 31]) -> Self {
        let mut race = self.clone();
        let bonus = |i: usize| {
            if t[i] == 0 {
                0
            } else {
                i32::from(c.civilization.trait_bonuses[i][t[i] as usize - 1])
            }
        };
        race.trait_levels = t;
        race.growth_bonus_pct = bonus(1);
        race.food_bonus = bonus(2) / 2;
        race.production_bonus = bonus(3);
        race.research_bonus = bonus(4);
        race.income_bonus = bonus(5);
        race.government = match t[0] {
            0 => Government::Feudal,
            4 => Government::Democracy,
            6 => Government::Unification,
            _ => Government::Dictatorship,
        };
        race.large_home = t[14] == 1;
        race.rich_home = t[15] == 1;
        race.artifact_home = t[16] == 1;
        race.gravity = if t[10] == 1 {
            Gravity::Low
        } else if t[11] == 1 {
            Gravity::High
        } else {
            Gravity::Normal
        };
        race.aquatic = t[12] == 1;
        race.subterranean = t[13] == 1;
        race.diet = if t[17] == 1 {
            Diet::Cybernetic
        } else if t[18] == 1 {
            Diet::Lithovore
        } else {
            Diet::Organic
        };
        race.uncreative = t[21] == 1;
        race.creative = t[22] == 1;
        race.tolerant = t[23] == 1;
        race.fantastic_traders = t[24] == 1;
        race.warlord = t[30] == 1;
        race
    }
}
