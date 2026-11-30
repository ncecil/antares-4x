use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreatyAccount {
    pub current: i32,
    pub target: i32,
}

impl GameState {
    fn treaty_population(&self, owner: EmpireId, research: bool) -> i32 {
        self.colonies
            .values()
            .filter(|c| c.owner == owner)
            .flat_map(|c| &c.residents)
            .filter(|p| {
                matches!(p.species, Species::Stock(_))
                    || research && p.species == Species::Android && p.job == Job::Scientist
            })
            .count()
            .min(i32::MAX as usize) as i32
    }
    fn treaty_base(&self, a: EmpireId, b: EmpireId, research: bool) -> i32 {
        let base = self
            .treaty_population(a, research)
            .min(self.treaty_population(b, research))
            / 2;
        if !research
            && self
                .galaxy_events
                .active
                .get("pirate_activity")
                .is_some_and(|e| {
                    self.colonies.values().any(|col| {
                        (col.owner == a || col.owner == b) && Some(col.star_id) == e.star
                    })
                })
        {
            base / 2
        } else {
            base
        }
    }
    fn treaty_goal(&self, c: &ContentRegistry, owner: EmpireId, base: i32, research: bool) -> i32 {
        let e = &self.empires[&owner];
        let race = e.race(c);
        let pct = match race.government {
            Government::Democracy if e.known_techs.contains("federation") => 175,
            Government::Democracy => 150,
            Government::Feudal if research && e.known_techs.contains("confederation") => 75,
            Government::Feudal if research => 50,
            _ => 100,
        } + if !research && race.fantastic_traders {
            50
        } else {
            0
        };
        let pct = pct
            + if research {
                0
            } else {
                i64::from(self.empire_skill(c, owner, 18, false))
            };
        (i64::from(base) * pct / 100).min(i64::from(i32::MAX)) as i32
    }
    pub(crate) fn open_accounts(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        b: EmpireId,
        research: bool,
    ) {
        let base = self.treaty_base(a, b, research);
        for (owner, other) in [(a, b), (b, a)] {
            let account = Some(TreatyAccount {
                current: -base,
                target: self.treaty_goal(c, owner, base, research),
            });
            let duration = c.civilization.peace_duration[self.persona(owner)];
            let r = self.foreign_office(owner, other);
            r.ceasefire = r.ceasefire.saturating_add(duration);
            if research {
                r.research = account;
            } else {
                r.trade = account;
            }
        }
    }
    pub(crate) fn clear_accounts(&mut self, a: EmpireId, b: EmpireId) {
        for (owner, other) in [(a, b), (b, a)] {
            let r = self.foreign_office(owner, other);
            r.trade = None;
            r.research = None;
            r.tribute = 0;
        }
    }
    pub(crate) fn advance_accounts(&mut self, c: &ContentRegistry) {
        let ids: Vec<_> = self.empires.keys().copied().collect();
        for &a in &ids {
            for &b in &ids {
                let Some(r) = self.relationship(a, b) else {
                    continue;
                };
                if self.empires[&a].eliminated || self.empires[&b].eliminated {
                    self.clear_accounts(a, b);
                    continue;
                }
                for (research, stored) in [(false, r.trade), (true, r.research)] {
                    let Some(old) = stored else { continue };
                    let base = self.treaty_base(a, b, research);
                    let target = self.treaty_goal(c, a, base, research);
                    let extra = i32::from(
                        old.current < target
                            && target % 5 != 0
                            && (self.rng.index(5) as i32) < target % 5,
                    );
                    let current = old
                        .current
                        .saturating_add(target / 5)
                        .saturating_add(extra)
                        .min(target);
                    let r = self.foreign_office(a, b);
                    let account = Some(TreatyAccount { current, target });
                    if research {
                        r.research = account;
                    } else {
                        r.trade = account;
                    }
                }
            }
        }
    }
    pub(crate) fn account_totals(&self, owner: EmpireId) -> Result<(i32, i32), CommandError> {
        let mut bc = 0i64;
        let mut rp = 0i64;
        for e in self.empires.values().filter(|e| !e.eliminated) {
            if let Some(r) = self.relationship(owner, e.id) {
                bc += i64::from(r.trade.map_or(0, |a| a.current));
                let output = r.research.map_or(0, |a| a.current);
                bc += i64::from(output.min(0));
                rp += i64::from(output.max(0));
            }
        }
        Ok((
            i32::try_from(bc).map_err(|_| CommandError::LimitReached)?,
            i32::try_from(rp).map_err(|_| CommandError::LimitReached)?,
        ))
    }
    fn tribute_payment(
        &self,
        c: &ContentRegistry,
        from: EmpireId,
        rate: u8,
    ) -> Result<i64, CommandError> {
        if rate == 0 {
            return Ok(0);
        }
        let forecast = self.forecast(c, from)?;
        let gross: i64 = forecast
            .colonies
            .values()
            .map(|y| i64::from(y.gross_income))
            .sum();
        let surplus: i64 = forecast
            .colonies
            .iter()
            .filter(|(id, _)| !self.colonies[id].blockaded)
            .map(|(_, y)| i64::from(y.local_net))
            .sum();
        let food = surplus.max(0)
            / if self.empires[&from].race(c).fantastic_traders {
                1
            } else {
                2
            };
        Ok((gross + food + i64::from(self.account_totals(from)?.0)).max(0) * i64::from(rate) / 20)
    }
    pub(crate) fn tribute_net(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
    ) -> Result<i32, CommandError> {
        let mut net = 0;
        for b in self
            .empires
            .values()
            .filter(|e| e.id != a && !e.eliminated)
            .map(|e| e.id)
        {
            net += self.tribute_payment(c, b, self.relationship(b, a).map_or(0, |r| r.tribute))?;
            net -= self.tribute_payment(c, a, self.relationship(a, b).map_or(0, |r| r.tribute))?;
        }
        i32::try_from(net).map_err(|_| CommandError::LimitReached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(c: &ContentRegistry) -> GameState {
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
    fn directional_costs_income_tribute_and_recovery() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b, w] = [0, 1, 2].map(EmpireId);
        g.empires.get_mut(&b).unwrap().race_id = "bulrathi".into();
        for (owner, size) in [(a, 20), (b, 32)] {
            let mut assigned = false;
            for col in g.colonies.values_mut().filter(|col| col.owner == owner) {
                if assigned {
                    col.residents.clear();
                } else {
                    let resident = col.residents[0].clone();
                    col.residents = vec![resident; size];
                    assigned = true;
                }
            }
            g.empires
                .get_mut(&owner)
                .unwrap()
                .known_techs
                .remove("federation");
        }
        g.open_accounts(&c, a, b, false);
        assert_eq!(
            g.relationship(a, b).unwrap().trade,
            Some(TreatyAccount {
                current: -10,
                target: 15
            })
        );
        assert_eq!(
            g.relationship(b, a).unwrap().trade,
            Some(TreatyAccount {
                current: -10,
                target: 10
            })
        );
        g.advance_accounts(&c);
        assert_eq!(g.account_totals(a).unwrap(), (-7, 0));
        assert_eq!(g.account_totals(b).unwrap(), (-8, 0));
        g.open_accounts(&c, a, b, true);
        assert_eq!(g.account_totals(a).unwrap(), (-17, 0));
        for _ in 0..12 {
            g.advance_accounts(&c);
        }
        assert_eq!(g.account_totals(a).unwrap(), (15, 15));
        assert_eq!(g.account_totals(b).unwrap(), (10, 10));
        g.foreign_office(b, a).tribute = 2;
        let paid = g.tribute_net(&c, b).unwrap();
        assert!(paid < 0);
        assert_eq!(g.tribute_net(&c, a).unwrap(), -paid);
        g.clear_accounts(a, b);
        assert_eq!(g.account_totals(a).unwrap(), (0, 0));
        assert_eq!(g.tribute_net(&c, a).unwrap(), 0);
        g.open_accounts(&c, b, w, false);
        assert!(g.relationship(w, b).unwrap().trade.is_some());
        g.open_accounts(&c, a, b, false);
        assert_eq!(g.account_totals(a).unwrap(), (-10, 0));
    }
    #[test]
    fn refusal_preserves_pact() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b] = [0, 1].map(EmpireId);
        let other = g.empires.get_mut(&b).unwrap();
        other.race_id = "sakkra".into();
        for (x, y) in [(a, b), (b, a)] {
            g.foreign_office(x, y).pact = Pact::NonAggression;
        }
        g.foreign_office(b, a).disposition = -100;
        g.foreign_office(b, a).willingness = -90;
        g.apply_command(
            &c,
            a,
            PlayerCommand::Negotiate {
                other: b,
                terms: Terms::Trade,
            },
        )
        .unwrap();
        assert_eq!(g.relationship(a, b).unwrap().pact, Pact::NonAggression);
        assert!(g.relationship(a, b).unwrap().trade.is_none());
    }

    #[test]
    fn cession_preserves_residents_and_facilities_and_an_expired_exchange_is_atomic() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b] = [0, 1].map(EmpireId);
        let planet = g
            .planets
            .values()
            .find(|p| {
                p.body == Body::Planet
                    && p.colony_id.is_none()
                    && g.colonies
                        .values()
                        .any(|col| col.owner == b && col.star_id == p.star_id)
            })
            .unwrap()
            .id;
        let id = g.found_colony(&c, a, planet).unwrap();
        let star = g.colonies[&id].star_id;
        g.colonies
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert("research_lab".into());
        let people = g.colonies[&id].residents.len();
        g.apply_command(
            &c,
            a,
            PlayerCommand::OfferDeal {
                other: b,
                deal: Deal::GiveSystem(star),
            },
        )
        .unwrap();
        assert_eq!(g.colonies[&id].owner, a);
        g.execute_concessions(&c, &mut vec![]).unwrap();
        assert_eq!(g.colonies[&id].owner, b);
        assert_eq!(g.colonies[&id].residents.len(), people);
        assert!(g.colonies[&id].buildings.contains("research_lab"));
        assert!(
            g.colonies[&id]
                .residents
                .iter()
                .all(|p| p.allegiance == b && !p.conquered)
        );
        let d = g
            .deal_choices(&c, b, a)
            .into_iter()
            .find(|d| matches!(d, Deal::Exchange { .. }))
            .unwrap();
        let Deal::Exchange { ref give, .. } = d else {
            unreachable!()
        };
        let key = give.clone();
        g.apply_command(&c, b, PlayerCommand::OfferDeal { other: a, deal: d })
            .unwrap();
        let offer = g.incoming_deals(a).next().unwrap().id;
        g.grant_application(&c, a, &key).unwrap();
        let snapshot = g.clone();
        assert!(
            g.apply_command(
                &c,
                a,
                PlayerCommand::Answer {
                    offer,
                    accept: true
                }
            )
            .is_err()
        );
        assert_eq!(g, snapshot);
        g.apply_command(
            &c,
            a,
            PlayerCommand::Answer {
                offer,
                accept: false,
            },
        )
        .unwrap();
        assert!(g.incoming_deals(a).next().is_none());
    }
    #[test]
    fn surrender_transfers_assets_eligible_technology_and_the_latest_surveys() {
        let c = ContentRegistry::vanilla().unwrap();
        let mut g = setup(&c);
        let [a, b] = [0, 1].map(EmpireId);
        for tech in ["heavy_fighter_bays", "class_v_shield", "heavy_armor"] {
            g.empires
                .get_mut(&a)
                .unwrap()
                .known_techs
                .insert(tech.into());
            g.empires.get_mut(&b).unwrap().known_techs.remove(tech);
        }
        // Heavy Armor is tactical-only. This recipient uses strategic ship rules.
        let remote = g
            .stars
            .values()
            .find(|star| {
                !star.planets.is_empty() && !g.observes_system(a, star.id) && !g.charted(b, star.id)
            })
            .unwrap()
            .id;
        let planet = g.stars[&remote].planets[0];
        g.empires.get_mut(&a).unwrap().explored_stars.insert(remote);
        g.record_system_survey(a, remote);
        let snapshot = g.empires[&a].surveys[&planet].clone();
        let overlap = g.empires[&b]
            .surveys
            .iter()
            .next()
            .map(|(id, survey)| (*id, survey.clone()))
            .unwrap();
        let mut old = overlap.1.clone();
        old.turn -= 1;
        g.empires
            .get_mut(&a)
            .unwrap()
            .surveys
            .insert(overlap.0, old);
        let cmd = PlayerCommand::OfferDeal {
            other: b,
            deal: Deal::Surrender,
        };
        g.apply_command(&c, a, cmd.clone()).unwrap();
        assert!(g.apply_command(&c, a, cmd).is_err());
        let ids: Vec<_> = g
            .ships
            .values()
            .filter(|s| s.owner == a)
            .map(|s| s.id)
            .collect();
        let colonies: Vec<_> = g
            .colonies
            .values()
            .filter(|col| col.owner == a)
            .map(|col| col.id)
            .collect();
        let cash = g.empires[&a].treasury + g.empires[&b].treasury;
        let mut reload = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for state in [&mut g, &mut reload] {
            state.execute_concessions(&c, &mut vec![]).unwrap();
            assert_eq!(state.empires[&b].treasury, cash);
            let recipient = &state.empires[&b];
            assert!(recipient.known_techs.contains("heavy_fighter_bays"));
            assert!(recipient.known_techs.contains("class_v_shield"));
            assert!(!recipient.known_techs.contains("heavy_armor"));
            assert!(recipient.explored_stars.contains(&remote));
            assert_eq!(recipient.surveys[&planet], snapshot);
            assert_eq!(recipient.surveys[&overlap.0], overlap.1);
            assert!(state.empires[&a].eliminated);
        }
        assert_eq!(g, reload);
        assert!(colonies.iter().all(|id| g.colonies[id].owner == b));
        assert!(
            ids.iter()
                .all(|id| g.ships[id].owner == b && g.ships[id].builder == Some(a))
        );
        GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    }
}
