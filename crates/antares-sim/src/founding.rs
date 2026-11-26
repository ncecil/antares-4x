//! Original custom selection uses 53 choices in the 57-entry RACESTUF cost table.
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceDraft {
    pub template: String,
    pub name: String,
    levels: [i8; 31],
}

impl RaceDraft {
    pub fn from_template(race: &Race) -> Self {
        Self {
            template: race.id.clone(),
            name: race.name.clone(),
            levels: race.trait_levels,
        }
    }
    pub fn clear(&mut self) {
        self.levels = [0; 31];
        self.levels[0] = 2;
    }
    // (player trait byte, selected level). Rich and Poor share a signed byte.
    fn field(slot: usize) -> Option<(usize, i8)> {
        match slot {
            0..27 => Some((1 + slot / 3, (1 + slot % 3) as i8)),
            27..31 => Some((0, (2 * (slot - 27)) as i8)),
            31..37 => Some((slot - 21, 1)),
            37 => Some((15, -1)),
            38..53 => Some((slot - 22, 1)),
            _ => None,
        }
    }
    pub fn selected(&self, slot: usize) -> bool {
        Self::field(slot).is_some_and(|(byte, level)| self.levels[byte] == level)
    }
    fn costs<'a>(&'a self, c: &'a ContentRegistry) -> impl Iterator<Item = i32> + 'a {
        c.civilization.pick_costs[..53]
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(slot, cost)| self.selected(slot).then_some(cost))
    }
    pub fn remaining(&self, c: &ContentRegistry) -> i32 {
        c.civilization.base_picks - self.costs(c).sum::<i32>()
    }
    pub fn edit(&mut self, c: &ContentRegistry, slot: usize) -> Result<(), CommandError> {
        let (byte, level) = Self::field(slot).ok_or(CommandError::Order("Unused race pick"))?;
        if byte == 2 && self.levels[18] == 1 {
            self.levels[2] = 0;
            return Err(CommandError::LithovoreFarmer);
        }
        if self.selected(slot) {
            if byte != 0 {
                self.levels[byte] = 0;
            }
            return Ok(());
        }
        let negatives = self.costs(c).filter(|n| *n < 0).sum::<i32>();
        let refused = negatives + c.civilization.pick_costs[slot] < -10;
        if !refused {
            self.levels[byte] = level;
        }
        // Toggle exclusions also run following the original negative-limit warning.
        match slot {
            31 => self.levels[11] = 0,
            32 => self.levels[10] = 0,
            37 if refused => self.levels[15] = 0,
            39 => self.levels[18] = 0,
            40 => {
                self.levels[17] = 0;
                self.levels[2] = 0;
            }
            41 => self.levels[20] = 0,
            42 => self.levels[19] = 0,
            43 => self.levels[22] = 0,
            44 => self.levels[21] = 0,
            _ => {}
        }
        if refused {
            Err(CommandError::Order(
                "Disadvantages are limited to ten picks",
            ))
        } else {
            Ok(())
        }
    }
    pub fn validate(&self, c: &ContentRegistry) -> Result<(), CommandError> {
        if !c.races.contains_key(&self.template) {
            return Err(missing("race template", &self.template));
        }
        if self.name.trim().is_empty() {
            return Err(CommandError::Order("Name your species"));
        }
        let t = self.levels;
        if !matches!(t[0], 0 | 2 | 4 | 6)
            || t[1..10].iter().any(|v| !(0..=3).contains(v))
            || t[10..]
                .iter()
                .enumerate()
                .any(|(i, v)| !matches!(v, 0 | 1) && !(i == 5 && *v == -1))
            || [(10, 11), (17, 18), (19, 20), (21, 22)]
                .iter()
                .any(|&(a, b)| t[a] * t[b] != 0)
            || t[18] != 0 && t[2] != 0
            || self.costs(c).filter(|n| *n < 0).sum::<i32>() < -10
        {
            return Err(CommandError::Order("Illegal combination of racial traits"));
        }
        if self.remaining(c) < 0 {
            return Err(CommandError::Order(
                "Refund picks before accepting the race",
            ));
        }
        Ok(())
    }
    pub(crate) fn race(&self, c: &ContentRegistry) -> Race {
        let mut race = c.races[&self.template].with_traits(c, self.levels);
        race.name = self.name.trim().to_owned();
        race
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GalaxyAge {
    Young,
    #[default]
    Average,
    Old,
    /// Uniform stellar classes used by pre-M8 seeded campaign routes.
    Legacy,
}

impl GalaxyAge {
    pub(crate) fn legacy() -> Self {
        Self::Legacy
    }
}

#[derive(Debug, Default, Clone)]
pub struct Founding {
    pub age: GalaxyAge,
    pub initiative: bool,
    pub custom: Option<RaceDraft>,
    pub ruler: String,
    pub home: String,
    pub banner: Option<[u8; 3]>,
}

impl Founding {
    /// Replays published campaign scenarios whose orders refer to historical star IDs.
    pub fn historical() -> Self {
        Self {
            age: GalaxyAge::Legacy,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_pick_slots_and_original_editor_refusals() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut draft = RaceDraft::from_template(&c.races["human"]);
        for slot in 0..57 {
            draft.clear();
            let result = draft.edit(&c, slot);
            if slot >= 53 {
                assert!(result.is_err());
                continue;
            }
            result.unwrap();
            assert!(draft.selected(slot));
            assert_eq!(draft.remaining(&c), 10 - c.pick_cost(slot).unwrap());
        }
        draft.clear();
        draft.edit(&c, 4).unwrap();
        draft.edit(&c, 40).unwrap();
        assert!(!draft.selected(4));
        assert!(draft.edit(&c, 4).is_err());
        draft.edit(&c, 39).unwrap();
        assert!(!draft.selected(40));
        draft.edit(&c, 44).unwrap();
        assert!(draft.validate(&c).is_err());
        draft.edit(&c, 43).unwrap();
        assert!(!draft.selected(44));
        draft.clear();
        draft.edit(&c, 31).unwrap();
        draft.edit(&c, 27).unwrap();
        draft.edit(&c, 42).unwrap();
        assert!(draft.edit(&c, 41).is_err());
        assert!(!draft.selected(42));
        assert!(!draft.selected(41));
    }

    #[test]
    fn founded_people_keep_their_colony_research_and_score_after_reload() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut d = RaceDraft::from_template(&c.races["human"]);
        d.clear();
        d.name = "Wayfarers".into();
        for slot in [7, 10, 43] {
            d.edit(&c, slot).unwrap();
        }
        let start = |custom, age, mode, size: &str, count| {
            GameState::found_empire(
                &c,
                GalaxyConfig {
                    seed: 1578,
                    size_id: size.into(),
                    empire_count: count,
                    player_race_id: "human".into(),
                },
                Civilization::Average,
                mode,
                Difficulty::Easy,
                CampaignOptions::default(),
                &Founding {
                    age,
                    custom,
                    ruler: "Ada".into(),
                    home: "Lantern".into(),
                    banner: Some([194, 155, 84]),
                    initiative: mode == ShipRules::Tactical,
                },
            )
            .unwrap()
        };
        let mut custom = start(
            Some(d.clone()),
            GalaxyAge::Old,
            ShipRules::Tactical,
            "small",
            4,
        );
        let stock = start(None, GalaxyAge::Old, ShipRules::Tactical, "small", 4);
        let a = custom.player_empire;
        let signature = |g: &GameState| {
            let y = g.colony_yields(&c, ColonyId(0)).unwrap();
            let offers = c
                .techs
                .values()
                .filter(|t| g.empires[&a].can_research(&c, t))
                .map(|t| t.id.clone())
                .collect::<Vec<_>>();
            (y.gross_production, y.research, offers)
        };
        let (pp, rp, offers) = signature(&custom);
        let (sp, sr, stock_offers) = signature(&stock);
        println!(
            "seed 1578 stock {sp} PP, {sr} RP, {} offers; custom {pp} PP, {rp} RP, {} offers. Stock-only: {:?}",
            stock_offers.len(),
            offers.len(),
            stock_offers
                .iter()
                .filter(|id| !offers.contains(id))
                .collect::<Vec<_>>()
        );
        assert_eq!((sp, sr, stock_offers.len()), (6, 9, 19));
        assert_eq!((pp, rp, offers.len()), (8, 8, 8));
        assert!(offers.len() < stock_offers.len());
        assert_eq!(custom.game_score(&c, a).modifier, 180);
        assert!(custom.ship_initiative());
        assert_eq!(custom.empires[&a].race(&c).name, "Wayfarers");
        let mut loaded = GameState::load_from_json(&custom.save_to_json().unwrap()).unwrap();
        d.clear();
        d.name = "Another species".into();
        let other = start(Some(d), GalaxyAge::Young, ShipRules::Strategic, "huge", 15);
        assert_eq!(other.stars.len(), 120);
        assert!(!other.ship_initiative());
        for g in [&mut loaded, &mut custom] {
            for _ in 0..4 {
                g.apply_command(&c, a, PlayerCommand::EndTurn).unwrap();
            }
        }
        assert_eq!(custom, loaded);
        assert_eq!(signature(&custom), signature(&loaded));
        assert_eq!(loaded.empires[&a].ruler(), "Ada");
        assert_eq!(loaded.empires[&a].name, "Wayfarers");
        let young = start(None, GalaxyAge::Young, ShipRules::Tactical, "small", 4);
        assert_ne!(
            stock.stars.values().map(|s| s.class).collect::<Vec<_>>(),
            young.stars.values().map(|s| s.class).collect::<Vec<_>>()
        );
        assert_ne!(
            stock
                .planets
                .values()
                .map(|p| p.climate)
                .collect::<Vec<_>>(),
            young
                .planets
                .values()
                .map(|p| p.climate)
                .collect::<Vec<_>>()
        );
    }
}
