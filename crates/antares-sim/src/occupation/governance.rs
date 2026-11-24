use super::*;

impl GameState {
    pub(super) fn acquire_spoils(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        old: EmpireId,
        new: EmpireId,
    ) -> Result<Vec<String>, CommandError> {
        let col = &self.colonies[&id];
        let pop = col.population();
        let mut facilities: Vec<_> = col
            .buildings
            .iter()
            .filter_map(|b| c.buildings.get(b))
            .collect();
        facilities.sort_by_key(|b| std::cmp::Reverse(b.original_product));
        let allowed = |tech: &Tech, e: &Empire| {
            !e.known_techs.contains(&tech.id)
                && tech.source == ApplicationSource::Research
                && (e.ship_rules == ShipRules::Tactical || !tech.tactical_only)
                && !c
                    .research_field(&tech.id)
                    .is_some_and(|f| f.kind == FieldKind::Repeatable)
        };
        let mut gains = vec![];
        for tech in facilities
            .into_iter()
            .filter_map(|b| b.requires_tech.as_ref())
            .filter_map(|id| c.techs.get(id))
        {
            if gains.len() == 4 {
                break;
            }
            if allowed(tech, &self.empires[&new]) && self.rng.index(1000) < 125 / (1 + gains.len())
            {
                self.empires.get_mut(&new).unwrap().grant_outside(c, tech);
                gains.push(tech.id.clone());
            }
        }
        let mut eligible: Vec<_> = self.empires[&old]
            .known_techs
            .iter()
            .filter_map(|key| c.techs.get(key))
            .filter(|t| allowed(t, &self.empires[&new]))
            .collect();
        eligible.sort_by_key(|t| t.application);
        for _ in 0..pop {
            if gains.len() == 4 {
                break;
            }
            if self.rng.index(1000) < 65 / (1 + gains.len()) {
                if eligible.is_empty() {
                    break;
                }
                let tech = eligible.remove(self.rng.index(eligible.len()));
                self.empires.get_mut(&new).unwrap().grant_outside(c, tech);
                gains.push(tech.id.clone());
            }
        }
        if !gains.is_empty() {
            self.refresh_equipment(c, new)?;
        }
        Ok(gains)
    }
    pub(super) fn transfer_colony(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        new: EmpireId,
    ) -> Result<(), CommandError> {
        let old = self.colonies[&id].owner;
        *self.council.captives.entry(new).or_default() += self.colonies[&id].residents.len() as u64;
        self.redirect_settlers(id, old);
        let race = self.empires[&new].race(c);
        let (telepathic, unification) = (
            race.trait_levels[25] == 1,
            race.government == Government::Unification,
        );
        let col = self.colonies.get_mut(&id).unwrap();
        col.owner = new;
        col.relocation = None;
        col.build_queue.clear();
        col.auto_build = false;
        col.repeat = false;
        col.paid_work = 0;
        col.production_stored = 0;
        col.occupation = Default::default();
        col.blockaded = false;
        col.buildings
            .retain(|key| !matches!(c.buildings[key].original_product, Some(1 | 2 | 9 | 22)));
        if unification {
            for key in ["holo_simulator", "pleasure_dome"] {
                if col.buildings.remove(key) {
                    self.empires.get_mut(&new).unwrap().treasury += c.buildings[key].cost / 2;
                }
            }
        }
        for r in &mut col.residents {
            let origin = *r.origin.get_or_insert(r.allegiance);
            r.conquered = matches!(r.species, Species::Stock(_))
                && origin != new
                && r.allegiance != new
                && !telepathic;
            if !r.conquered || self.empires[&r.allegiance].race(c).government == Government::Feudal
            {
                r.allegiance = new;
            }
        }
        self.empires
            .get_mut(&new)
            .unwrap()
            .explored_stars
            .insert(col.star_id);
        Ok(())
    }
    pub(crate) fn set_eradication(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        id: ColonyId,
        on: bool,
    ) -> Result<(), CommandError> {
        let col = self.owned_colony(owner, id)?;
        if on
            && (self.empires[&owner].race(c).government == Government::Democracy
                || !col
                    .residents
                    .iter()
                    .any(|r| r.conquered || r.species == Species::Native))
        {
            return Err(CommandError::Order(
                "Eradication requires eligible residents and a non-Democratic government",
            ));
        }
        self.colonies.get_mut(&id).unwrap().occupation.eradicate = on;
        Ok(())
    }
    pub(crate) fn advance_occupation(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let ids: Vec<_> = self
            .colonies
            .values()
            .filter(|col| !col.outpost)
            .map(|col| col.id)
            .collect();
        for id in ids {
            let Some(col) = self.colonies.get(&id) else {
                continue;
            };
            let owner = col.owner;
            if col.occupation.vacant {
                self.colonies
                    .get_mut(&id)
                    .unwrap()
                    .buildings
                    .retain(|_| self.rng.index(10) != 0);
                if self.colonies[&id].buildings.is_empty()
                    && !self.settlers.iter().any(|s| s.destination == id)
                {
                    self.destroy_settlement(id);
                    self.check_elimination(owner);
                }
                continue;
            }
            let star = col.star_id;
            let race = self.empires[&owner].race(c);
            let cap = self.garrison_cap(c, id);
            let div = if race.warlord { 1 } else { 2 };
            let mut rate = if col.buildings.contains("alien_control_center") {
                120
            } else {
                match race.government {
                    Government::Democracy => 60,
                    Government::Unification => 12,
                    _ => 30,
                }
            };
            if race.trait_levels[20] == 1 {
                rate *= 2
            } else if race.trait_levels[19] == 1 {
                rate /= 2
            }
            let col = self.colonies.get_mut(&id).unwrap();
            for (i, key) in ["marine_barracks", "armor_barracks"].iter().enumerate() {
                if !col.buildings.contains(*key) {
                    continue;
                }
                let target = (col.population() / (div * (i as u32 + 1))).max(1);
                let count = if i == 0 {
                    &mut col.occupation.marines
                } else {
                    &mut col.occupation.armor
                };
                if *count < target && *count < (cap / (i as u32 + 1)).max(1) {
                    col.occupation.training[i] += 1;
                    if col.occupation.training[i] == 5 {
                        *count += 1;
                        col.occupation.training[i] = 0;
                    }
                } else if *count > (cap / (i as u32 + 1)).max(1) {
                    *count -= 1;
                }
            }
            let purge = col.occupation.eradicate;
            let candidates: Vec<_> = col
                .residents
                .iter()
                .enumerate()
                .filter(|(_, r)| r.conquered || purge && r.species == Species::Native)
                .map(|(i, _)| i)
                .collect();
            if candidates.is_empty() {
                col.occupation.eradicate = false;
                continue;
            }
            if !purge {
                col.occupation.assimilation += rate;
            }
            if purge || col.occupation.assimilation >= 240 {
                let index = candidates[self.rng.index(candidates.len())];
                let resident = col.residents[index].id;
                let previous = col.residents[index]
                    .origin
                    .unwrap_or(col.residents[index].allegiance);
                let verb = if purge {
                    col.residents.remove(index);
                    if candidates.len() == 1 {
                        col.occupation.eradicate = false;
                    }
                    "eradicated"
                } else {
                    col.occupation.assimilation -= 240;
                    col.residents[index].allegiance = owner;
                    col.residents[index].conquered = false;
                    "assimilated"
                };
                events.push(TurnEvent::Occupation {
                    alert: None,
                    colony: Some(id),
                    star,
                    owner,
                    previous,
                    message: format!("{} {} resident #{}", col.name, verb, resident.0),
                });
                if col.residents.is_empty() {
                    col.occupation.vacant = true;
                    continue;
                }
            }
            self.rebellion(c, id, events)?;
        }
        self.refresh_blockades();
        Ok(())
    }
    pub(super) fn rebellion(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let col = &self.colonies[&id];
        let old = col.owner;
        let star = col.star_id;
        let sides: Vec<_> = col
            .residents
            .iter()
            .filter(|r| r.conquered)
            .map(|r| r.origin.unwrap_or(r.allegiance))
            .filter(|e| *e != old && !self.empires[e].eliminated)
            .collect();
        if sides.is_empty() {
            return Ok(());
        }
        let rebel = sides[self.rng.index(sides.len())];
        let mut chance = 10 * sides.len();
        if col.buildings.contains("alien_control_center") {
            chance /= 2
        }
        if col.occupation.eradicate {
            chance *= 2
        }
        if self.rng.index(1000) >= chance {
            return Ok(());
        }
        let mut a = GroundForce {
            units: [
                0,
                0,
                0,
                1 + self
                    .rng
                    .index(sides.iter().filter(|e| **e == rebel).count())
                    as u32,
            ],
            stats: GroundStats::new(c, &self.empires[&rebel], false),
        };
        let mut d = self.defenders(c, id);
        resolve_ground(&mut a, &mut d, &mut self.rng);
        let won = a.units[3] > 0;
        if won {
            self.transfer_colony(c, id, rebel)?;
            self.colonies.get_mut(&id).unwrap().occupation.marines =
                a.units[3].min(4).min(self.garrison_cap(c, id));
            self.credit_elimination(old, rebel);
        }
        events.push(TurnEvent::Occupation {
            alert: Some(OccupationAlert::Rebellion(old)),
            colony: Some(id),
            star,
            owner: old,
            previous: rebel,
            message: format!(
                "{} · rebellion {}",
                self.colonies[&id].name,
                if won {
                    "restored former control"
                } else {
                    "defeated"
                }
            ),
        });
        Ok(())
    }
}
