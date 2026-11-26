//! Moving groups resolve interception, pursuit and impact against the current battlefield.
use super::*;

impl TacticalBattle {
    pub fn can_intercept(
        &self,
        c: &ContentRegistry,
        id: BattleId,
        n: usize,
        p: &Projectile,
    ) -> bool {
        let s = &self.ships[id.0];
        s.live()
            && !self.in_stasis(id)
            && !s.systems.captured
            && weapon(c, &p.weapon).is_ok_and(|w| w.kind != WeaponKind::Torpedo)
            && s.owner != p.launched_by.unwrap_or(self.ships[p.source.0].owner)
            && s.banks.get(n).is_some_and(|b| {
                b.ready
                    && b.working > 0
                    && (b.selection == BankSelection::Ready || b.fit.modifications & 4 != 0)
                    && b.fit.modifications & 2 == 0
                    && weapon(c, &b.fit.weapon).is_ok_and(|w| {
                        w.kind == WeaponKind::Beam
                            || w.id == "spatial_compressor" && s.range_to_contact(p.position) <= 1
                            || w.id == "fighter_bays"
                                && u32::from(b.working) * 4 > u32::from(b.deployed)
                            || w.id == "anti_missile_rockets"
                                && b.ammunition > 0
                                && s.range_to_contact(p.position) <= 5
                                && weapon(c, &p.weapon).is_ok_and(|w| w.kind == WeaponKind::Missile)
                    })
                    && (b.fit.weapon == "fighter_bays"
                        || effective_range(s.range_to_contact(p.position), b.fit.modifications)
                            <= 8)
            })
    }
    pub(super) fn intercept(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        id: BattleId,
        n: usize,
        key: u32,
    ) -> Result<(), CommandError> {
        let i = self
            .projectiles
            .iter()
            .position(|p| p.id == key)
            .ok_or(error("Ordnance has already cleared"))?;
        if !self.can_intercept(c, id, n, &self.projectiles[i]) {
            return Err(error("Select a ready defensive bank in range"));
        }
        let s = &self.ships[id.0];
        let bank = &s.banks[n];
        let beam = weapon(c, &bank.fit.weapon)?;
        self.cues.push(CombatCue::Weapon(beam.id.clone()));
        if beam.id == "spatial_compressor" {
            let count = bank.working;
            let target = self.projectiles[i].source;
            self.ships[id.0].banks[n].ready = false;
            self.device_attack(rng, beam, id, target, count);
            return Ok(());
        }
        if beam.id == "fighter_bays" {
            let count = bank.working.saturating_mul(4).saturating_sub(bank.deployed);
            let from = s.position;
            let owner = s.owner;
            let to = self.projectiles[i].position;
            let group = Projectile {
                id: self.next_projectile,
                intercepting: Some(key),
                source: id,
                target: self.projectiles[i].source,
                launched_by: Some(owner),
                position: from,
                weapon: beam.id.clone(),
                craft: true,
                returning: false,
                guided: false,
                bay: n,
                count,
                mods: 0,
                turns: 0,
                traveled: 0,
                durability: beam.projectile_hits,
                travel_spent: 0,
                resting: false,
                damage: 0,
                passes: 0,
            };
            self.next_projectile += 1;
            let bank = &mut self.ships[id.0].banks[n];
            bank.deployed += count;
            bank.ready = false;
            self.projectiles.push(group);
            self.visual(
                from,
                to,
                format!("{count} interceptors launched at salvo {key}"),
                BattleVisual::Launch {
                    group: self.next_projectile - 1,
                    count,
                    weapon: beam.id.clone(),
                },
            );
            return Ok(());
        }
        if beam.id == "anti_missile_rockets" {
            let n_rockets = u32::from(bank.working).min(bank.ammunition);
            let mut fired = 0;
            let from = s.position;
            let p = &mut self.projectiles[i];
            let to = p.position;
            let threshold = 71 - (cell_range(from, to) + 2) * 10 / 3;
            let initial_count = p.count;
            for _ in 0..n_rockets {
                if p.count == 0 {
                    break;
                }
                fired += 1;
                if roll(rng, 100) < threshold {
                    p.count = p.count.saturating_sub(1);
                }
            }
            if p.count < initial_count {
                self.cues.push(CombatCue::Sample(28));
            }
            let losses = initial_count - p.count;
            self.ships[id.0].banks[n].ammunition -= fired;
            self.ships[id.0].banks[n].ready = false;
            self.projectiles.retain(|p| p.count > 0);
            self.visual(
                from,
                to,
                "Anti-missile rockets".into(),
                BattleVisual::Intercept {
                    weapon: beam.id.clone(),
                    losses,
                },
            );
            return Ok(());
        }
        let p = &mut self.projectiles[i];
        let initial_count = p.count;
        let ordnance = weapon(c, &p.weapon)?;
        let hull = (ordnance.projectile_hits
            * (1 + i32::from(p.mods & 2048 != 0))
            * (100
                + if p.craft {
                    self.ships[p.source.0].systems.craft_armor
                } else {
                    0
                })
            / 100)
            .max(1);
        let defense = ordnance.projectile_speed * 5 + ordnance.projectile_defense;
        let profile = BeamShot::new(
            c,
            beam,
            bank.fit.modifications,
            s,
            defense,
            s.range_to_contact(p.position),
        );
        let mut hits = 0;
        for _ in 0..u32::from(bank.working) * profile.shots {
            if let Some(damage) = profile.damage(rng) {
                hits += 1;
                p.damage += damage.min(hull) * if profile.mods & 256 != 0 { 4 } else { 1 };
                p.count = p.count.saturating_sub((p.damage / hull) as u16);
                p.damage %= hull;
                if p.count == 0 {
                    break;
                }
            }
        }
        self.ships[id.0].banks[n].ready = false;
        let to = p.position;
        let losses = initial_count - p.count;
        if losses > 0 {
            self.cues.push(CombatCue::Sample(28));
        }
        self.projectiles.retain(|p| p.count > 0);
        self.visual(
            self.ships[id.0].position,
            to,
            format!("Defensive fire · {hits} hits"),
            BattleVisual::Intercept {
                weapon: beam.id.clone(),
                losses,
            },
        );
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn fly_projectiles(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
    ) -> Result<(), CommandError> {
        for group in &mut self.projectiles {
            group.travel_spent = 0;
            group.resting = false;
        }
        self.seek_groups(c, rng, None, None, None)
    }
    pub(super) fn seek_groups(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        chasing: Option<BattleId>,
        only: Option<u32>,
        side: Option<EmpireId>,
    ) -> Result<(), CommandError> {
        let ids: Vec<_> = self
            .projectiles
            .iter()
            .filter(|p| {
                !p.resting
                    && side.is_none_or(|owner| self.ships[p.target.0].owner == owner)
                    && chasing.is_none_or(|id| p.target == id)
                    && only.is_none_or(|id| p.id == id)
            })
            .map(|p| p.id)
            .collect();
        for key in ids {
            let Some(i) = self.projectiles.iter().position(|p| p.id == key) else {
                continue;
            };
            let victim = self.projectiles[i].intercepting.and_then(|key| {
                self.projectiles
                    .iter()
                    .find(|p| p.id == key)
                    .map(|p| p.position)
            });
            let p = &mut self.projectiles[i];
            if p.intercepting.is_some() && victim.is_none() {
                p.intercepting = None;
                p.returning = true;
                p.target = p.source;
            }
            let target = p.target;
            let dest = victim.unwrap_or(self.ships[target.0].position);
            if victim.is_none()
                && (!self.ships[target.0].live()
                    || !p.returning
                        && self.ships[target.0].owner
                            == p.launched_by.unwrap_or(self.ships[p.source.0].owner))
            {
                self.projectiles.remove(i);
                continue;
            }
            let from = p.position;
            if chasing.is_none() {
                p.turns += 1;
            }
            let w = weapon(c, &p.weapon)?;
            let speed = w.projectile_speed
                + 4 * i32::from(p.mods & 4096 != 0)
                + if w.kind != WeaponKind::Torpedo {
                    self.ships[p.source.0].systems.drive_bonus
                } else {
                    0
                };
            let remaining = (speed - p.travel_spent).max(0);
            let speed = if only.is_some() {
                cell_range(from, dest)
            } else if chasing.is_some() {
                (speed / self.ships[target.0].current_speed().max(1))
                    .max(1)
                    .min(remaining)
            } else {
                remaining
            };
            let steps = cell_range(from, dest);
            let traveled = steps.min(speed);
            if steps > 0 {
                p.position = std::array::from_fn(|i| {
                    from[i]
                        + ((f64::from(dest[i] - from[i]) * f64::from(traveled) / f64::from(steps))
                            .round() as i32)
                });
                p.traveled += traveled;
                p.travel_spent += traveled;
            }
            let ended = p.position;
            let group_count = p.count;
            let group_weapon = p.weapon.clone();
            if from != ended {
                self.visual(
                    from,
                    ended,
                    String::new(),
                    BattleVisual::Transit {
                        group: key,
                        weapon: group_weapon,
                        count: group_count,
                    },
                );
            }
            let p = &mut self.projectiles[i];
            if victim.is_none()
                && self.ships[target.0].has("lightning_field")
                && p.position == dest
                && !p.returning
            {
                let losses = (0..p.count).filter(|_| roll(rng, 100) <= 50).count() as u16;
                p.count -= losses;
                if p.count == 0 {
                    self.projectiles.remove(i);
                    continue;
                }
            }
            for j in 0..self.ships.len() {
                let Some(p) = self.projectiles.iter().find(|p| p.id == key) else {
                    break;
                };
                let s = &self.ships[j];
                if !s.reserved {
                    continue;
                }
                if let Some(bank) = (0..s.banks.len()).find(|n| {
                    s.banks[*n].fit.weapon != "fighter_bays" && self.can_intercept(c, s.id, *n, p)
                }) {
                    self.intercept(c, rng, BattleId(j), bank, key)?
                }
            }
            let Some(i) = self
                .projectiles
                .iter()
                .position(|p| p.id == key && p.position == dest)
            else {
                continue;
            };
            let p = self.projectiles.remove(i);
            if self.craft_arrives(c, rng, &p)? {
                continue;
            }
            let w = weapon(c, &p.weapon)?;
            let t = &self.ships[target.0];
            let fleet_jammer = self
                .ships
                .iter()
                .any(|s| s.owner == t.owner && s.live() && s.has("wide_area_jammer"));
            let local = if t.has("wide_area_jammer") {
                130
            } else if t.has("multi_wave_ecm_jammer") {
                100
            } else if t.has("ecm_jammer") {
                70
            } else {
                0
            };
            let evasion = (t.ecm
                + (if fleet_jammer { 70_i32 } else { 0 })
                    .saturating_sub(local)
                    .max(0)
                - self.ships[p.source.0].systems.scan)
                .max(0)
                / (1 + i32::from(p.mods & 1024 != 0));
            let before = t.defenses_from(from);
            let packet = self.effects.len();
            let mut hit = 0;
            for _ in 0..u32::from(p.count) * (if p.mods & 512 != 0 { 4 } else { 1 }) {
                if !self.ships[target.0].live() {
                    break;
                }
                if roll(rng, 100) <= evasion
                    || self.ships[target.0].has("displacement_device") && roll(rng, 100) < 30
                    || self.ships[target.0].systems.cloaked && roll(rng, 100) < 50
                {
                    continue;
                }
                let mut damage = w.max_damage * (2 + i32::from(p.mods & 16384 != 0)) / 2;
                if p.weapon == "plasma_torpedoes" && p.mods & 32 == 0 {
                    damage = (damage - (p.traveled - 1).max(0) * 5).max(0);
                }
                self.strike(rng, target, from, damage, p.mods, w.flags);
                hit += 1;
            }
            self.impact(
                Shot {
                    source: p.source,
                    weapon: &p.weapon,
                    count: p.count,
                    mods: p.mods,
                },
                from,
                target,
                hit,
                before,
            );
            self.order_impact(packet);
        }
        Ok(())
    }
}
