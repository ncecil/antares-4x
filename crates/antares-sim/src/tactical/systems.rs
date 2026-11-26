use super::*;

impl TacticalBattle {
    pub fn in_stasis(&self, id: BattleId) -> bool {
        self.ships
            .iter()
            .any(|s| s.live() && s.systems.stasis == Some(id))
    }
    pub fn can_board(&self, source: BattleId, target: BattleId) -> bool {
        let (Some(s), Some(t)) = (self.ships.get(source.0), self.ships.get(target.0)) else {
            return false;
        };
        if !s.live()
            || !t.live()
            || s.systems.captured
            || t.systems.captured
            || t.ship.surface()
            || s.owner == t.owner
            || s.crew == 0
            || s.systems.boarded
            || self.in_stasis(target)
            || t.systems.cloaked && t.systems.phase_turns > 0 && t.has("phasing_cloak")
        {
            return false;
        }
        let range = s.weapon_range(t);
        range <= 1 && t.current_speed() == 0
            || s.has("transporters")
                && range <= 4
                && t.shields[t.face_hit(s.position)] == 0
                && !t.has("hard_shields")
    }
    pub(super) fn board(
        &mut self,
        rng: &mut SimRng,
        source: BattleId,
        target: BattleId,
        party: u16,
        raid: bool,
    ) -> Result<(), CommandError> {
        if !self.can_board(source, target) || party > self.ships[source.0].crew.div_ceil(2) {
            return Err(error(
                "Choose an eligible ship and available boarding party",
            ));
        }
        let s = &mut self.ships[source.0];
        self.cues.push(CombatCue::Boarding);
        s.systems.boarded = true;
        s.crew -= party;
        s.systems.cloaked = false;
        s.systems.cloak_delay = 1;
        let from = s.position;
        let src = s.systems.clone();
        let t = &self.ships[target.0];
        let to = t.position;
        let arrived = if self.ships[source.0].has("transporters")
            && (self.ships[source.0].weapon_range(t) > 1 || t.current_speed() > 0)
            && t.has("damper_field")
        {
            party / 3
        } else {
            party
        };
        if raid {
            let mut survivors = arrived;
            let t = &mut self.ships[target.0];
            let diff = src.ground.marine_attack() + src.crew_bonus
                - t.systems.ground.marine_attack()
                - t.systems.crew_bonus
                - t.systems.security
                - 20 * i32::from(t.has("security_stations"));
            let mut hits = 0;
            for _ in 0..arrived {
                let result = diff + roll(rng, 100) - roll(rng, 100);
                if result > 20 {
                    for _ in 0..2 {
                        hits += 1;
                        if t.banks.is_empty() || rng.index(2) == 0 {
                            t.engines = t.engines.saturating_sub(25).max(0);
                        } else {
                            let n = rng.index(t.banks.len());
                            t.banks[n].working = t.banks[n].working.saturating_sub(1);
                        }
                    }
                }
                if result > 50 {
                    t.crew = t.crew.saturating_sub(1);
                }
                if result < -50 {
                    survivors = survivors.saturating_sub(1);
                }
            }
            self.ships[source.0].crew += survivors;
            self.effect(
                from,
                to,
                format!("Raid · {hits} system hits · {survivors}/{party} returned"),
            );
        } else {
            self.capture_party(rng, source, target, arrived);
        }
        Ok(())
    }
    pub(super) fn capture_party(
        &mut self,
        rng: &mut SimRng,
        source: BattleId,
        target: BattleId,
        party: u16,
    ) {
        if self.cues.last() != Some(&CombatCue::Boarding) {
            self.cues.push(CombatCue::Boarding);
        }
        let (s, t) = (&self.ships[source.0], &self.ships[target.0]);
        let (from, to, owner, telepathic) = (s.position, t.position, s.owner, s.systems.telepathic);
        let mut a = GroundForce {
            units: [0, party.into(), 0, 0],
            stats: s.systems.ground,
        };
        let mut d = GroundForce {
            units: [0, t.crew.into(), 0, 0],
            stats: t.systems.ground,
        };
        d.stats.race += t.systems.security + 20 * i32::from(t.has("security_stations"));
        resolve_ground(&mut a, &mut d, rng);
        if a.units[1] == 0 {
            self.ships[target.0].crew = d.units[1] as u16;
            self.effect(
                from,
                to,
                format!("Party lost · {} defenders remain", d.units[1]),
            );
            return;
        }
        if t.has("quantum_detonator") && roll(rng, 100) <= 50 {
            self.destroy(rng, target);
            return;
        }
        let t = &mut self.ships[target.0];
        t.systems.previous_owner.get_or_insert(t.owner);
        t.owner = owner;
        t.crew = a.units[1] as u16;
        t.systems.ground = a.stats;
        t.systems.captured = !telepathic;
        t.systems.telepathic = telepathic;
        t.systems.crew_bonus = 0;
        t.systems.tractor = None;
        t.systems.stasis = None;
        t.systems.gravity_source = None;
        t.systems.gravity_turns = 0;
        t.reserved = false;
        t.status = TacticalStatus::Flying;
        self.order.retain(|id| *id != target);
        if telepathic {
            self.order.push_back(target);
            t.ready();
        }
        let name = t.name.clone();
        self.refresh_links();
        self.effect(
            from,
            to,
            format!("{name} captured · {} marines aboard", a.units[1]),
        );
    }
    pub(super) fn refresh_links(&mut self) {
        let linked = |a: &BattleShip, b: Option<BattleId>, range| {
            b.filter(|id| {
                self.ships.get(id.0).is_some_and(|t| {
                    a.live() && t.live() && a.owner != t.owner && a.weapon_range(t) <= range
                })
            })
        };
        let links: Vec<_> = self
            .ships
            .iter()
            .map(|s| {
                (
                    linked(s, s.systems.tractor, 4),
                    linked(s, s.systems.stasis, i32::MAX),
                    linked(s, s.systems.gravity_source, i32::MAX),
                )
            })
            .collect();
        let mut loads = vec![0_u32; self.ships.len()];
        for (s, (tractor, _, _)) in self.ships.iter().zip(&links) {
            if let Some(id) = tractor {
                loads[id.0] += s
                    .banks
                    .iter()
                    .filter(|b| b.fit.weapon == "tractor_beam")
                    .map(|b| u32::from(b.working))
                    .sum::<u32>();
            }
        }
        for (s, (tr, st, bh)) in self.ships.iter_mut().zip(links) {
            s.systems.tractor = tr;
            s.systems.stasis = st;
            s.systems.gravity_source = bh;
            if bh.is_none() {
                s.systems.gravity_turns = 0
            }
            s.systems.tractor_load = loads[s.id.0];
            s.systems.tractored = loads[s.id.0] > 0;
            s.movement = s.movement.min(s.current_speed());
        }
        let ships = &self.ships;
        self.projectiles.retain_mut(|p| {
            let source = &ships[p.source.0];
            let owner = p.launched_by.unwrap_or(source.owner);
            let legal = |s: &BattleShip| {
                s.live()
                    && !s.systems.captured
                    && s.owner != owner
                    && !ships.iter().any(|a| a.systems.stasis == Some(s.id))
                    && !(s.systems.cloaked && s.has("phasing_cloak") && s.systems.phase_turns > 0)
            };
            if p.intercepting.is_some() {
                return true;
            }
            if p.returning {
                return source.live() && source.owner == owner;
            }
            if legal(&ships[p.target.0]) {
                return true;
            }
            if (p.craft || p.guided)
                && let Some(t) = ships
                    .iter()
                    .filter(|s| legal(s) && (p.weapon != "assault_shuttles" || !s.ship.surface()))
                    .min_by_key(|s| (cell_range(s.position, p.position), s.id))
            {
                p.target = t.id;
                return true;
            }
            if p.craft && p.weapon != "assault_shuttles" && source.live() && source.owner == owner {
                p.target = p.source;
                p.returning = true;
                return true;
            }
            false
        });
    }
    pub(super) fn sustained_damage(&mut self, rng: &mut SimRng) {
        for i in 0..self.ships.len() {
            let id = BattleId(i);
            if !self.ships[i].live() || self.in_stasis(id) {
                continue;
            }
            if self.ships[i].systems.gravity_source.is_some() {
                self.ships[i].systems.gravity_turns += 1;
                if self.ships[i].systems.gravity_turns >= 3 {
                    self.destroy(rng, id);
                    continue;
                }
            }
            let s = &self.ships[i];
            let (web, cell) = (s.systems.web, s.position);
            if web > 0 {
                self.strike(rng, id, cell, web, 256, 0);
                self.ships[i].systems.web = (web - 5).max(0);
            }
            let s = &mut self.ships[i];
            s.repair(
                s.systems.engineer
                    + 10 * i32::from(s.systems.cybernetic)
                    + 20 * i32::from(s.has("automated_repair_unit")),
            );
            if s.systems.cloaked {
                s.systems.phase_turns = s.systems.phase_turns.saturating_sub(1);
            }
            if s.systems.cloak_delay == 0 && (s.has("cloaking_device") || s.has("phasing_cloak")) {
                s.systems.cloaked = true
            } else {
                s.systems.cloak_delay = s.systems.cloak_delay.saturating_sub(1);
            }
        }
    }
}

