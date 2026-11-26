use super::*;

pub(super) fn best_weapon<'a>(
    g: &GameState,
    c: &'a ContentRegistry,
    owner: EmpireId,
    kind: WeaponKind,
    fallback: &str,
) -> Result<&'a Weapon, CommandError> {
    c.equipment
        .weapons
        .iter()
        .filter(|w| {
            w.kind == kind
                && w.access == EquipmentAccess::Player
                && (w.id == fallback || g.empires[&owner].known_techs.contains(&w.id))
                && w.flags & 128 == 0
        })
        .max_by_key(|w| w.max_damage)
        .ok_or_else(|| missing("local defense weapon", fallback))
}
impl TacticalBattle {
    pub(super) fn deploy_installations(
        &mut self,
        g: &GameState,
        c: &ContentRegistry,
    ) -> Result<(), CommandError> {
        let Some(col) = self
            .target
            .planet
            .and_then(|p| g.planets[&p].colony_id)
            .and_then(|id| g.colonies.get(&id))
        else {
            return Ok(());
        };
        let e = &g.empires[&col.owner];
        let known = |key: &str| e.known_techs.contains(key);
        let electronics = |rows: &[Electronics]| {
            rows.iter()
                .rev()
                .find(|t| known(&t.tech))
                .map_or(0, |t| t.value)
        };
        let armor = c
            .equipment
            .armor
            .iter()
            .rev()
            .find(|a| known(&a.tech))
            .map_or(0, |a| a.protection);
        let beam = best_weapon(g, c, col.owner, WeaponKind::Beam, "laser_cannon")?;
        let missile = best_weapon(g, c, col.owner, WeaponKind::Missile, "nuclear_missile")?;
        let bank = |w: &Weapon, count: u16, mods: u16, ammo: u8| TacticalBank {
            fit: WeaponBank {
                weapon: w.id.clone(),
                count,
                arc: FiringArc::All,
                modifications: mods,
                ammunition: ammo,
            },
            working: count,
            selection: BankSelection::Ready,
            ready: true,
            ammunition: u32::from(ammo),
            recharge: 0,
            repeated: false,
            deployed: 0,
        };
        let surface_shield = if col.buildings.contains("barrier_shield") {
            20
        } else if col.buildings.contains("flux_shield") {
            10
        } else if col.buildings.contains("radiation_shield") {
            5
        } else {
            0
        };
        self.barrier = col.buildings.contains("barrier_shield");
        self.bio_resistance = if known("microbiotics") {
            2
        } else if known("universal_antidote") {
            4
        } else {
            1
        };
        let world = col.planet_id;
        let mut planet_banks = vec![];
        let mut batteries = vec![];
        let mut row = 1;
        for building in &col.buildings {
            let base = c
                .equipment
                .orbitals
                .iter()
                .find(|o| o.building == *building);
            let mut banks = vec![];
            let ship = CombatObject::Installation {
                colony: col.id,
                building: building.clone(),
            };
            if !ship.surface() && base.is_none() {
                continue;
            }
            let mut specials = vec![];
            let (hull, crew, plating, hp, absorb, capacity) = if let Some(o) = base {
                let space = o.space * (if known("megafluxers") { 125 } else { 100 }) / 100;
                let qty = |n: i32, per: i32| (n / per.max(1)).clamp(1, i32::from(u16::MAX)) as u16;
                banks.push(bank(beam, qty(space / 4, (beam.space * 2).max(1)), 2, 0));
                banks.push(bank(beam, qty(space / 8, beam.space), 0, 0));
                let pd = c
                    .equipment
                    .weapons
                    .iter()
                    .filter(|w| {
                        w.kind == WeaponKind::Beam
                            && w.modifications & 4 != 0
                            && (known(&w.id) || w.id == "laser_cannon")
                    })
                    .max_by_key(|w| w.max_damage)
                    .unwrap_or(beam);
                banks.push(bank(pd, qty(space / 8, (pd.space / 2).max(1)), 4, 0));
                banks.push(bank(
                    missile,
                    qty(space / 2, 40),
                    1024 | (e.modifier_mask(c, missile) & 6144),
                    20,
                ));
                for key in [
                    "heavy_armor",
                    "hard_shields",
                    "reinforced_hull",
                    "multi_phased_shields",
                    "battle_scanner",
                    "lightning_field",
                    "security_stations",
                ] {
                    if known(key) {
                        specials.push(key.to_owned())
                    }
                }
                let hull = c
                    .equipment
                    .orbitals
                    .iter()
                    .position(|v| v.building == *building)
                    .unwrap_or(0)
                    + 2;
                let raw = o.tactical_hp * (100 + armor) / 100;
                let ab = if self.nebula && !known("hard_shields") {
                    0
                } else {
                    electronics(&c.equipment.shields)
                };
                (
                    hull,
                    o.crew,
                    raw,
                    raw * (1 + 2 * i32::from(known("reinforced_hull"))),
                    ab,
                    ab * 5 * (hull as i32 + 1) * (2 + i32::from(known("multi_phased_shields"))) / 2,
                )
            } else {
                match building.as_str() {
                    "ground_batteries" => {
                        banks.push(bank(
                            beam,
                            (225 / (beam.space * 2).max(1)).max(1) as u16,
                            2,
                            0,
                        ));
                        banks.push(bank(
                            beam,
                            (75 / (beam.space / 2).max(1)).max(1) as u16,
                            4,
                            0,
                        ));
                    }
                    "missile_base" => banks.push(bank(missile, 15, 1024, 125)),
                    "fighter_garrison" => {
                        let (key, n) = if known("heavy_fighter_bays") {
                            ("heavy_fighter_bays", 2)
                        } else if known("bomber_bays") {
                            ("bomber_bays", 3)
                        } else {
                            ("fighter_bays", 5)
                        };
                        banks.push(bank(weapon(c, key)?, n * 2, 0, 1));
                    }
                    "stellar_converter" => {
                        banks.push(bank(weapon(c, "stellar_converter")?, 1, 0, 0))
                    }
                    _ => continue,
                }
                (
                    3,
                    0,
                    0,
                    101 + armor,
                    surface_shield + electronics(&c.equipment.shields),
                    0,
                )
            };
            if ship.surface() {
                let start = planet_banks.len();
                planet_banks.extend(banks);
                batteries.push(GroundBattery {
                    building: building.clone(),
                    banks: start..planet_banks.len(),
                    lost: false,
                });
                continue;
            }
            self.ships.push(BattleShip {
                id: BattleId(self.ships.len()),
                ship,
                owner: col.owner,
                name: c.buildings[building].name.clone(),
                hull,
                position: [21, row],
                facing: 4,
                movement: 0,
                speed: 0,
                offense: electronics(&c.equipment.computers)
                    + 50 * i32::from(known("battle_scanner")),
                defense: -10,
                ecm: 0,
                armor: plating,
                armor_max: plating,
                structure: hp,
                structure_max: hp,
                engines: 1,
                engines_max: 1,
                crew,
                shields: [capacity; 4],
                shield_max: capacity,
                absorption: absorb,
                banks,
                specials,
                status: TacticalStatus::Flying,
                waited: false,
                reserved: false,
                defensive_range: 0,
                systems: TacticalSystems {
                    ground: GroundStats::new(c, e, true),
                    telepathic: e.race(c).trait_levels[25] == 1,
                    ..Default::default()
                },
            });
            row += 2;
        }
        let width = [3, 4, 6, 7, 8][g.planets[&world].size as usize];
        let durability = 100 + armor;
        let durability_pool = (batteries.len() as i32 * durability).max(1);
        self.ships.push(BattleShip {
            id: BattleId(self.ships.len()),
            ship: CombatObject::Planet { world },
            owner: col.owner,
            name: g.planet_name(world, false),
            hull: 3,
            position: [0, 0],
            facing: 0,
            movement: 0,
            speed: 0,
            offense: electronics(&c.equipment.computers),
            defense: -20,
            ecm: 0,
            armor: 0,
            armor_max: 0,
            structure: durability_pool,
            structure_max: durability_pool,
            engines: 1,
            engines_max: 1,
            crew: 0,
            shields: [surface_shield; 4],
            shield_max: surface_shield,
            absorption: surface_shield + electronics(&c.equipment.shields),
            banks: planet_banks,
            specials: vec![],
            status: TacticalStatus::Flying,
            waited: false,
            reserved: false,
            defensive_range: 0,
            systems: TacticalSystems {
                planet: Some(PlanetaryDefenses {
                    colony: col.id,
                    width,
                    batteries,
                    durability,
                    damage: 0,
                    surface_damage: 0,
                    conventional_hits: 0,
                    population: col.residents.len() as i32,
                    surface_shield,
                }),
                ..Default::default()
            },
        });
        self.size[1] = self.size[1].max(row + 1);
        Ok(())
    }
    pub(super) fn hit_planet(&mut self, rng: &mut SimRng, id: BattleId, amount: i32, flags: u16) {
        let ship = &mut self.ships[id.0];
        let planet = ship
            .systems
            .planet
            .as_mut()
            .expect("checked planetary target");
        if flags & 8 != 0 {
            return;
        }
        let mut eligible: Vec<_> = planet
            .batteries
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.lost)
            .map(|(i, _)| i)
            .collect();
        let factor = if flags & 32 != 0 { 2 } else { 1 };
        if eligible.is_empty() {
            planet.surface_damage += (amount - planet.surface_shield).max(0) * factor;
            if planet.surface_damage > 100 {
                planet.conventional_hits += (planet.surface_damage / 100) as u32;
                planet.surface_damage %= 100;
            }
        } else {
            planet.damage += (amount - ship.absorption).max(0) * factor;
            if planet.damage > planet.durability {
                let losses = (planet.damage / planet.durability) as usize;
                planet.damage %= planet.durability;
                for _ in 0..losses.min(eligible.len()) {
                    let idx = eligible.remove(rng.index(eligible.len()));
                    let battery = &mut planet.batteries[idx];
                    battery.lost = true;
                    for bank in &mut ship.banks[battery.banks.clone()] {
                        bank.working = 0;
                        bank.ready = false;
                    }
                }
            }
            ship.structure = (eligible.len() as i32 * planet.durability - planet.damage).max(0);
        }
    }
    pub(crate) fn apply_net(&mut self, g: &mut GameState, c: &ContentRegistry) {
        if !self
            .target
            .planet
            .and_then(|p| g.planets[&p].colony_id)
            .is_some_and(|id| g.colonies[&id].buildings.contains("artemis_system_net"))
        {
            return;
        }
        for i in 0..self.ships.len() {
            let s = &mut self.ships[i];
            if s.owner != self.target.attacker
                || roll(&mut g.rng, 100) > c.equipment.classes[s.hull].net_chance
            {
                continue;
            }
            s.shields = [0; 4];
            let cell = s.position;
            let limit = 149 + roll(&mut g.rng, 401);
            for _ in (0..limit).step_by(20) {
                if !self.ships[i].live() {
                    break;
                }
                self.strike(&mut g.rng, BattleId(i), cell, 20, 0, 0);
            }
            self.ships[i].shields = [self.ships[i].shield_max; 4];
        }
        self.begin_pass(false);
    }
}

