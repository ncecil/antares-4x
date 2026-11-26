//! Both Auto and the opposing captain issue ordinary tactical orders.
use super::*;

impl TacticalBattle {
    fn target_score(&self, c: &ContentRegistry, s: &BattleShip, t: &BattleShip) -> i64 {
        let expected = |gunner: &BattleShip, victim: &BattleShip, current: bool| -> i64 {
            let range = if current {
                gunner.weapon_range(victim)
            } else {
                0
            };
            gunner
                .banks
                .iter()
                .enumerate()
                .filter_map(|(bank, b)| {
                    if b.working == 0
                        || current && self.inspect_fire(c, gunner.id, bank, victim.id).is_err()
                    {
                        return None;
                    }
                    let w = weapon(c, &b.fit.weapon).ok()?;
                    let damage = match w.kind {
                        WeaponKind::Beam => {
                            let attack = BeamShot::new(
                                c,
                                w,
                                b.fit.modifications,
                                gunner,
                                victim.beam_defense(),
                                range,
                            );
                            let expected = (1..=100)
                                .filter_map(|n| attack.damage_at(n))
                                .map(|d| (d - victim.absorption).max(0))
                                .sum::<i32>();
                            i64::from(expected) * i64::from(attack.shots)
                        }
                        WeaponKind::Missile if b.ammunition == 0 => 0,
                        WeaponKind::Bomb if !victim.ship.surface() => 0,
                        WeaponKind::Craft => i64::from(w.max_damage.max(1)) * 800,
                        WeaponKind::Device => i64::from(w.max_damage.max(1)) * 100,
                        _ => i64::from((w.max_damage - victim.absorption).max(0)) * 100,
                    };
                    Some(damage * i64::from(b.working))
                })
                .sum::<i64>()
                / 100
        };
        let own = expected(s, t, true);
        if own == 0 {
            return -10000;
        }
        let other = expected(t, s, false);
        let hits = i64::from((t.armor + t.structure + t.engines / 2).max(1));
        let mut score = own * other * 3 / hits;
        let shield = i64::from(t.shields[t.face_hit(s.position)]);
        if own < shield / 4 {
            score = 1;
        } else if own < shield {
            score = (score / 2).max(2);
        }
        if own > hits / 3 {
            score += 5 * other;
        }
        if t.systems.gravity_source.is_some() {
            score /= 2;
        }
        let incoming = self
            .projectiles
            .iter()
            .filter(|p| p.target == t.id && !p.returning)
            .filter_map(|p| {
                weapon(c, &p.weapon)
                    .ok()
                    .map(|w| i64::from((w.max_damage - t.absorption).max(0)) * i64::from(p.count))
            })
            .sum::<i64>();
        score - 1000 * i64::from(incoming > hits) - 2000 * i64::from(other == 0)
    }
    pub fn pilot(&self, c: &ContentRegistry) -> Result<Maneuver, CommandError> {
        let s = self.active().ok_or(error("No active ship"))?;
        let spent = s.banks.iter().all(|b| {
            b.working == 0
                || weapon(c, &b.fit.weapon)
                    .is_ok_and(|w| w.kind == WeaponKind::Missile && b.ammunition == 0)
        });
        if (spent || s.structure * 4 < s.structure_max) && self.can_retreat(s) {
            return Ok(Maneuver::Retreat);
        }
        for p in &self.projectiles {
            if let Some(bank) = (0..s.banks.len()).find(|n| {
                (s.banks[*n].fit.modifications & 4 != 0
                    || matches!(
                        s.banks[*n].fit.weapon.as_str(),
                        "anti_missile_rockets" | "fighter_bays"
                    ))
                    && self.can_intercept(c, s.id, *n, p)
            }) {
                return Ok(Maneuver::Intercept {
                    bank,
                    projectile: p.id,
                });
            }
        }
        let mut enemies: Vec<_> = self
            .ships
            .iter()
            .filter(|e| {
                e.live() && !e.systems.captured && e.owner != s.owner && !self.in_stasis(e.id)
            })
            .collect();
        enemies.sort_by_cached_key(|e| {
            (
                std::cmp::Reverse(self.target_score(c, s, e)),
                s.weapon_range(e),
                e.id,
            )
        });
        for e in &enemies {
            if self.can_board(s.id, e.id) && s.crew.div_ceil(2) >= e.crew {
                return Ok(Maneuver::Board {
                    target: e.id,
                    party: s.crew.div_ceil(2),
                    raid: false,
                });
            }
            let banks: Vec<_> = (0..s.banks.len())
                .filter(|n| self.inspect_fire(c, s.id, *n, e.id).is_ok())
                .collect();
            if !banks.is_empty() {
                return Ok(Maneuver::Fire {
                    banks,
                    target: e.id,
                });
            }
        }
        if enemies.is_empty() && s.systems.stasis.is_some() {
            return Ok(Maneuver::Release);
        }
        if let Some(t) = enemies.first()
            && s.movement > 0
        {
            let stand_off = s.banks.iter().filter(|b| b.working > 0).all(|b| {
                weapon(c, &b.fit.weapon).is_ok_and(|w| {
                    matches!(
                        w.kind,
                        WeaponKind::Missile | WeaponKind::Craft | WeaponKind::Torpedo
                    ) || b.fit.modifications & 4 != 0
                })
            });
            if stand_off && s.weapon_range(t) < 7 {
                if let Some(to) = self
                    .destinations(s)
                    .max_by_key(|to| cell_range(*to, t.position))
                    && cell_range(to, t.position) > cell_range(s.position, t.position)
                {
                    return Ok(Maneuver::Move(to));
                }
                return Ok(Maneuver::Done);
            }
            let gap = cell_range(s.position, t.position);
            if let Some(to) = self
                .destinations(s)
                .filter(|to| cell_range(*to, t.position) < gap)
                .min_by_key(|to| {
                    (
                        cell_range(*to, t.position),
                        turn_steps(heading(s.position, *to), heading(*to, t.position)).abs(),
                        *to,
                    )
                })
            {
                return Ok(Maneuver::Move(to));
            }
            let h = heading(s.position, t.position);
            if h != s.facing && s.movement >= s.turn_cost() && s.current_speed() > 0 {
                return Ok(Maneuver::Face(t.position));
            }
        }
        Ok(Maneuver::Done)
    }
}
