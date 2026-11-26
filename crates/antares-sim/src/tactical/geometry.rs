use super::*;

pub fn heading(from: Cell, to: Cell) -> u8 {
    ((bearing(from, to) * 4 + 45) / 90 % 16) as u8
}

fn bearing(from: Cell, to: Cell) -> i32 {
    // The angular resolution of the original bearing table affects both arc boundaries and movement.
    const ATAN: [u8; 128] = [
        0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12,
        12, 13, 13, 14, 14, 14, 15, 15, 16, 16, 16, 17, 17, 18, 18, 18, 19, 19, 20, 20, 20, 21, 21,
        22, 22, 22, 23, 23, 24, 24, 24, 25, 25, 25, 26, 26, 26, 27, 27, 27, 28, 28, 29, 29, 29, 30,
        30, 30, 31, 31, 31, 32, 32, 32, 32, 33, 33, 33, 34, 34, 34, 35, 35, 35, 36, 36, 36, 36, 37,
        37, 37, 38, 38, 38, 38, 39, 39, 39, 39, 40, 40, 40, 40, 41, 41, 41, 41, 42, 42, 42, 42, 43,
        43, 43, 43, 44, 44, 44, 44, 45,
    ];
    let dx = i64::from(to[0]) - i64::from(from[0]);
    let dy = i64::from(to[1]) - i64::from(from[1]);
    let x = dx.abs();
    let y = dy.abs();
    let acute = if x == y {
        if x == 0 { 0 } else { 45 }
    } else if x > y {
        i32::from(ATAN[(128 * y / x) as usize])
    } else {
        90 - i32::from(ATAN[(128 * x / y) as usize])
    };
    match (dx < 0, dy < 0) {
        (true, true) => 180 + acute,
        (true, false) => 180 - acute,
        (false, true) => (360 - acute) % 360,
        (false, false) => acute,
    }
}

pub fn turn_steps(from: u8, to: u8) -> i8 {
    let clockwise = (i16::from(to) - i16::from(from)).rem_euclid(16);
    (if clockwise > 8 {
        clockwise - 16
    } else {
        clockwise
    }) as i8
}

pub fn weapon_distance(a: Cell, b: Cell) -> i32 {
    let dx = a[0].abs_diff(b[0]);
    let dy = a[1].abs_diff(b[1]);
    (dx.max(dy) + dy.min(dx) / 2).div_ceil(3) as i32
}

fn length(from: Cell, to: Cell) -> i32 {
    let dx = i64::from(to[0]) - i64::from(from[0]);
    let dy = i64::from(to[1]) - i64::from(from[1]);
    let square = dx * dx + dy * dy;
    let base = square.isqrt();
    (base + i64::from(base * base < square)) as i32
}

impl BattleShip {
    pub fn width(&self) -> i32 {
        if let Some(d) = &self.systems.planet {
            d.width
        } else if self.ship.surface() {
            2
        } else {
            1 + i32::from(self.hull > 0) + i32::from(self.hull >= 3)
        }
    }

    pub fn occupies(&self, at: Cell) -> bool {
        (0..2).all(|i| (self.position[i]..self.position[i] + self.width()).contains(&at[i]))
    }

    fn overlaps(&self, at: Cell, width: i32) -> bool {
        (0..2).all(|i| at[i] < self.position[i] + self.width() && self.position[i] < at[i] + width)
    }

    pub fn range_to_contact(&self, at: Cell) -> i32 {
        let extent = i32::from(self.hull > 0);
        let nearest = std::array::from_fn(|axis| {
            at[axis].clamp(self.position[axis] - extent, self.position[axis] + extent)
        });
        weapon_distance(nearest, at)
    }
    pub fn weapon_range(&self, other: &Self) -> i32 {
        let gap = |axis: usize| {
            (other.position[axis] - self.position[axis] - self.width() + 1)
                .max(self.position[axis] - other.position[axis] - other.width() + 1)
                .max(0)
        };
        weapon_distance([0, 0], [gap(0), gap(1)])
    }

    pub(super) fn cost_to(&self, to: Cell) -> i32 {
        length(self.position, to)
            + self.turn_cost()
                * i32::from(turn_steps(self.facing, heading(self.position, to)).abs())
    }

    pub fn turn_cost(&self) -> i32 {
        if self.has("inertial_nullifier") {
            0
        } else if self.has("inertial_stabilizer") {
            1
        } else {
            2
        }
    }

    fn relative(&self, target: Cell, width: i32) -> i32 {
        let center = |p: Cell, w: i32| p.map(|v| v * 2 + w - 1);
        (bearing(center(self.position, self.width()), center(target, width))
            - i32::from(self.facing) * 45 / 2)
            .rem_euclid(360)
    }

    pub fn face_hit(&self, from: Cell) -> usize {
        match self.relative(from, 1) {
            0..=45 | 316..=359 => 0,
            46..=135 => 1,
            136..=225 => 2,
            _ => 3,
        }
    }

