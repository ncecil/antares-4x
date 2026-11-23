//! Advanced setup uses the technology valuation and affordability of the startup selector.
use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Preferences {
    pub(crate) personality: u8,
    pub(crate) objective: usize,
    pub(crate) combat: usize,
    theme: usize,
}

fn draw<const N: usize>(rng: &mut SimRng, mut weights: [usize; N]) -> usize {
    while weights.iter().sum::<usize>() > 1000 {
        for w in &mut weights {
            *w /= 2;
        }
    }
    let mut n = rng.index(weights.iter().sum());
    weights
        .iter()
        .position(|w| {
            if n < *w {
                true
            } else {
                n -= w;
                false
            }
        })
        .unwrap()
}
impl Preferences {
    fn new(r: &Race, rng: &mut SimRng, human: bool) -> Self {
        let mut objective = [1, 2, 1, 2, 2, 1];
        let mut combat = [2, 1, 2, 1];
        let mut theme = [2, 2, 1, 2, 1, 2, 3];
        let personality = r.personalities[rng.index(10)];
        for (group, amount) in [
            (r.growth_bonus_pct, 0),
            (r.food_bonus, 1),
            (r.production_bonus, 2),
            (r.research_bonus, 3),
        ] {
            match amount {
                0 => {
                    let weight = match group {
                        50 => 10,
                        100 => 100,
                        _ => 0,
                    };
                    objective[5] += weight;
                    objective[2] += weight;
                }
                1 | 2 => {
                    let weight = match (amount, group) {
                        (_, 1) => 3,
                        (1, 2) => 100,
                        (2, 2) => 10,
                        _ => 0,
                    };
                    for k in [3, 4, 5] {
                        objective[k] += weight;
                    }
                }
                _ => {
                    let (ind, sci) = match group {
                        1 => (3, 10),
                        2 => (10, 100),
                        _ => (0, 0),
                    };
                    objective[4] += ind;
                    objective[3] += sci;
                }
            }
        }
        let traits = &r.trait_levels;
        for (value, low, high, a, b, c) in [
            (traits[6], 10, 100, 1, 3, 1),
            (traits[7], 10, 100, 1, 4, 0),
            (traits[8], 10, 100, 2, 1, 3),
        ] {
            let bonus = match value {
                2 => low,
                3 => high,
                _ => 0,
            };
            objective[a] += bonus;
            theme[b] += match b {
                3 | 1 => bonus * 10,
                _ => {
                    if bonus == 10 {
                        3
                    } else {
                        bonus / 10
                    }
                }
            };
            if c < 3 {
                combat[c] += if c == 0 { bonus * 10 } else { bonus };
            }
        }
        objective[0] += match traits[9] {
            2 => 3,
            3 => 10,
            _ => 0,
        };
        if r.gravity == Gravity::Low {
            objective[4] += 10;
            objective[5] += 3;
            objective[3] += 3;
        }
        if r.gravity == Gravity::High {
            objective[2] += 10;
            theme[1] += 1000;
        }
        if r.aquatic {
            objective[4] += 3;
            objective[5] += 3;
            objective[3] += 3;
        }
        if r.subterranean {
            objective[4] += 10;
            objective[5] += 3;
            objective[3] += 3;
        }
        if r.large_home {
            objective[4] += 3;
            objective[5] += 10;
        }
        if r.rich_home {
            objective[4] += 10;
        }
        if r.diet == Diet::Cybernetic {
            objective[4] += 3;
            theme[5] += 1000;
            combat[0] += 10;
        }
        if r.diet == Diet::Lithovore {
            objective[4] += 3;
            objective[2] += 10;
            objective[3] += 3;
        }
        if traits[20] == 1 {
            objective[0] += 100;
        }
        if r.creative {
            objective[3] += 1000;
        }
        if r.tolerant {
            objective[4] += 100;
        }
        if r.fantastic_traders {
            objective[0] += 100;
        }
        if traits[28] == 1 {
            objective[1] += 100;
        }
        if r.warlord {
            objective[2] += 10;
        }
        if traits[29] == 1 {
            objective[2] += 10;
            objective[1] += 13;
            theme[3] += 100;
        }
        if personality == 0 {
            theme[2] += 3;
        }
        let controller = draw(rng, objective);
        Self {
            personality,
            objective: if human { 1 } else { controller },
            combat: draw(rng, combat),
            theme: draw(rng, theme),
        }
    }
    pub(crate) fn weight(&self, r: &Race, t: &Tech, base: u32) -> u32 {
        let cat = t.category;
        let mut w = match (self.combat, cat) {
            (0, 25..=27) | (1, 19 | 30) | (2, 21 | 24 | 29) | (3, 38) => 100,
            (1, 26) | (3, 36) => 50,
            (1, 25) => 20,
            _ => base,
        };
        w = match (self.theme, cat) {
            (0, 18 | 23) | (2, 18) | (1, 32) => 50,
            (1, 15 | 16) | (3, 26) => 20,
            (1, 35) | (2, 20) | (3, 28) | (4, 37) | (5, 31 | 32) | (6, 33 | 34) => 100,
            _ => w,
        };
        w = match (self.objective, cat) {
            (0, 3 | 11 | 12) | (1, 17 | 33) | (2, 9 | 10) | (3, 2) | (4, 1 | 4) | (5, 0 | 4) => 100,
            (2, 39) => 50,
            _ => w,
        };
        w = match cat {
            0 => match r.diet {
                Diet::Lithovore => 1,
                Diet::Cybernetic => 20,
                _ if r.food_bonus < 0 => 100,
                _ if r.food_bonus > 0 => 10,
                _ => w,
            },
            1 if r.production_bonus < 0 => 100,
            2 if r.research_bonus != 0 => 100,
            3 if r.income_bonus < 0 => 100,
            3 if r.income_bonus > 0 => 20,
            4 if r.tolerant => 1,
            4 if r.production_bonus > 0 => 100,
            6 if r.growth_bonus_pct < 0 => 100,
            6 if r.growth_bonus_pct > 0 => 5,
            6 if r.subterranean => 20,
            12 if r.trait_levels[9] != 0 || r.government == Government::Democracy => 50,
            16 if r.trait_levels[8] == 1 => 20,
            18 if r.trait_levels[6] == 1 => 50,
            25 if r.trait_levels[7] == 1 => 100,
            27 if r.trait_levels[7] > 1 => 100,
            28 if r.trait_levels[6] > 1 => 100,
            37 if r.trait_levels[28] == 1 => 1,
            40 if r.government == Government::Unification => 1,
            _ => w,
        };
        match t.application {
            Some(5) if r.trait_levels[25] == 1 => 1,
            Some(131) if r.gravity == Gravity::High => 1,
            Some(131) if r.gravity == Gravity::Low => 50,
            _ => w,
        }
    }
}

