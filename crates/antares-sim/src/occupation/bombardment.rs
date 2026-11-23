use super::*;

impl GameState {
    pub(super) fn bombardment_yield(
        &mut self,
        c: &ContentRegistry,
        t: BattleTarget,
        colony: Option<ColonyId>,
    ) -> Result<(u32, u32), CommandError> {
        let ships = self.orbit_ships(t);
        let buildings = colony.map(|id| &self.colonies[&id].buildings);
        let has = |s: &str| buildings.is_some_and(|b| b.contains(s));
        let shield = if has("barrier_shield") {
            20
        } else if has("flux_shield") {
            10
        } else if has("radiation_shield") {
            5
        } else {
            0
        };
        if self.empires[&t.attacker].ship_rules == ShipRules::Strategic {
            return Ok((self.strategic_bombing(c, t, &ships, shield * 2)?, 0));
        }
        let battle = TacticalBattle::deploy(self, c, t, false)?;
        battle.surface_bombardment(c, &mut self.rng, shield)
    }
    pub(super) fn apply_bomb_hit(
        &mut self,
        c: &ContentRegistry,
        o: &mut OrbitalDecision,
    ) -> Result<(), CommandError> {
        let p = o
            .target
            .planet
            .ok_or(CommandError::Order("No surface target"))?;
        let Some(id) = o.colony else {
            self.outposts.remove(&p);
            o.result = Some("Outpost destroyed".into());
            return Ok(());
        };
        if o.biological > 0 {
            o.biological -= 1;
            match self.biological_hit(id) {
                SurfaceLoss::Resident(r) => o.lost_people.push(r),
                SurfaceLoss::Marine => o.lost_marines += 1,
                SurfaceLoss::Armor => o.lost_armor += 1,
                SurfaceLoss::None | SurfaceLoss::Building(_) => {}
            }
            if self
                .colonies
                .get(&id)
                .is_none_or(|col| col.occupation.vacant)
            {
                o.result = Some("Biological bombardment emptied the colony".into());
            }
            return Ok(());
        }
        match self.conventional_hit(c, id, &mut o.hits)? {
            SurfaceLoss::Resident(r) => o.lost_people.push(r),
            SurfaceLoss::Marine => o.lost_marines += 1,
            SurfaceLoss::Armor => o.lost_armor += 1,
            SurfaceLoss::Building(k) => o.lost_buildings.push(k),
            SurfaceLoss::None => {}
        }
        if self.colonies[&id].residents.is_empty() {
            o.lost_buildings
                .extend(self.colonies[&id].buildings.iter().cloned());
            self.destroy_settlement(id);
            o.result = Some("Colony destroyed by bombardment".into());
        }
        Ok(())
    }
    pub(crate) fn conventional_hit(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        hits: &mut u32,
    ) -> Result<SurfaceLoss, CommandError> {
        let col = self
            .colonies
            .get_mut(&id)
            .ok_or(CommandError::UnknownColony(id))?;
        let stats = GroundStats::new(c, &self.empires[&col.owner], true);
        let buildings: Vec<_> = col
            .buildings
            .iter()
            .filter(|k| {
                !matches!(
                    c.buildings[*k].original_product,
                    Some(8 | 9 | 26 | 27 | 40 | 41 | 42 | 47)
                )
            })
            .cloned()
            .collect();
        let n = buildings.len();
        let m = col.occupation.marines as usize;
        let a = col.occupation.armor as usize;
        let pop = if col.residents.len() == 1 && n + m + a > 0 {
            0
        } else {
            col.residents.len()
        };
        let total = n + m + a + pop;

        if total == 0 {
            *hits = 0;
            return Ok(SurfaceLoss::None);
        }
        let sel = self.rng.index(total);
        let cost = if (n..n + m).contains(&sel) {
            1 + u32::from(stats.powered_armor) + u32::from(stats.gravity_hp)
        } else if (n + m..n + m + a).contains(&sel) {
            2 + u32::from(stats.battleoids) + u32::from(stats.gravity_hp)
        } else {
            1
        };
        if *hits < cost {
            *hits = 0;
            return Ok(SurfaceLoss::None);
        }
        *hits -= cost;
        let loss = if sel < n {
            col.buildings.remove(&buildings[sel]);
            SurfaceLoss::Building(buildings[sel].clone())
        } else if sel < n + m {
            col.occupation.marines -= 1;
            SurfaceLoss::Marine
        } else if sel < n + m + a {
            col.occupation.armor -= 1;
            SurfaceLoss::Armor
        } else {
            let i = sel - n - m - a;
            if col.population() == 1
                && let Species::Stock(race) = &col.residents[i].species
                && let Some(frac) = col.growth.get_mut(race)
                && *frac > 100
            {
                *frac -= 100;
                return Ok(SurfaceLoss::None);
            }
            SurfaceLoss::Resident(col.residents.remove(i).id)
        };
        Ok(loss)
    }
}

pub(crate) enum SurfaceLoss {
    None,
    Building(String),
    Marine,
    Armor,
    Resident(ResidentId),
}

impl GameState {
    pub(crate) fn biological_hit(&mut self, id: ColonyId) -> SurfaceLoss {
        let Some(col) = self.colonies.get_mut(&id) else {
            return SurfaceLoss::None;
        };
        let mut victim = None;
        for (n, (i, _)) in col
            .residents
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, r)| r.species != Species::Android)
            .enumerate()
        {
            if self.rng.index(n + 1) == 0 {
                victim = Some(i);
            }
        }
        let Some(i) = victim else {
            return SurfaceLoss::None;
        };
        let pop = col.residents.len();
        let m = col.occupation.marines as usize;
        let a = col.occupation.armor as usize;
        if pop >= 2 && self.rng.index(pop + m + a) < pop {
            return SurfaceLoss::Resident(col.residents.remove(i).id);
        }
        if m > 0 && self.rng.index(m + a) < m {
            col.occupation.marines -= 1;
            return SurfaceLoss::Marine;
        }
        if a > 0 {
            col.occupation.armor -= 1;
            return SurfaceLoss::Armor;
        }
        if let Species::Stock(key) = &col.residents[i].species
            && let Some(frac) = col.growth.get_mut(key)
            && *frac > 100
        {
            *frac -= 100;
            return SurfaceLoss::None;
        }
        let victim = col.residents.remove(i).id;
        if col.residents.is_empty() {
            col.occupation.vacant = true;
            if col.buildings.is_empty() {
                self.destroy_settlement(id);
            }
        }
        SurfaceLoss::Resident(victim)
    }
}