    pub fn bears(&self, target: &Self, arc: FiringArc) -> bool {
        let angle = self.relative(target.position, target.width());
        let forward = angle.min(360 - angle);
        match arc {
            FiringArc::All => true,
            FiringArc::Forward => forward <= 60,
            FiringArc::ForwardExtended => forward <= 120,
            FiringArc::Aft => forward >= 120,
            FiringArc::AftExtended => forward >= 60,
            FiringArc::Right => (30..=150).contains(&angle),
            FiringArc::Left => (210..=330).contains(&angle),
        }
    }
}

impl TacticalBattle {
    pub fn fits(&self, s: &BattleShip, at: Cell) -> bool {
        let w = s.width();
        (0..2).all(|i| at[i] >= 0 && at[i] <= self.size[i] - w)
            && !self
                .antares_planet
                .is_some_and(|p| (0..2).all(|i| at[i] < p[i] + 6 && p[i] < at[i] + w))
            && self
                .ships
                .iter()
                .all(|t| t.id == s.id || !t.live() || !t.overlaps(at, w))
    }

    pub fn move_cost(&self, s: &BattleShip, to: Cell) -> Option<i32> {
        if s.position == to || s.movement <= 0 || !self.fits(s, to) {
            return None;
        }
        let cost = s.cost_to(to);
        (cost <= s.movement).then_some(cost)
    }

    pub fn destinations<'a>(&'a self, s: &'a BattleShip) -> impl Iterator<Item = Cell> + 'a {
        let radius = s.movement.max(0);
        let [x, y] = s.position;
        ((y - radius).max(0)..=(y + radius).min(self.size[1] - 1))
            .flat_map(move |row| {
                ((x - radius).max(0)..=(x + radius).min(self.size[0] - 1))
                    .map(move |col| [col, row])
            })
            .filter(move |to| self.move_cost(s, *to).is_some())
    }

    pub(super) fn move_ship(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        id: BattleId,
        to: Cell,
    ) -> Result<(), CommandError> {
        let s = &self.ships[id.0];
        self.move_cost(s, to).ok_or(error(
            "Destination is occupied or beyond remaining movement",
        ))?;
        let from = s.position;
        self.rotate(c, rng, id, heading(from, to), to)?;
        let steps = cell_range(from, to);
        let mut paid = 0;
        self.cues.push(CombatCue::Sample(31));
        for n in 1..=steps {
            let at = std::array::from_fn(|axis| {
                from[axis]
                    + ((f64::from(to[axis] - from[axis]) * f64::from(n) / f64::from(steps)).round()
                        as i32)
            });
            let total = length(from, at);
            let ship = &mut self.ships[id.0];
            if !ship.live() || ship.current_speed() == 0 || ship.movement < total - paid {
                break;
            }
            let previous = ship.position;
            let face = ship.facing;
            ship.position = at;
            ship.movement -= total - paid;
            paid = total;
            self.visual(
                previous,
                at,
                String::new(),
                BattleVisual::Motion {
                    ship: id,
                    before: face,
                    after: face,
                },
            );
            self.reaction(c, rng, id, to)?;
        }
        self.cues.push(CombatCue::EngineStop);
        self.effect(
            self.ships[id.0].position,
            self.ships[id.0].position,
            String::new(),
        );
        Ok(())
    }

    pub(super) fn rotate(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        id: BattleId,
        to: u8,
        destination: Cell,
    ) -> Result<(), CommandError> {
        let distance = turn_steps(self.ships[id.0].facing, to);
        let cost = self.ships[id.0].turn_cost();
        if distance != 0
            && (self.ships[id.0].movement < cost || self.ships[id.0].current_speed() == 0)
        {
            return Err(error("Insufficient movement to rotate"));
        }
        for _ in 0..distance.unsigned_abs() {
            let ship = &mut self.ships[id.0];
            if !ship.live() || ship.movement < cost || ship.current_speed() == 0 {
                break;
            }
            let before = ship.facing;
            ship.facing = (ship.facing as i8 + distance.signum()).rem_euclid(16) as u8;
            ship.movement -= cost;
            let (p, after) = (ship.position, ship.facing);
            self.visual(
                p,
                p,
                String::new(),
                BattleVisual::Motion {
                    ship: id,
                    before,
                    after,
                },
            );
            self.reaction(c, rng, id, destination)?;
        }
        Ok(())
    }