impl TacticalBattle {
    pub(crate) fn surface_bombardment(
        &self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        shield: i32,
    ) -> Result<(u32, u32), CommandError> {
        let mut ships: Vec<_> = self
            .ships
            .iter()
            .filter(|s| s.owner == self.target.attacker && s.ship.ship_id().is_some())
            .collect();
        ships.sort_by_key(|s| std::cmp::Reverse(s.hull));
        let mut damage = 0i32;
        let mut bio = 0;
        for turn in 0..10 {
            for &ship in &ships {
                for bank in &ship.banks {
                    let w = weapon(c, &bank.fit.weapon)?;
                    let mods = bank.fit.modifications;
                    let mut count = u32::from(bank.working);
                    let beam = BeamShot::new(c, w, mods, ship, -10, 0);
                    match w.kind {
                        WeaponKind::Beam => count *= beam.shots,
                        WeaponKind::Missile if turn < bank.ammunition => {
                            count *= if mods & 512 != 0 { 4 } else { 1 }
                        }
                        WeaponKind::Torpedo if turn % 2 == 0 => {}
                        WeaponKind::Bomb => {}
                        WeaponKind::Device if w.id == "stellar_converter" => count *= 4,
                        // In the original ten-round surface caller reload exhausts the
                        // one-shot craft ammunition before the launch is admitted.
                        _ => continue,
                    }
                    for _ in 0..count {
                        let power =
                            match w.kind {
                                WeaponKind::Beam => {
                                    let Some(n) = beam.damage(rng) else { continue };
                                    n
                                }
                                WeaponKind::Bomb => w.min_damage
                                    + rng.index((w.max_damage - w.min_damage + 1).max(1) as usize)
                                        as i32,
                                _ => w.max_damage * (2 + i32::from(mods & 16384 != 0)) / 2,
                            };
                        if w.flags & 128 != 0 {
                            if !self.barrier && roll(rng, 100) <= power / self.bio_resistance.max(1)
                            {
                                bio += 1;
                            }
                        } else if w.flags & 8 == 0 {
                            damage = damage
                                .saturating_add(
                                    (power - shield).max(0) * (1 + i32::from(w.flags & 32 != 0)),
                                )
                                .min(32000);
                        }
                    }
                }
            }
        }
        Ok(((damage / 100) as u32, bio))
    }
}