impl GameState {
    pub(crate) fn advanced_research(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<(), CommandError> {
        let r = &*self.empires[&owner].race(c);
        let prefs = Preferences::new(r, &mut self.rng, self.empires[&owner].is_human);
        if !self.empires[&owner].is_human {
            self.empires.get_mut(&owner).unwrap().government_plan = Some(prefs);
        }
        for _ in 0..19 {
            let tech =
                self.choose_application(c, owner, prefs, None)?
                    .ok_or(CommandError::Order(
                        "Advanced civilization has exhausted the research tree",
                    ))?;
            self.empires
                .get_mut(&owner)
                .unwrap()
                .grant_selected(c, tech);
        }
        Ok(())
    }

    pub(crate) fn initialize_governments(
        &mut self,
        c: &ContentRegistry,
    ) -> Result<(), CommandError> {
        for e in self
            .empires
            .values_mut()
            .filter(|e| !e.is_human && e.government_plan.is_none())
        {
            let race = c
                .races
                .get(&e.race_id)
                .ok_or_else(|| missing("race", &e.race_id))?;
            e.government_plan = Some(Preferences::new(
                race,
                &mut SimRng::new(e.research_seed),
                false,
            ));
        }
        Ok(())
    }

    pub(crate) fn choose_application(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        prefs: Preferences,
        player_zero_output: Option<i32>,
    ) -> Result<Option<String>, CommandError> {
        let r = &*self.empires[&owner].race(c);
        let rank = |t: &Tech| c.research_field(&t.id).map_or(0, |f| f.rank);
        let mut techs: Vec<_> = c
            .techs
            .values()
            .filter(|t| {
                t.application.is_some_and(|a| (1..204).contains(&a))
                    || t.application.is_none() && t.source == ApplicationSource::Research
            })
            .collect();
        techs.sort_by_key(|t| t.application);
        {
            let e = &self.empires[&owner];
            let mut known = [0; 50];
            let mut rivals = [0; 50];
            let mut own_early = [0; 50];
            for t in &techs {
                let cat = t.category as usize;
                if e.known_techs.contains(&t.id) {
                    known[cat] = rank(t);
                    if t.application.is_some_and(|a| a < 75) {
                        own_early[cat] = own_early[cat].max(rank(t));
                    }
                }
                if t.application.is_some_and(|a| a < 75)
                    && self
                        .empires
                        .values()
                        .any(|rival| rival.id != owner && rival.known_techs.contains(&t.id))
                {
                    rivals[cat] = rivals[cat].max(rank(t));
                }
            }
            let mut candidates = Vec::new();
            for t in &techs {
                if !e.can_research(c, t) || t.application == Some(52) {
                    continue;
                }
                let Some(f) = c.research_field(&t.id) else {
                    continue;
                };
                let cat = usize::from(t.category);
                let rank = f.rank.min(c.civilization.level_values.len() - 1);
                let level = c.civilization.level_values[rank];
                let mut v = u64::from(prefs.weight(r, t, c.civilization.category_weights[cat]))
                    * u64::from(level);
                if c.civilization.category_additive[cat] == 0 {
                    v = if rank >= known[cat] + 3 {
                        v * (rank - known[cat]) as u64 / 3
                    } else if matches!(cat, 14 | 16 | 18 | 24 | 25 | 32 | 39) {
                        0
                    } else {
                        v * 2 / (known[cat] + 3 - rank) as u64
                    };
                }
                let boost = |v: u64, category: usize| {
                    v * (rivals[category] as i64 - i64::from(level)).max(1) as u64
                };
                match cat {
                    25 => v = boost(v, 18),
                    18 => v = boost(v, 25),
                    19 | 10 | 12 => v = boost(v, cat),
                    15 => v = boost(v, 15),
                    _ => (),
                }
                if cat == 8 && own_early[15] + own_early[16] < 2 * rivals[15] {
                    v *= 2;
                }
                if prefs.combat == 2 && cat == 24 {
                    v = boost(v, 28);
                }
                if matches!((prefs.combat, cat), (0, 26) | (1, 19 | 26) | (2, 21)) {
                    v = boost(v, 33);
                }
                if cat == 18 {
                    v *= 2;
                }
                if v == 0
                    && f.members
                        .iter()
                        .all(|m| m == &t.id || e.known_techs.contains(m))
                {
                    v = u64::from(level) * 10;
                }
                if player_zero_output.is_some()
                    && c.fields.values().any(|field| {
                        gray_field(field.original)
                            && !e
                                .research_fields
                                .as_ref()
                                .is_some_and(|set| set.contains(&field.id))
                    })
                {
                    if gray_field(f.original) {
                        candidates.push((*t, v + 1));
                    }
                    continue;
                }
                if matches!(f.original, 4 | 73) {
                    v *= 2;
                }
                if t.application == Some(114) {
                    v *= 2;
                }
                if t.application == Some(51) {
                    v *= 5;
                }
                candidates.push((*t, v.max(1)));
            }
            if candidates.is_empty() {
                let hyper: Vec<_> = c
                    .techs
                    .values()
                    .filter(|t| t.application.is_some_and(|a| a >= 204) && e.can_research(c, t))
                    .collect();
                return Ok(if hyper.is_empty() {
                    None
                } else {
                    Some(hyper[self.rng.index(hyper.len())].id.clone())
                });
            }
            let divisor = player_zero_output.unwrap_or(1);
            let turns = |t: &Tech| affordability_turns(e.research_cost(c, t), divisor);
            let cheapest = candidates.iter().map(|(t, _)| turns(t)).min().unwrap();
            let mut horizon = 15u32;
            while horizon < cheapest {
                horizon = (u64::from(horizon) * 3 / 2).min(u64::from(u32::MAX)) as u32;
            }
            let mut weights: Vec<_> = candidates
                .into_iter()
                .filter(|(t, _)| turns(t) <= horizon)
                .map(|(t, v)| (t, v * u64::from(horizon) / u64::from(turns(t))))
                .collect();
            let best = weights.iter().map(|(_, v)| *v).max().unwrap();
            weights.retain(|(_, v)| {
                player_zero_output.is_some() && self.difficulty == Difficulty::Tutor
                    || match prefs.objective {
                        0 | 5 => v * 2 >= best,
                        1 | 2 => v * 6 >= best,
                        _ => v * 5 >= best * 4,
                    }
            });
            let total = weights.iter().map(|(_, v)| v).sum::<u64>();
            let mut choice = ((u128::from(self.rng.next_u64()) * u128::from(total)) >> 64) as u64;
            let tech = weights
                .into_iter()
                .find(|(_, v)| {
                    if choice < *v {
                        true
                    } else {
                        choice -= v;
                        false
                    }
                })
                .unwrap()
                .0;
            Ok(Some(tech.id.clone()))
        }
    }
}

fn gray_field(index: u16) -> bool {
    matches!(index, 22 | 23 | 28 | 29 | 55 | 57)
}

fn affordability_turns(cost: i32, output: i32) -> u32 {
    let divisor = i32::from(output as i16);
    (cost as u32 / if divisor == 0 { 1 } else { divisor as u32 }).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affordability_uses_player_zero_even_for_a_more_productive_rival() {
        // Original FD335: with a 15-turn horizon and an AI producing 20 RP,
        // player zero at 4 admits cost 60 and excludes cost 80. At 8 both fit.
        assert_eq!([60, 80].map(|cost| affordability_turns(cost, 4)), [15, 20]);
        assert_eq!([60, 80].map(|cost| affordability_turns(cost, 8)), [7, 10]);
        assert_eq!(affordability_turns(80, 0), 80);
        assert_eq!(affordability_turns(80, -1), 1);
    }
}