    pub(crate) fn expand_legacy(
        &mut self,
        local: EmpireId,
        c: &ContentRegistry,
    ) -> Result<(), SaveError> {
        if self.size.iter().any(|&n| n <= 0 || n > i32::MAX / 6)
            || self.ships.iter().enumerate().any(|(index, s)| {
                s.facing >= 8
                    || s.id.0 != index
                    || s.position
                        .iter()
                        .zip(self.size)
                        .any(|(&v, n)| !(0..n).contains(&v))
            })
            || self.order.iter().any(|id| id.0 >= self.ships.len())
        {
            return Err(SaveError::InvalidState(
                "invalid legacy tactical coordinates".into(),
            ));
        }
        let fresh = self.round == 1
            && self.effects.is_empty()
            && self.projectiles.is_empty()
            && self.ships.iter().all(|s| {
                !s.waited
                    && !s.reserved
                    && s.movement == s.current_speed()
                    && s.status == TacticalStatus::Flying
            });
        for s in &mut self.ships {
            s.facing *= 2;
            s.fit_internals(c);
        }
        if fresh
            && self.ships.iter().all(|s| s.ship.ship_id().is_some())
            && self.antares_planet.is_none()
        {
            self.form_up(local);
        } else {
            let offset = self.size.map(|n| (81 - 3 * n).max(0) / 2);
            let expand =
                |p: Cell| std::array::from_fn(|i| p[i].saturating_mul(3).saturating_add(offset[i]));
            for ship in &mut self.ships {
                ship.position = expand(ship.position);
            }
            for group in &mut self.projectiles {
                group.position = expand(group.position);
            }
            for e in &mut self.effects {
                e.from = expand(e.from);
                e.to = expand(e.to);
            }
            self.antares_planet = self.antares_planet.map(expand);
            self.size = std::array::from_fn(|i| self.size[i] * 3 + 2 * offset[i] + 3);
        }
        // The original saves stored one occupied cell per object. Keep the active hull in place
        // when a wider footprint would overlap a neighbor after conversion.
        let mut placed = Vec::<(Cell, i32)>::new();
        let active = self.active().map(|s| s.id);
        let mut order: Vec<_> = self
            .ships
            .iter()
            .filter(|s| s.live())
            .map(|s| s.id)
            .collect();
        order.sort_by_key(|&id| Some(id) != active);
        for id in order {
            let ship = &mut self.ships[id.0];
            let (origin, w) = (ship.position, ship.width());
            let free = |p: Cell| {
                (0..2).all(|i| p[i] >= 0 && p[i] <= self.size[i] - w)
                    && !self
                        .antares_planet
                        .is_some_and(|q| (0..2).all(|i| p[i] < q[i] + 6 && q[i] < p[i] + w))
                    && !placed
                        .iter()
                        .any(|(q, v)| (0..2).all(|i| p[i] < q[i] + v && q[i] < p[i] + w))
            };
            if !free(origin) {
                let limit = self.size[0]
                    .max(self.size[1])
                    .min(16 + 8 * placed.len() as i32);
                let dest = (1..=limit).find_map(|r| {
                    (-r..=r)
                        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                        .filter(|&(dx, dy)| dx.abs().max(dy.abs()) == r)
                        .map(|(dx, dy)| {
                            [origin[0].saturating_add(dx), origin[1].saturating_add(dy)]
                        })
                        .find(|p| free(*p))
                });
                ship.position = dest.ok_or_else(|| {
                    SaveError::InvalidState(
                        "Legacy tactical formation cannot fit on the battlefield".into(),
                    )
                })?;
            }
            placed.push((ship.position, w));
        }
        // The old queue already contains every eligible actor on both sides.
        self.second_side = true;
        Ok(())
    }
    pub(super) fn form_up(&mut self, local: EmpireId) {
        let mut ids: Vec<_> = self.ships.iter().map(|s| s.id).collect();
        ids.sort_by_key(|id| std::cmp::Reverse(self.ships[id.0].hull));
        let margin = (ids.len() as i32 / 12) * 4;
        self.size = [81 + 2 * margin, 68];
        let planet_x = margin
            + if self.target.attacker == local {
                65
            } else {
                10
            };
        if self.antares_planet.is_some() {
            self.antares_planet = Some([planet_x, 34]);
        }
        for (side, owner) in [self.target.attacker, self.target.defender]
            .into_iter()
            .enumerate()
        {
            let near = owner == local;
            let mut x = margin + if near { 25 } else { 55 };
            let (mut top, mut bottom, mut index) = (34, 34, 0);
            for id in ids.iter().copied() {
                let s = &mut self.ships[id.0];
                if s.owner != owner {
                    continue;
                }
                s.facing = if near { 0 } else { 8 };
                if s.ship.surface() {
                    s.position = [planet_x, 34];
                    continue;
                }
                if side == 1 && s.speed == 0 {
                    s.position = [planet_x + if near { 11 } else { -4 }, 35];
                    continue;
                }
                let gap = s.width() + 1;
                if bottom + gap > 67 || top - gap < 1 {
                    x += if near { -4 } else { 4 };
                    top = 34;
                    bottom = 34;
                    index = 0;
                }
                let y = if index % 2 == 0 {
                    let y = bottom;
                    bottom += gap;
                    y
                } else {
                    top -= gap;
                    top
                };
                s.position = [x, y];
                index += 1;
            }
        }
    }
}