impl TacticalBattle {
    pub(super) fn device_in_range(
        &self,
        w: &Weapon,
        s: &BattleShip,
        t: &BattleShip,
        d: i32,
    ) -> bool {
        if t.ship.surface() && w.id != "stellar_converter" {
            return false;
        }
        match w.id.as_str() {
            "stellar_converter" => true,
            "stasis_field" => d <= 1 && s.systems.stasis.is_none(),
            "tractor_beam" => d <= 4 && s.systems.tractor != Some(t.id),
            "black_hole_generator" => d <= 5 && t.systems.gravity_source.is_none(),
            "gyro_destabilizer" | "plasma_web" | "npc_weapon_45" => d <= 5,
            "pulsar" | "spatial_compressor" | "npc_weapon_44" => d <= 1,
            _ => false,
        }
    }
    pub(super) fn device_attack(
        &mut self,
        rng: &mut SimRng,
        w: &Weapon,
        source: BattleId,
        target: BattleId,
        count: u16,
    ) {
        let from = self.ships[source.0].position;
        let to = self.ships[target.0].position;
        let damage = |rng: &mut SimRng| {
            (0..count)
                .map(|_| {
                    w.min_damage
                        + rng.index((w.max_damage - w.min_damage + 1).max(1) as usize) as i32
                })
                .sum::<i32>()
        };
        match w.id.as_str() {
            "stasis_field" => self.ships[source.0].systems.stasis = Some(target),
            "tractor_beam" => self.ships[source.0].systems.tractor = Some(target),
            "black_hole_generator" => {
                let t = &mut self.ships[target.0];
                t.systems.gravity_source = Some(source);
                t.systems.gravity_turns = 1;
            }
            "plasma_web" | "npc_weapon_45" => self.ships[target.0].systems.web += damage(rng),
            "gyro_destabilizer" => {
                let t = &mut self.ships[target.0];
                t.facing = (t.facing + 2 + rng.index(13) as u8) % 16;
                t.structure = (t.structure - damage(rng) * (1 + t.hull as i32)).max(0);
                if t.structure == 0 {
                    self.destroy(rng, target);
                }
            }
            "stellar_converter" => {
                self.strike(rng, target, from, w.max_damage * i32::from(count), 256, 0)
            }
            "pulsar" | "spatial_compressor" | "npc_weapon_44" => {
                for i in 0..self.ships.len() {
                    let s = &mut self.ships[i];
                    if s.id == source || !s.live() || weapon_distance(from, s.position) > 1 {
                        continue;
                    }
                    let amount = damage(rng);
                    if w.id == "spatial_compressor" {
                        s.structure = (s.structure - amount).max(0);
                        if s.structure == 0 {
                            self.destroy(rng, BattleId(i));
                        }
                    } else {
                        let power = (0..=s.hull)
                            .map(|_| roll(rng, amount.max(1) as usize))
                            .sum();
                        self.strike(rng, BattleId(i), from, power, 0, 0);
                    }
                }
                self.projectiles
                    .retain(|p| weapon_distance(from, p.position) > 1);
            }
            _ if w.kind == WeaponKind::Bomb => {
                for _ in 0..count {
                    if !self.ships[target.0].live() {
                        break;
                    }
                    if w.flags & 128 != 0 {
                        if !self.barrier
                            && roll(rng, 100) <= w.max_damage / self.bio_resistance.max(1)
                        {
                            self.bio_losses += 1;
                        }
                    } else {
                        let n = w.min_damage
                            + rng.index((w.max_damage - w.min_damage + 1).max(1) as usize) as i32;
                        self.strike(rng, target, from, n, 0, w.flags);
                    }
                }
            }
            _ => {}
        }
        self.visual(
            from,
            to,
            format!("{} · {}", w.id.replace('_', " "), self.ships[target.0].name),
            BattleVisual::Device {
                weapon: w.id.clone(),
            },
        );
    }
    pub(super) fn craft_arrives(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        p: &Projectile,
    ) -> Result<bool, CommandError> {
        if weapon(c, &p.weapon)?.kind != WeaponKind::Craft {
            return Ok(false);
        }
        let source = &self.ships[p.source.0];
        if let Some(key) = p.intercepting {
            let side = usize::from(p.launched_by.unwrap_or(source.owner) != self.target.attacker);
            if let Some(m) = self.projectiles.iter_mut().find(|m| m.id == key) {
                let warhead = weapon(c, &m.weapon)?;
                let hull = (warhead.projectile_hits * (1 + i32::from(m.mods & 2048 != 0))).max(1);
                let gun = weapon(c, &self.craft_beams[side])?;
                let shot = BeamShot::new(
                    c,
                    gun,
                    0,
                    source,
                    warhead.projectile_speed * 5 + warhead.projectile_defense,
                    0,
                );
                for _ in 0..p.count {
                    if m.count == 0 {
                        break;
                    }
                    if let Some(hit) = shot.damage(rng) {
                        m.damage += hit.min(hull);
                        m.count = m.count.saturating_sub((m.damage / hull) as u16);
                        m.damage %= hull;
                    }
                }
            }
            self.projectiles.retain(|m| m.count > 0);
            if source.live() && Some(source.owner) == p.launched_by {
                let mut returning = p.clone();
                returning.intercepting = None;
                returning.target = p.source;
                returning.returning = true;
                self.projectiles.push(returning);
            }
            self.effect(
                p.position,
                p.position,
                format!("Fighters intercepted salvo {key}"),
            );
            return Ok(true);
        }
        if p.returning {
            if source.live()
                && p.launched_by == Some(source.owner)
                && let Some(b) = self.ships[p.source.0].banks.get_mut(p.bay)
            {
                b.deployed = b.deployed.saturating_sub(p.count);
                self.effect(
                    p.position,
                    p.position,
                    format!("{} craft recovered", p.count),
                );
            }
            return Ok(true);
        }
        if p.weapon == "assault_shuttles" {
            if p.launched_by == Some(source.owner) {
                self.capture_party(rng, p.source, p.target, p.count);
            }
            return Ok(true);
        }
        let target = &self.ships[p.target.0];
        let face = target
            .shields
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| *v)
            .map_or(0, |(n, _)| n);
        let d = DIRECTIONS[(usize::from(target.facing).div_ceil(2) + 2 * face) % 8];
        let from = std::array::from_fn(|i| {
            target.position[i] + target.width() / 2 + d[i] * target.width()
        });
        let source_owner = source.owner;
        for (key, enabled) in [
            (
                &self.craft_beams[usize::from(source_owner != self.target.attacker)],
                p.weapon != "bomber_bays",
            ),
            (
                &self.craft_bombs[usize::from(source_owner != self.target.attacker)],
                p.weapon != "fighter_bays",
            ),
        ]
        .map(|(k, v)| (k.clone(), v))
        {
            if !enabled {
                continue;
            }
            let w = weapon(c, &key)?;
            let before = self.ships[p.target.0].defenses_from(from);
            let packet = self.effects.len();
            let mut hits = 0;
            self.cues.push(if w.kind == WeaponKind::Bomb {
                CombatCue::Sample(24)
            } else {
                CombatCue::Weapon(key.clone())
            });
            for _ in 0..p.count {
                if !self.ships[p.target.0].live() {
                    break;
                }
                if w.kind == WeaponKind::Beam
                    && roll(rng, 100)
                        + self.ships[p.source.0].offense
                        + self.ships[p.source.0].systems.pilot
                        - self.ships[p.target.0].beam_defense()
                        < 40
                {
                    continue;
                }
                let damage = w.min_damage
                    + rng.index((w.max_damage - w.min_damage + 1).max(1) as usize) as i32;
                self.strike(rng, p.target, from, damage, 0, w.flags);
                hits += 1;
            }
            self.impact(
                Shot {
                    source: p.source,
                    weapon: &key,
                    count: p.count,
                    mods: 0,
                },
                from,
                p.target,
                hits,
                before,
            );
            self.order_impact(packet);
        }
        self.effect(
            from,
            p.position,
            format!("{} craft completed a strike", p.count),
        );
        let mut next = p.clone();
        next.resting = true;
        next.passes += 1;
        if next.passes
            >= match p.weapon.as_str() {
                "fighter_bays" => 4,
                "heavy_fighter_bays" => 2,
                _ => 1,
            }
            || !self.ships[p.target.0].live()
        {
            if !self.ships[p.source.0].live() || Some(self.ships[p.source.0].owner) != p.launched_by
            {
                return Ok(true);
            }
            next.target = p.source;
            next.returning = true;
        }
        self.projectiles.push(next);
        Ok(true)
    }
}
