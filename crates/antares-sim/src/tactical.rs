//! Tactical combat has its own clock. Physical ships remain on the strategic map
//! until the result transaction writes back damage, crew and fleet membership.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
mod installations;
mod systems;
use installations::best_weapon;

pub const DIRECTIONS: [[i32; 2]; 8] = [
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
    [-1, -1],
    [0, -1],
    [1, -1],
];
pub type Cell = [i32; 2];
pub fn cell_range(a: Cell, b: Cell) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}
pub fn heading(a: Cell, b: Cell) -> u8 {
    let [x, y] = [b[0] - a[0], b[1] - a[1]];
    let d = if x.abs() * 2 < y.abs() {
        [0, y.signum()]
    } else if y.abs() * 2 < x.abs() {
        [x.signum(), 0]
    } else {
        [x.signum(), y.signum()]
    };
    DIRECTIONS.iter().position(|v| *v == d).unwrap_or(0) as u8
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleWear {
    pub crew: Option<u16>,
    pub engine_damage: i32,
    pub banks: Vec<u16>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub struct BattleId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TacticalStatus {
    Flying,
    Withdrawing,
    Escaped,
    Destroyed,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalBank {
    pub fit: WeaponBank,
    pub working: u16,
    pub ready: bool,
    #[serde(default)]
    pub deployed: u16,
    #[serde(default)]
    pub repeated: bool,
    pub ammunition: u32,
    pub recharge: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CombatObject {
    Ship(ShipId),
    Installation { colony: ColonyId, building: String },
}
impl CombatObject {
    pub fn ship_id(&self) -> Option<ShipId> {
        if let Self::Ship(id) = self {
            Some(*id)
        } else {
            None
        }
    }
    pub fn surface(&self) -> bool {
        matches!(self, Self::Installation { building, .. } if matches!(building.as_str(), "missile_base" | "fighter_garrison" | "ground_batteries" | "stellar_converter"))
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalSystems {
    #[serde(default)]
    pub engineer: i32,
    #[serde(default)]
    pub ordnance: i32,
    #[serde(default)]
    pub pilot: i32,
    #[serde(default)]
    pub security: i32,
    #[serde(default)]
    pub tactics: i32,
    pub ground: GroundStats,
    pub guidance: bool,
    pub scan: i32,
    pub drive_bonus: i32,
    pub craft_armor: i32,
    pub telepathic: bool,
    pub crew_bonus: i32,
    pub boarded: bool,
    pub captured: bool,
    #[serde(default)]
    pub monster: Option<String>,
    pub previous_owner: Option<EmpireId>,
    pub tractor: Option<BattleId>,
    pub stasis: Option<BattleId>,
    pub gravity_source: Option<BattleId>,
    pub gravity_turns: u8,
    pub web: i32,
    pub energy: i32,
    pub cloaked: bool,
    pub cloak_delay: u8,
    pub displaced: bool,
    pub tractor_load: u32,
    pub tractored: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleShip {
    #[serde(default)]
    pub systems: TacticalSystems,
    pub id: BattleId,
    pub ship: CombatObject,
    pub owner: EmpireId,
    pub name: String,
    pub hull: usize,
    pub position: Cell,
    pub facing: u8,
    pub movement: i32,
    pub speed: i32,
    pub offense: i32,
    pub defense: i32,
    pub ecm: i32,
    pub armor: i32,
    pub armor_max: i32,
    pub structure: i32,
    pub structure_max: i32,
    pub engines: i32,
    pub engines_max: i32,
    pub crew: u16,
    pub shields: [i32; 4],
    pub shield_max: i32,
    pub absorption: i32,
    pub banks: Vec<TacticalBank>,
    pub specials: Vec<String>,
    pub status: TacticalStatus,
    pub waited: bool,
    pub reserved: bool,
}
impl BattleShip {
    pub fn live(&self) -> bool {
        matches!(
            self.status,
            TacticalStatus::Flying | TacticalStatus::Withdrawing
        )
    }
    pub fn has(&self, id: &str) -> bool {
        self.specials.iter().any(|s| s == id)
    }
    pub fn current_speed(&self) -> i32 {
        {
            let half = self.engines_max / 2;
            let speed =
                (self.speed * (self.engines - half) / (self.engines_max - half).max(1)).max(0);
            let mass = self.hull as i32 + 1;
            speed - speed * self.systems.tractor_load.min(mass as u32) as i32 / mass
        }
    }
    pub fn initiative(&self) -> i32 {
        self.current_speed() + self.offense / 10 + self.systems.tactics
    }
    pub fn face_hit(&self, from: Cell) -> usize {
        usize::from((heading(self.position, from) + 9 - self.facing) % 8) / 2
    }
    fn defenses_from(&self, from: Cell) -> [i32; 3] {
        [
            self.shields[self.face_hit(from)],
            self.armor,
            self.structure,
        ]
    }
    fn ready(&mut self) {
        self.systems.boarded = false;
        self.systems.displaced = false;
        self.movement = self.current_speed();
        self.reserved = false;
        self.waited = false;
        for b in &mut self.banks {
            b.repeated = false;
            b.ready = b.working > 0 && b.recharge == 0;
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projectile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intercepting: Option<u32>,
    #[serde(default)]
    pub launched_by: Option<EmpireId>,
    #[serde(default)]
    pub craft: bool,
    #[serde(default)]
    pub guided: bool,
    #[serde(default)]
    pub bay: usize,
    #[serde(default)]
    pub returning: bool,
    #[serde(default)]
    pub passes: u8,
    pub id: u32,
    pub source: BattleId,
    pub target: BattleId,
    pub position: Cell,
    pub weapon: String,
    pub count: u16,
    pub mods: u16,
    pub turns: u32,
    #[serde(default)]
    pub traveled: i32,
    #[serde(default)]
    pub damage: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleEffect {
    #[serde(default)]
    pub sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hits: Option<u32>,
    pub from: Cell,
    pub to: Cell,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatCue {
    Weapon(String),
    Shield,
    Impact,
    Boarding,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalBattle {
    #[serde(default)]
    pub antares_planet: Option<Cell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) cues: Vec<CombatCue>,
    #[serde(default)]
    pub bio_losses: u32,
    #[serde(default)]
    barrier: bool,
    #[serde(default)]
    bio_resistance: i32,
    #[serde(default)]
    craft_beams: [String; 2],
    #[serde(default)]
    craft_bombs: [String; 2],

    pub target: BattleTarget,
    pub size: Cell,
    pub round: u32,
    pub initiative: bool,
    pub nebula: bool,
    pub ships: Vec<BattleShip>,
    pub projectiles: Vec<Projectile>,
    pub order: VecDeque<BattleId>,
    pub effects: VecDeque<BattleEffect>,
    next_projectile: u32,
    extra: bool,
    retreat: [Option<StarId>; 2],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Maneuver {
    Turn(i8),
    Move(Cell),
    Fire {
        banks: Vec<usize>,
        target: BattleId,
    },
    Intercept {
        bank: usize,
        projectile: u32,
    },
    Wait,
    Done,
    Retreat,
    Board {
        target: BattleId,
        party: u16,
        raid: bool,
    },
    Release,
    SelfDestruct,
    Teleport(Cell),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TacticalCommand {
    Order { ship: BattleId, action: Maneuver },
    Pilot,
    Finish,
}
fn error(msg: &'static str) -> CommandError {
    CommandError::Order(msg)
}
pub(crate) fn weapon<'a>(c: &'a ContentRegistry, id: &str) -> Result<&'a Weapon, CommandError> {
    c.equipment
        .weapons
        .iter()
        .find(|w| w.id == id)
        .ok_or_else(|| missing("weapon", id))
}
impl TacticalBattle {
    pub(crate) fn deploy(
        g: &GameState,
        c: &ContentRegistry,
        t: BattleTarget,
        initiative: bool,
    ) -> Result<Self, CommandError> {
        let mut ships = vec![];
        let mut rows = [0_i32; 2];
        let nebula = !g.is_antares(t) && g.in_nebula(t.star);
        let defenders = g.defending_fleets(t).flat_map(|f| f.ships.iter().copied());
        let combatants: Vec<_> = g.fleets[&t.fleet]
            .ships
            .iter()
            .copied()
            .chain(defenders)
            .collect();
        let best = |owner, bit| {
            combatants
                .iter()
                .filter(|s| g.ships[s].owner == owner)
                .map(|s| g.local_skill(c, owner, OfficerPost::Ship(*s), bit))
                .max()
                .unwrap_or(0)
        };
        let troops = |owner| {
            combatants
                .iter()
                .map(|s| g.ground_officer(c, owner, OfficerPost::Ship(*s)))
                .max()
                .unwrap_or(0)
        };
        for &id in &combatants {
            let s = &g.ships[&id];
            let Some(f) = &s.fitted else { continue };
            let hull = c
                .equipment
                .classes
                .iter()
                .position(|h| h.id == f.fit.hull)
                .ok_or_else(|| missing("combat hull", &f.fit.hull))?;
            let h = &c.equipment.classes[hull];
            let q = &f.quote;
            let has = |id: &str| f.fit.specials.iter().any(|s| s == id);
            let absorb = if nebula && !has("hard_shields") {
                0
            } else {
                q.absorption
            };
            let max = 5
                * (hull as i32 + 1 + i32::from(hull == 5))
                * absorb
                * (2 + i32::from(has("multi_phased_shields")))
                / 2;
            let side = usize::from(s.owner != t.attacker);
            let y = rows[side] * 2 + 2;
            rows[side] += 1;
            let rank = c
                .equipment
                .strength
                .crew_thresholds
                .iter()
                .filter(|&&n| s.crew_experience >= n)
                .count();
            let crew_bonus = c.equipment.strength.crew_attack
                [(rank + usize::from(g.empires[&s.owner].race(c).warlord)).min(4)];
            let unit = BattleShip {
                id: BattleId(ships.len()),
                ship: CombatObject::Ship(id),
                systems: TacticalSystems {
                    ground: {
                        let mut ground = GroundStats::new(c, &g.empires[&s.owner], false);
                        ground.race += troops(s.owner);
                        ground
                    },
                    engineer: best(s.owner, 0),
                    ordnance: best(s.owner, 10),
                    pilot: best(s.owner, 2),
                    security: g.local_skill(c, s.owner, OfficerPost::Ship(id), 12),
                    tactics: g.local_skill(c, s.owner, OfficerPost::System(t.star), 16),
                    guidance: g.empires[&s.owner]
                        .known_techs
                        .contains("dauntless_guidance_system"),
                    scan: ["space_scanner", "tachyon_scanner", "sub_space_scanner"]
                        .into_iter()
                        .zip([20, 40, 70])
                        .filter(|(k, _)| g.empires[&s.owner].known_techs.contains(*k))
                        .map(|(_, n)| n)
                        .max()
                        .unwrap_or(0),
                    drive_bonus: (c
                        .equipment
                        .drives
                        .iter()
                        .position(|d| d.tech == q.drive)
                        .unwrap_or(1) as i32
                        - 1)
                        * 2,
                    craft_armor: c
                        .equipment
                        .armor
                        .iter()
                        .find(|a| a.tech == q.armor)
                        .map_or(0, |a| a.protection),
                    crew_bonus: (rank as i32 * 5).min(20),
                    telepathic: g.empires[&s.owner].race(c).trait_levels[25] == 1,
                    cloaked: has("cloaking_device") || has("phasing_cloak"),
                    ..Default::default()
                },
                owner: s.owner,
                name: s.name.clone(),
                hull,
                position: [if side == 0 { 3 } else { 19 }, y],
                facing: if side == 0 { 0 } else { 4 },
                movement: 0,
                speed: q.combat_speed,
                offense: q.attack + crew_bonus + s.captain_attack + best(s.owner, 14),
                defense: q.defense + crew_bonus + best(s.owner, 6),
                ecm: q.missile_defense,
                armor: (q.plating - s.armor_damage as i32).max(0),
                armor_max: q.plating,
                structure: (q.structure - s.structure_damage as i32).max(1),
                structure_max: q.structure,
                engines: (h.engines - s.battle_wear.engine_damage).max(0),
                engines_max: h.engines,
                crew: s
                    .battle_wear
                    .crew
                    .unwrap_or(h.crew * (1 + u16::from(has("troop_pods")))),
                shields: [max; 4],
                shield_max: max,
                absorption: absorb,
                banks: f
                    .fit
                    .banks
                    .iter()
                    .enumerate()
                    .map(|(i, b)| TacticalBank {
                        fit: b.clone(),
                        working: b
                            .count
                            .saturating_sub(s.battle_wear.banks.get(i).copied().unwrap_or(0)),
                        ready: true,
                        deployed: 0,
                        repeated: false,
                        ammunition: if weapon(c, &b.weapon)
                            .is_ok_and(|w| w.kind == WeaponKind::Bomb)
                        {
                            10
                        } else {
                            weapon(c, &b.weapon).map_or(u32::from(b.ammunition), |w| {
                                if w.rounds_per_launcher > 0 {
                                    u32::from(b.count) * u32::from(w.rounds_per_launcher)
                                } else {
                                    u32::from(b.ammunition)
                                }
                            })
                        },
                        recharge: 0,
                    })
                    .collect(),
                specials: f.fit.specials.clone(),
                status: TacticalStatus::Flying,
                waited: false,
                reserved: false,
            };
            let mut unit = unit;
            if let Some(force) = g.monsters.forces.get(&s.owner)
                && !matches!(force.kind.as_str(), "antaran_raid" | "antares_defense")
            {
                unit.crew = s.battle_wear.crew.unwrap_or(255);
                unit.systems.monster = Some(force.kind.clone());
            }
            ships.push(unit);
        }
        let armament = |kind, fallback| -> Result<[String; 2], CommandError> {
            Ok([
                best_weapon(g, c, t.attacker, kind, fallback)?.id.clone(),
                best_weapon(g, c, t.defender, kind, fallback)?.id.clone(),
            ])
        };
        let mut b = Self {
            target: t,
            antares_planet: g
                .is_antares(t)
                .then_some([21, (rows[0].max(rows[1]) + 2).max(7)]),
            bio_losses: 0,
            barrier: false,
            bio_resistance: 1,
            craft_beams: armament(WeaponKind::Beam, "laser_cannon")?,
            craft_bombs: armament(WeaponKind::Bomb, "nuclear_bomb")?,
            size: [23, (rows[0].max(rows[1]) * 2 + 4).max(14)],
            round: 1,
            initiative,
            nebula,
            ships,
            projectiles: vec![],
            order: VecDeque::new(),
            cues: vec![],
            effects: VecDeque::new(),
            extra: false,
            next_projectile: 0,
            retreat: [
                if g.is_antares(t) {
                    Some(t.star)
                } else {
                    g.retreat_destination(t.attacker, t.star)
                },
                g.retreat_destination(t.defender, t.star),
            ],
        };
        if let Some(p) = b.antares_planet
            && let Some(e) = &g.antarans.expedition
            && let Some(fortress) = b
                .ships
                .iter_mut()
                .find(|s| s.ship.ship_id() == Some(e.fortress))
        {
            fortress.position = [p[0] - 1, p[1]];
        }
        b.deploy_installations(g, c)?;
        b.begin_pass(false);
        Ok(b)
    }
    fn begin_pass(&mut self, extra: bool) {
        self.extra = extra;
        let mut ids: Vec<_> = self
            .ships
            .iter()
            .filter(|s| {
                s.live() && !s.systems.captured && (!extra || s.has("time_warp_facilitator"))
            })
            .map(|s| s.id)
            .collect();
        if self.initiative {
            ids.sort_by_key(|id| std::cmp::Reverse(self.ships[id.0].initiative()))
        } else {
            ids.sort_by_key(|id| self.ships[id.0].owner != self.target.attacker)
        }
        for id in &ids {
            self.ships[id.0].ready()
        }
        self.order = ids.into();
    }
    pub fn active(&self) -> Option<&BattleShip> {
        self.order.front().and_then(|i| self.ships.get(i.0))
    }
    pub fn winner(&self) -> Option<EmpireId> {
        let holds = |side| {
            self.ships
                .iter()
                .any(|s| s.owner == side && s.live() && !s.systems.captured)
        };
        if !holds(self.target.attacker) {
            Some(self.target.defender)
        } else if !holds(self.target.defender) {
            Some(self.target.attacker)
        } else if self.round > 50 {
            Some(self.target.defender)
        } else {
            None
        }
    }
    fn effect(&mut self, from: Cell, to: Cell, text: String) {
        if self.effects.len() >= 30 {
            self.effects.pop_front();
        }
        let sequence = self
            .effects
            .back()
            .map_or(1, |last| last.sequence.saturating_add(1));
        self.effects.push_back(BattleEffect {
            sequence,
            hits: None,
            from,
            to,
            text,
        });
    }
    fn impact(&mut self, from: Cell, target: BattleId, weapon: &str, hits: u32, before: [i32; 3]) {
        let ship = &self.ships[target.0];
        let after = ship.defenses_from(from);
        let face = ["front", "right", "aft", "left"][ship.face_hit(from)];
        let mut result = format!(
            "{} · {} · {}",
            weapon.replace('_', " "),
            ship.name,
            if hits == 0 {
                "Miss".into()
            } else {
                format!("{hits} hit{}", if hits == 1 { "" } else { "s" })
            }
        );
        for (i, label) in [format!("{face} shield"), "armor".into(), "structure".into()]
            .iter()
            .enumerate()
        {
            if before[i] != after[i] {
                result.push_str(&format!(" · {label} {} → {}", before[i], after[i]));
            }
        }
        self.effect(from, ship.position, result);
        if let Some(effect) = self.effects.back_mut() {
            effect.hits = Some(hits);
        }
    }
    pub fn inspect_fire(
        &self,
        c: &ContentRegistry,
        source: BattleId,
        bank: usize,
        target: BattleId,
    ) -> Result<(), CommandError> {
        let s = self
            .ships
            .get(source.0)
            .ok_or(error("Unknown firing ship"))?;
        let t = self
            .ships
            .get(target.0)
            .filter(|u| u.live() && u.owner != s.owner)
            .ok_or(error("Select a surviving enemy target"))?;
        let b = s.banks.get(bank).ok_or(error("Unknown weapon bank"))?;
        let w = weapon(c, &b.fit.weapon)?;
        if self.in_stasis(t.id)
            || (t.systems.cloaked
                && t.has("phasing_cloak")
                && cell_range(s.position, t.position) > 1)
        {
            return Err(error("Target is phased or in stasis"));
        }
        if !s.live() || !b.ready || b.working == 0 || b.recharge > 0 {
            return Err(error("Bank unavailable"));
        }
        let relative = (heading(s.position, t.position) + 8 - s.facing) % 8;
        let arc = match b.fit.arc {
            FiringArc::All => true,
            FiringArc::Forward => matches!(relative, 0 | 1 | 7),
            FiringArc::ForwardExtended => matches!(relative, 0..=2 | 6..=7),
            FiringArc::AftExtended => (2..=6).contains(&relative),
            FiringArc::Right => (1..=3).contains(&relative),
            FiringArc::Aft => (3..=5).contains(&relative),
            FiringArc::Left => (5..=7).contains(&relative),
        };
        if !arc {
            return Err(error("Outside firing arc"));
        }
        let range = cell_range(s.position, t.position);
        match w.kind {
            WeaponKind::Beam if effective_range(range, b.fit.modifications) > 8 => {
                Err(error("Beyond beam range"))
            }
            WeaponKind::Missile if b.ammunition == 0 => Err(error("Magazine empty")),
            WeaponKind::Torpedo if w.id == "proton_torpedoes" && range > 8 => {
                Err(error("Beyond torpedo range"))
            }
            WeaponKind::Beam | WeaponKind::Missile | WeaponKind::Torpedo => Ok(()),
            WeaponKind::Bomb
                if t.ship.surface()
                    && range <= if s.has("transporters") { 4 } else { 1 }
                    && b.ammunition > 0 =>
            {
                Ok(())
            }
            WeaponKind::Craft
                if b.deployed < b.working.saturating_mul(4)
                    && (w.id != "assault_shuttles" || !t.ship.surface()) =>
            {
                Ok(())
            }
            WeaponKind::Device if self.device_in_range(w, s, t, range) => Ok(()),
            _ => Err(error("Invalid target, range, or depleted bank")),
        }
    }
    pub fn open_cell(&self, p: Cell) -> bool {
        p[0] >= 0
            && p[1] >= 0
            && p[0] < self.size[0]
            && p[1] < self.size[1]
            && !self.antares_planet.is_some_and(|center| {
                (center[0]..center[0] + 2).contains(&p[0]) && p[1].abs_diff(center[1]) <= 1
            })
            && self.ships.iter().all(|s| !s.live() || s.position != p)
    }
    pub fn can_retreat(&self, s: &BattleShip) -> bool {
        s.ship.ship_id().is_some()
            && s.engines > 0
            && !s.systems.tractored
            && self.retreat[usize::from(s.owner != self.target.attacker)].is_some()
            && !self
                .ships
                .iter()
                .any(|e| e.live() && e.owner != s.owner && e.has("warp_dissipater"))
    }
    pub(crate) fn act(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        id: BattleId,
        action: Maneuver,
    ) -> Result<(), CommandError> {
        if self.order.front() != Some(&id) || self.winner().is_some() {
            return Err(error("That ship is not active"));
        }
        let s = &self.ships[id.0];
        let from = s.position;
        match action {
            Maneuver::Turn(step) => {
                if !matches!(step, -1 | 1) || s.movement < 1 {
                    return Err(error("Turning requires one movement point"));
                }
                let s = &mut self.ships[id.0];
                s.facing = (s.facing as i8 + step).rem_euclid(8) as u8;
                s.movement -= 1;
                self.reaction(c, rng, id)?;
            }
            Maneuver::Move(to) => {
                let d = DIRECTIONS[s.facing as usize];
                let dist = cell_range(from, to);
                if dist == 0
                    || dist > s.movement
                    || [from[0] + d[0] * dist, from[1] + d[1] * dist] != to
                {
                    return Err(error("Choose a cell ahead within remaining movement"));
                }
                if !(1..=dist).all(|n| self.open_cell([from[0] + d[0] * n, from[1] + d[1] * n])) {
                    return Err(error("Course obstructed"));
                }
                for _ in 0..dist {
                    let s = &mut self.ships[id.0];
                    if !s.live() || s.movement == 0 {
                        break;
                    }
                    s.position = [s.position[0] + d[0], s.position[1] + d[1]];
                    s.movement -= 1;
                    self.reaction(c, rng, id)?;
                }
            }
            Maneuver::Fire { banks, target } => {
                if banks.is_empty()
                    || banks
                        .iter()
                        .copied()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                        != banks.len()
                {
                    return Err(error("Select distinct ready banks"));
                }
                for &b in &banks {
                    self.inspect_fire(c, id, b, target)?;
                }
                for b in banks {
                    if !self.ships[target.0].live() || !self.ships[id.0].live() {
                        break;
                    }
                    self.fire(c, rng, id, b, target)?;
                }
            }
            Maneuver::Intercept { bank, projectile } => {
                self.intercept(c, rng, id, bank, projectile)?;
            }
            Maneuver::Board {
                target,
                party,
                raid,
            } => {
                self.board(rng, id, target, party, raid)?;
            }
            Maneuver::Release => {
                let s = &mut self.ships[id.0];
                if s.systems.tractor.is_none() && s.systems.stasis.is_none() {
                    return Err(error("No sustained link to release"));
                }
                s.systems.tractor = None;
                s.systems.stasis = None;
            }
            Maneuver::SelfDestruct => {
                if s.ship.ship_id().is_none() {
                    return Err(error("Select a ship to scuttle"));
                }
                self.destroy(rng, id);
            }
            Maneuver::Teleport(to) => {
                if !(s.has("sub_space_teleporter") || s.has("phase_shifter"))
                    || s.systems.displaced
                    || !self.open_cell(to)
                    || s.movement < 1
                    || cell_range(from, to)
                        > if s.has("sub_space_teleporter") {
                            self.size[0].max(self.size[1])
                        } else {
                            s.movement
                        }
                {
                    return Err(error("Destination outside legal displacement range"));
                }
                let s = &mut self.ships[id.0];
                s.position = to;
                s.systems.displaced = true;
                self.reaction(c, rng, id)?;
            }
            Maneuver::Wait => {
                if s.waited || self.order.len() < 2 {
                    return Err(error("No remaining activation to wait for"));
                }
                self.ships[id.0].waited = true;
                self.order.pop_front();
                self.order.push_back(id);
            }
            Maneuver::Done => {
                self.ships[id.0].reserved = s.movement > 0;
                self.order.pop_front();
            }
            Maneuver::Retreat => {
                if !self.can_retreat(s) {
                    return Err(error(
                        "Retreat needs working engines, a clear warp field and a friendly destination",
                    ));
                }
                self.ships[id.0].status = TacticalStatus::Withdrawing;
                self.order.pop_front();
                self.effect(
                    from,
                    from,
                    format!("{} preparing to withdraw", self.ships[id.0].name),
                );
            }
        }
        self.advance(c, rng)
    }
    fn advance(&mut self, c: &ContentRegistry, rng: &mut SimRng) -> Result<(), CommandError> {
        loop {
            self.refresh_links();
            self.order.retain(|id| {
                self.ships[id.0].live()
                    && !self.ships[id.0].systems.captured
                    && !self.ships.iter().any(|s| s.systems.stasis == Some(*id))
            });

            if self.winner().is_some() {
                return Ok(());
            }
            if let Some(&id) = self.order.front() {
                if self.ships[id.0].status != TacticalStatus::Withdrawing {
                    return Ok(());
                }
                self.order.pop_front();
                let s = &mut self.ships[id.0];
                s.status = TacticalStatus::Escaped;
                let (pos, name) = (s.position, s.name.clone());
                self.effect(pos, pos, format!("{name} withdrew"));
                continue;
            }
            if !self.extra {
                self.begin_pass(true);
                continue;
            }
            self.sustained_damage(rng);
            self.fly_projectiles(c, rng)?;
            self.round += 1;
            for s in &mut self.ships {
                let mut budget = s.shield_max
                    * (if s.has("shield_capacitors") { 100 } else { 30 } + s.systems.engineer)
                    / 100;
                while budget > 0 && s.shields.iter().any(|f| *f < s.shield_max) {
                    for f in &mut s.shields {
                        if *f < s.shield_max && budget > 0 {
                            *f += 1;
                            budget -= 1;
                        }
                    }
                }
                for b in &mut s.banks {
                    b.recharge = b.recharge.saturating_sub(1);
                }
            }
            self.begin_pass(false);
        }
    }
    fn reaction(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        target: BattleId,
    ) -> Result<(), CommandError> {
        for i in 0..self.ships.len() {
            if !self.ships[target.0].live() {
                break;
            }
            let s = &self.ships[i];
            if !s.reserved || s.owner == self.ships[target.0].owner {
                continue;
            }
            let banks: Vec<_> = s
                .banks
                .iter()
                .enumerate()
                .filter(|(n, b)| {
                    weapon(c, &b.fit.weapon).is_ok_and(|w| w.kind == WeaponKind::Beam)
                        && self.inspect_fire(c, s.id, *n, target).is_ok()
                })
                .map(|(n, _)| n)
                .collect();
            for n in banks {
                if !self.ships[target.0].live() {
                    break;
                }
                self.fire(c, rng, BattleId(i), n, target)?;
            }
        }
        Ok(())
    }
    fn fire(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        source: BattleId,
        bank: usize,
        target: BattleId,
    ) -> Result<(), CommandError> {
        let s = &mut self.ships[source.0];
        let repeat_beam = s.has("hyper_x_capacitors");
        let repeat_missile = s.has("fast_missile_racks");
        let analyzer = s.has("structural_analyzer");
        let achilles = s.has("achilles_targeting_unit");
        s.systems.cloaked = false;
        s.systems.cloak_delay = 1;
        let energy = std::mem::take(&mut s.systems.energy);
        if energy > 0 && cell_range(s.position, self.ships[target.0].position) < 8 {
            self.strike(rng, target, self.ships[source.0].position, energy, 0, 0);
            if !self.ships[target.0].live() {
                return Ok(());
            }
        }
        let s = &mut self.ships[source.0];
        let b = &mut s.banks[bank];
        let w = weapon(c, &b.fit.weapon)?;
        self.cues.push(CombatCue::Weapon(w.id.clone()));
        let (count, mods, from) = (b.working, b.fit.modifications, s.position);
        b.ready = !b.repeated
            && (repeat_beam && w.kind == WeaponKind::Beam
                || repeat_missile && w.kind == WeaponKind::Missile);
        b.repeated = true;
        if matches!(
            w.kind,
            WeaponKind::Missile | WeaponKind::Torpedo | WeaponKind::Craft
        ) {
            if w.kind == WeaponKind::Missile {
                b.ammunition = b.ammunition.saturating_sub(1)
            } else if w.kind == WeaponKind::Torpedo {
                b.recharge = 2
            }
            let count = if w.kind == WeaponKind::Craft {
                let n = b.working.saturating_mul(4).saturating_sub(b.deployed);
                b.deployed += n;
                n
            } else {
                count
            };
            self.projectiles.push(Projectile {
                intercepting: None,
                id: self.next_projectile,
                source,
                target,
                launched_by: Some(s.owner),
                craft: w.kind == WeaponKind::Craft,
                guided: s.systems.guidance,
                returning: false,
                passes: 0,
                bay: bank,
                position: from,
                weapon: w.id.clone(),
                count,
                mods,
                turns: 0,
                traveled: 0,
                damage: 0,
            });
            self.next_projectile += 1;
            self.effect(
                from,
                from,
                format!(
                    "{} launched {} × {}",
                    self.ships[source.0].name, count, w.id
                ),
            );
            return Ok(());
        }
        if matches!(w.kind, WeaponKind::Device | WeaponKind::Bomb) {
            if w.kind == WeaponKind::Bomb {
                b.ammunition = b.ammunition.saturating_sub(1);
            }
            self.device_attack(rng, w, source, target, count);
            return Ok(());
        }
        let to = self.ships[target.0].position;
        let before = self.ships[target.0].defenses_from(from);
        let profile = BeamShot::new(
            c,
            w,
            mods,
            &self.ships[source.0],
            self.ships[target.0].defense,
            cell_range(from, to),
        );
        let mut hits = 0;
        for _ in 0..u32::from(count) * (profile.shots) {
            if !self.ships[target.0].live() {
                break;
            }
            let Some(damage) = profile.damage(rng) else {
                continue;
            };
            if self.ships[target.0].has("displacement_device") && roll(rng, 100) <= 30
                || self.ships[target.0].systems.cloaked && roll(rng, 100) <= 50
            {
                continue;
            }
            if self.ships[target.0].has("reflection_field") && roll(rng, 100) <= 50 {
                self.beam_strike(rng, source, to, damage, profile.mods, w.flags);
            } else {
                self.beam_strike(
                    rng,
                    target,
                    from,
                    damage * if analyzer { 2 } else { 1 },
                    profile.mods | if achilles { 8 } else { 0 },
                    w.flags,
                );
            }
            hits += 1;
        }
        if w.id == "npc_weapon_42" && self.ships[target.0].live() && self.ships[target.0].crew == 0
        {
            let owner = self.ships[source.0].owner;
            let t = &mut self.ships[target.0];
            if t.owner != owner && t.ship.ship_id().is_some() {
                t.systems.previous_owner = Some(t.owner);
                t.owner = owner;
            }
        }
        self.impact(from, target, &w.id, hits, before);
        Ok(())
    }
    fn beam_strike(
        &mut self,
        rng: &mut SimRng,
        target: BattleId,
        from: Cell,
        damage: i32,
        mods: u16,
        flags: u16,
    ) {
        let before = self.ships[target.0].armor + self.ships[target.0].structure;
        let index = self.cues.len();
        self.strike(rng, target, from, damage, mods, flags);
        if self.ships[target.0].armor + self.ships[target.0].structure < before {
            self.cues.insert(index, CombatCue::Impact);
        }
    }
    fn strike(
        &mut self,
        rng: &mut SimRng,
        target: BattleId,
        from: Cell,
        damage: i32,
        mods: u16,
        flags: u16,
    ) {
        let face = self.ships[target.0].face_hit(from);
        for n in 0..if mods & 256 != 0 { 4 } else { 1 } {
            let s = &mut self.ships[target.0];
            if !s.live() {
                break;
            }
            let face = (face + n) % 4;
            let mut left = damage;
            if s.has("energy_absorber") {
                let divert = (left / 4).max(1).min(left);
                left -= divert;
                s.systems.energy += divert;
            }
            if s.has("damper_field") {
                left /= 4;
            }
            if mods & 64 == 0 || s.has("hard_shields") {
                left = (left
                    - s.absorption
                    - 3 * i32::from(s.has("hard_shields") && s.absorption > 0))
                .max(0);
                let absorbed = left.min(s.shields[face]);
                if absorbed > 0 {
                    self.cues.push(CombatCue::Shield);
                }
                s.shields[face] -= absorbed;
                left -= absorbed;
            }
            if flags & 1 != 0 {
                left = 0
            }
            if flags & 16 != 0 {
                s.crew = s.crew.saturating_sub((left / 5) as u16);
            }
            if mods & 8 == 0 || s.has("heavy_armor") {
                let plating = left.min(s.armor);
                s.armor -= plating;
                left -= plating;
            }
            if left > 0 {
                s.structure = (s.structure - left).max(0);
                match if mods & 8192 != 0 { 0 } else { rng.index(3) } {
                    0 => {
                        s.engines = (s.engines - left).max(0);
                        s.movement = s.movement.min(s.current_speed());
                    }
                    1 if !s.banks.is_empty() => {
                        let b = rng.index(s.banks.len());
                        s.banks[b].working = s.banks[b].working.saturating_sub(1);
                    }
                    _ => s.crew = s.crew.saturating_sub(1),
                }
                if s.structure == 0 {
                    self.destroy(rng, target);
                }
            }
        }
    }
    fn destroy(&mut self, rng: &mut SimRng, id: BattleId) {
        let s = &mut self.ships[id.0];
        if !s.live() {
            return;
        }
        let crystal = s.systems.monster.as_deref() == Some("space_crystal");
        s.status = TacticalStatus::Destroyed;
        s.structure = 0;
        let (cell, power, name) = (
            s.position,
            s.structure_max * if s.has("quantum_detonator") { 2 } else { 1 },
            s.name.clone(),
        );
        if crystal {
            let crystal_owner = self.ships[id.0].owner;
            for vessel in &mut self.ships {
                if let Some(old) = vessel.systems.previous_owner
                    && vessel.owner == crystal_owner
                {
                    vessel.owner = old;
                    vessel.systems.previous_owner = None;
                }
            }
        }
        self.effect(cell, cell, format!("{name} exploded"));
        for other in 0..self.ships.len() {
            if self.ships[other].live() && cell_range(cell, self.ships[other].position) <= 1 {
                self.strike(rng, BattleId(other), cell, (power / 4).max(1), 0, 0)
            }
        }
    }
    pub fn can_intercept(
        &self,
        c: &ContentRegistry,
        id: BattleId,
        n: usize,
        p: &Projectile,
    ) -> bool {
        let s = &self.ships[id.0];
        s.live()
            && weapon(c, &p.weapon).is_ok_and(|w| w.kind != WeaponKind::Torpedo)
            && s.owner != p.launched_by.unwrap_or(self.ships[p.source.0].owner)
            && s.banks.get(n).is_some_and(|b| {
                b.ready
                    && b.working > 0
                    && b.fit.modifications & 2 == 0
                    && weapon(c, &b.fit.weapon).is_ok_and(|w| {
                        w.kind == WeaponKind::Beam
                            || w.id == "fighter_bays"
                                && u32::from(b.working) * 4 > u32::from(b.deployed)
                            || w.id == "anti_missile_rockets"
                                && b.ammunition > 0
                                && cell_range(s.position, p.position) <= 5
                                && weapon(c, &p.weapon).is_ok_and(|w| w.kind == WeaponKind::Missile)
                    })
                    && effective_range(cell_range(s.position, p.position), b.fit.modifications) <= 8
            })
    }
    fn intercept(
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
                damage: 0,
                passes: 0,
            };
            self.next_projectile += 1;
            let bank = &mut self.ships[id.0].banks[n];
            bank.deployed += count;
            bank.ready = false;
            self.projectiles.push(group);
            self.effect(
                from,
                to,
                format!("{count} interceptors launched at salvo {key}"),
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
            for _ in 0..n_rockets {
                if p.count == 0 {
                    break;
                }
                fired += 1;
                if roll(rng, 100) < threshold {
                    p.count = p.count.saturating_sub(1);
                }
            }
            self.ships[id.0].banks[n].ammunition -= fired;
            self.ships[id.0].banks[n].ready = false;
            self.projectiles.retain(|p| p.count > 0);
            self.effect(from, to, "Anti-missile rockets".into());
            return Ok(());
        }
        let p = &mut self.projectiles[i];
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
            cell_range(s.position, p.position),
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
        self.projectiles.retain(|p| p.count > 0);
        self.effect(
            self.ships[id.0].position,
            to,
            format!("Defensive fire · {hits} hits"),
        );
        Ok(())
    }
    fn fly_projectiles(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
    ) -> Result<(), CommandError> {
        let ids: Vec<_> = self.projectiles.iter().map(|p| p.id).collect();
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
            p.turns += 1;
            let w = weapon(c, &p.weapon)?;
            let speed = w.projectile_speed
                + 4 * i32::from(p.mods & 4096 != 0)
                + if w.kind != WeaponKind::Torpedo {
                    self.ships[p.source.0].systems.drive_bonus
                } else {
                    0
                };
            for _ in 0..speed {
                if p.position == dest {
                    break;
                }
                p.traveled += 1;
                for (axis, &end) in p.position.iter_mut().zip(&dest) {
                    *axis += (end - *axis).signum();
                }
            }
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
            self.impact(from, target, &p.weapon, hit, before);
        }
        Ok(())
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
        enemies.sort_by_key(|e| {
            (
                cell_range(s.position, e.position),
                e.structure + e.armor,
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
            let mut dir = heading(s.position, t.position);
            let advance = |n: usize| {
                [
                    s.position[0] + DIRECTIONS[n][0],
                    s.position[1] + DIRECTIONS[n][1],
                ]
            };
            if cell_range(s.position, t.position) > 1
                && !self.open_cell(advance(dir as usize))
                && let Some(n) = (0..8)
                    .filter(|n| {
                        self.open_cell(advance(*n))
                            && cell_range(advance(*n), t.position)
                                < cell_range(s.position, t.position)
                    })
                    .min_by_key(|n| {
                        (cell_range(advance(*n), t.position), {
                            let turns = n.abs_diff(usize::from(s.facing));
                            turns.min(8 - turns)
                        })
                    })
            {
                dir = n as u8;
            }
            if s.facing != dir {
                return Ok(Maneuver::Turn(if (dir + 8 - s.facing) % 8 > 4 {
                    -1
                } else {
                    1
                }));
            }
            let d = DIRECTIONS[s.facing as usize];
            let to = [s.position[0] + d[0], s.position[1] + d[1]];
            if self.open_cell(to) && cell_range(s.position, t.position) > 1 {
                return Ok(Maneuver::Move(to));
            }
        }
        Ok(Maneuver::Done)
    }
}
struct BeamShot {
    threshold: i32,
    aim: i32,
    lo: i32,
    hi: i32,
    always_hits: bool,
    shots: u32,
    mods: u16,
}
impl BeamShot {
    fn new(
        c: &ContentRegistry,
        w: &Weapon,
        mods: u16,
        gunner: &BattleShip,
        defense: i32,
        distance: i32,
    ) -> Self {
        let range = effective_range(distance, mods).clamp(0, 8) as usize;
        let mods = mods
            | if w.flags & 256 != 0 { 64 } else { 0 }
            | if w.flags & 512 != 0 { 256 } else { 0 }
            | if w.flags & 64 != 0 { 16 } else { 0 };
        let hit_range = if gunner.has("rangemaster_unit") {
            range / 3
        } else {
            range
        };
        let threshold = (40
            - c.equipment.strength.range_hit[hit_range] * (1 + i32::from(w.flags & 2 != 0))
            - 25 * i32::from(mods & 4 != 0))
        .min(95);
        let aim = gunner.offense - defense + 25 * i32::from(mods & 16 != 0)
            - 20 * i32::from(mods & 128 != 0);
        let pct = 100
            + gunner.systems.ordnance
            + 50 * i32::from(gunner.has("high_energy_focus"))
            + if mods & 32 == 0 && w.flags & 4 == 0 {
                c.equipment.strength.range_damage[range]
            } else {
                0
            }
            + 50 * i32::from(mods & 2 != 0)
            - 50 * i32::from(mods & 4 != 0);
        let lo = ((w.min_damage * pct + 50) / 100).max(1);
        let hi = ((w.max_damage * pct + 50) / 100).max(lo);
        Self {
            threshold,
            aim,
            lo,
            hi,
            always_hits: w.flags & 1024 != 0,
            shots: if mods & 128 != 0 { 3 } else { 1 },
            mods,
        }
    }
    fn damage(&self, rng: &mut SimRng) -> Option<i32> {
        let Self {
            threshold,
            aim,
            lo,
            hi,
            ..
        } = *self;
        let roll = roll(rng, 100);
        let adjusted = if roll > 95 || self.always_hits {
            100
        } else {
            (roll + aim).min(100)
        };
        if adjusted < threshold {
            return None;
        }
        let damage = (lo + (hi - lo + 1) * (adjusted - threshold) / (100 - threshold)).min(hi);
        Some(damage)
    }
}
fn effective_range(range: i32, mods: u16) -> i32 {
    if mods & 2 != 0 {
        range / 2
    } else if mods & 4 != 0 {
        range * 2
    } else {
        range
    }
}
fn roll(rng: &mut SimRng, n: usize) -> i32 {
    1 + rng.index(n) as i32
}

impl GameState {
    pub fn nebulae(&self) -> Vec<([f32; 2], usize)> {
        if let Some(fields) = &self.generated_nebulae {
            return fields.clone();
        }
        let [w, h] = self.galaxy_dimensions();
        let center = self
            .colonies
            .values()
            .find(|c| c.owner == self.player_empire)
            .map_or([w / 2., h / 2.], |c| self.stars[&c.star_id].position);
        let mut rng =
            SimRng::new((u64::from(center[0].to_bits()) << 32) | u64::from(center[1].to_bits()));
        let mut fields = vec![(
            [center[0] + 110., center[1] - 65.],
            (rng.next_u64() % 12) as usize,
        )];
        for _ in 1..(self.stars.len() / 12).clamp(2, 16) {
            fields.push((
                [rng.gen_f32() * w, rng.gen_f32() * h],
                (rng.next_u64() % 12) as usize,
            ))
        }
        fields
    }
    pub fn has_generated_nebulae(&self) -> bool {
        self.generated_nebulae.is_some()
    }
    pub fn in_nebula(&self, id: StarId) -> bool {
        if self.has_generated_nebulae() {
            return self.nebular_stars.contains(&id);
        }
        self.stars.get(&id).is_some_and(|s| {
            self.nebulae()
                .iter()
                .any(|(p, _)| distance(*p, s.position) < 70.)
        })
    }
    pub(crate) fn tactical_return(
        &mut self,
        b: &TacticalBattle,
        winner: EmpireId,
    ) -> Result<BattleReport, CommandError> {
        let t = b.target;
        let mut ships = vec![];
        let attacker_won = winner == t.attacker;
        let experience = (b
            .ships
            .iter()
            .filter(|s| s.owner != winner && s.status == TacticalStatus::Destroyed)
            .map(|s| s.hull as u32 + 1)
            .sum::<u32>()
            / 2)
        .max(1);
        let ids: Vec<_> = self.fleets[&t.fleet]
            .ships
            .iter()
            .copied()
            .chain(
                self.defending_fleets(t)
                    .flat_map(|f| f.ships.iter().copied()),
            )
            .collect();
        let mut retreating =
            std::collections::BTreeMap::<FleetId, std::collections::BTreeSet<ShipId>>::new();
        for id in ids {
            let unit = b.ships.iter().find(|u| u.ship.ship_id() == Some(id));
            let previous = self.ships[&id].owner;
            let owner = unit.map_or(previous, |u| u.owner);
            let captured_from = (owner != previous).then_some(previous);
            if captured_from.is_some() {
                let mut prize = self.take_ship(id);
                prize.builder.get_or_insert(previous);
                prize.owner = owner;
                prize.crew_experience = 0;
                prize.captain_attack = 0;
                let receiving = self
                    .fleets
                    .values()
                    .find(|f| f.owner == owner && f.location == FleetLocation::Orbiting(t.star))
                    .map(|f| f.id);
                let fleet = match receiving {
                    Some(f) => f,
                    None => self.orbiting_fleet(owner, t.star)?,
                };
                self.ships.insert(id, prize);
                self.fleets.get_mut(&fleet).unwrap().ships.push(id);
            }
            let s = self.ships.get_mut(&id).unwrap();
            if let Some(u) = unit {
                if owner == winner && u.status != TacticalStatus::Destroyed {
                    s.crew_experience = s.crew_experience.saturating_add(experience);
                }
                s.armor_damage = (u.armor_max - u.armor) as u32;
                s.structure_damage = (u.structure_max - u.structure) as u32;
                s.battle_wear = BattleWear {
                    crew: Some(u.crew),
                    engine_damage: u.engines_max - u.engines,
                    banks: u.banks.iter().map(|b| b.fit.count - b.working).collect(),
                };
            }
            if unit.is_some_and(|u| u.systems.engineer > 0 && u.status != TacticalStatus::Destroyed)
            {
                s.structure_damage = 0;
                s.armor_damage = 0;
                s.battle_wear.banks.clear();
                s.battle_wear.engine_damage = 0;
            }
            let fate = if unit.is_some_and(|u| u.status == TacticalStatus::Destroyed)
                || unit.is_none()
                    && owner != winner
                    && !b.ships.iter().any(|u| {
                        u.owner == owner
                            && u.ship.ship_id().is_some()
                            && u.status != TacticalStatus::Destroyed
                    }) {
                ShipFate::Destroyed
            } else if owner != winner || unit.is_some_and(|u| u.status == TacticalStatus::Escaped) {
                b.retreat[usize::from(owner != t.attacker)]
                    .map_or(ShipFate::Stranded, ShipFate::Retreated)
            } else {
                ShipFate::Holding
            };
            ships.push(ShipOutcome {
                hull_id: Some(s.hull_id.clone()),
                captured_from,
                id,
                name: s.name.clone(),
                owner,
                structure_damage: s.structure_damage,
                armor_damage: s.armor_damage,
                fate: fate.clone(),
            });
            match fate {
                ShipFate::Destroyed | ShipFate::Stranded => {
                    self.take_ship(id);
                }
                ShipFate::Retreated(_) => {
                    self.missions.remove(&id);
                    retreating
                        .entry(self.fleet_of(id).unwrap().id)
                        .or_default()
                        .insert(id);
                }
                ShipFate::Holding => {}
            }
        }
        for (f, ids) in retreating {
            let owner = self.fleets[&f].owner;
            let dest = b.retreat[usize::from(owner != t.attacker)]
                .ok_or(error("Missing retreat destination"))?;
            let f = self.detach(owner, f, &ids)?;
            self.fleets.get_mut(&f).unwrap().returning = true;
            self.fleets.get_mut(&f).unwrap().location = FleetLocation::InTransit {
                origin: t.star,
                destination: dest,
            };
        }
        let mut lost_buildings = vec![];
        for s in &b.ships {
            if let CombatObject::Installation { colony, building } = &s.ship
                && (s.status == TacticalStatus::Destroyed
                    || s.owner != self.colonies[colony].owner && !attacker_won)
            {
                self.colonies
                    .get_mut(colony)
                    .unwrap()
                    .buildings
                    .remove(building);
                lost_buildings.push(building.clone());
            }
        }
        if b.bio_losses > 0
            && let Some(col) = t.planet.and_then(|p| self.planets[&p].colony_id)
        {
            for _ in 0..b.bio_losses {
                self.biological_hit(col);
                if self
                    .colonies
                    .get(&col)
                    .is_none_or(|col| col.occupation.vacant)
                {
                    break;
                }
            }
            self.credit_elimination(t.defender, t.attacker);
        }
        Ok(BattleReport {
            target: t,
            attacker_won,
            rounds: b.round.min(50),
            ships,
            lost_buildings,
        })
    }
}
impl TacticalBattle {
    pub(crate) fn valid(&self, g: &GameState) -> bool {
        g.battle_targets(self.target.fleet).contains(&self.target)
            && self.round > 0
            && self.active().is_some()
            && self.winner().is_none()
            && self.ships.iter().enumerate().all(|(i, s)| {
                s.id.0 == i
                    && s.facing < 8
                    && (s.owner == self.target.attacker || s.owner == self.target.defender)
                    && [
                        s.systems.tractor,
                        s.systems.stasis,
                        s.systems.gravity_source,
                    ]
                    .into_iter()
                    .flatten()
                    .all(|id| id.0 < self.ships.len())
                    && s.banks.iter().all(|b| b.working <= b.fit.count)
                    && s.structure_max > 0
                    && s.engines_max > 0
                    && s.position
                        .iter()
                        .zip(self.size)
                        .all(|(&v, b)| (0..b).contains(&v))
                    && match &s.ship {
                        CombatObject::Ship(id) => g.combat_ship(*id).is_some_and(|p| {
                            p.owner == s.owner || s.systems.previous_owner == Some(p.owner)
                        }),
                        CombatObject::Installation { colony, building } => g
                            .colonies
                            .get(colony)
                            .is_some_and(|p| p.buildings.contains(building)),
                    }
            })
            && self.order.iter().all(|id| id.0 < self.ships.len())
            && self
                .projectiles
                .iter()
                .all(|p| p.source.0 < self.ships.len() && p.target.0 < self.ships.len())
            && self
                .retreat
                .iter()
                .flatten()
                .all(|s| g.stars.contains_key(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    fn scene() -> (GameState, ContentRegistry, TacticalBattle) {
        let c =
            ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
                .unwrap();
        let mut g = GameState::found_empire(
            &c,
            GalaxyConfig {
                seed: 6,
                size_id: "small".into(),
                player_race_id: "human".into(),
                empire_count: 2,
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap();
        let f = FleetId(1);
        let star = StarId(13);
        g.apply_command(
            &c,
            g.player_empire,
            PlayerCommand::MoveFleet {
                fleet_id: f,
                destination: star,
            },
        )
        .unwrap();
        while g.encounter().is_none() {
            g.apply_command(&c, g.player_empire, PlayerCommand::EndTurn)
                .unwrap();
        }
        let Some(Encounter::Targets(targets)) = g.encounter() else {
            panic!()
        };
        let t = targets[0];
        g.apply_command(
            &c,
            g.player_empire,
            PlayerCommand::DecideBattle {
                target: t,
                engage: true,
            },
        )
        .unwrap();
        let Some(Encounter::Tactical(b)) = g.encounter() else {
            panic!()
        };
        let battle = (**b).clone();
        (g, c, battle)
    }
    #[test]
    fn extended_arcs_cover_both_flanks_and_preserve_the_blind_side() {
        let (_, c, mut battle) = scene();
        let source = BattleId(0);
        let target = BattleId(1);
        battle.ships[1].owner = battle.target.defender;
        battle.ships[0].facing = 0;
        battle.ships[0].position = [5, 5];
        battle.ships[0].banks = vec![TacticalBank {
            fit: WeaponBank::standard(weapon(&c, "laser_cannon").unwrap(), 1),
            working: 1,
            ready: true,
            ammunition: 0,
            deployed: 0,
            repeated: false,
            recharge: 0,
        }];
        for (arc, expected) in [
            (
                FiringArc::ForwardExtended,
                [true, true, true, false, false, false, true, true],
            ),
            (
                FiringArc::AftExtended,
                [false, false, true, true, true, true, true, false],
            ),
        ] {
            battle.ships[0].banks[0].fit.arc = arc;
            for ([dx, dy], inside) in DIRECTIONS.into_iter().zip(expected) {
                battle.ships[1].position = [5 + dx, 5 + dy];
                assert_eq!(
                    battle.inspect_fire(&c, source, 0, target).is_ok(),
                    inside,
                    "{arc:?} at ({dx}, {dy})"
                );
            }
        }
    }
    #[test]
    fn initiative_wait_time_warp_and_damage_to_one_shield_face() {
        let (_, c, mut b) = scene();
        b.ships.truncate(2);
        b.ships[1].owner = b.target.defender;
        b.ships[0].speed = 12;
        b.ships[0].offense = 30;
        b.ships[1].speed = 8;
        b.ships[1].offense = 60;
        b.ships[0].specials.push("time_warp_facilitator".into());
        assert_eq!((b.ships[0].initiative(), b.ships[1].initiative()), (15, 14));
        b.initiative = true;
        b.begin_pass(false);
        let mut rng = SimRng::new(100);
        b.act(&c, &mut rng, BattleId(0), Maneuver::Wait).unwrap();
        assert_eq!(b.active().unwrap().id, BattleId(1));
        b.act(&c, &mut rng, BattleId(1), Maneuver::Done).unwrap();
        b.act(&c, &mut rng, BattleId(0), Maneuver::Done).unwrap();
        assert!(b.extra);
        assert_eq!(b.order, [BattleId(0)]);
        let s = &mut b.ships[1];
        s.position = [5, 6];
        s.facing = 0;
        s.shields = [4; 4];
        s.absorption = 1;
        b.strike(&mut rng, BattleId(1), [8, 6], 3, 0, 0);
        assert_eq!(b.ships[1].shields, [2, 4, 4, 4]);
        b.ships[1].facing = 2;
        b.strike(&mut rng, BattleId(1), [8, 6], 3, 0, 0);
        assert_eq!(b.ships[1].shields, [2, 4, 4, 2]);
    }
    #[test]
    fn invalid_orders_are_atomic_and_saved_ordnance_reaches_the_same_target() {
        let (mut g, c, b) = scene();
        let id = b.active().unwrap().id;
        let initial = g.clone();
        assert!(
            g.apply_command(
                &c,
                g.player_empire,
                PlayerCommand::Tactical(TacticalCommand::Order {
                    ship: id,
                    action: Maneuver::Fire {
                        banks: vec![0],
                        target: id
                    }
                })
            )
            .is_err()
        );
        assert_eq!(g, initial);
        let mut b = b;
        let enemy = b
            .ships
            .iter()
            .position(|s| s.owner != b.target.attacker)
            .unwrap();
        let enemy = BattleId(enemy);
        let w = weapon(&c, "nuclear_missile").unwrap();
        b.ships[0].banks = vec![TacticalBank {
            fit: WeaponBank::standard(w, 2),
            working: 2,
            ammunition: 2,
            ready: true,
            deployed: 0,
            repeated: false,
            recharge: 0,
        }];
        let from = b.ships[0].position;
        b.ships[enemy.0].position = [from[0] + 3, from[1]];
        b.ships[enemy.0].facing = 4;
        b.ships[enemy.0].ecm = 0;
        b.ships[enemy.0].absorption = 1;
        b.ships[enemy.0].shields = [20; 4];
        let mut rng = SimRng::new(42);
        b.act(
            &c,
            &mut rng,
            id,
            Maneuver::Fire {
                banks: vec![0],
                target: enemy,
            },
        )
        .unwrap();
        assert_eq!(b.projectiles.len(), 1);
        assert_eq!(b.ships[0].banks[0].ammunition, 1);
        let mut loaded: TacticalBattle =
            serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        let mut replay_rng = rng;
        b.fly_projectiles(&c, &mut rng).unwrap();
        loaded.fly_projectiles(&c, &mut replay_rng).unwrap();
        assert_eq!(b, loaded);
        assert_eq!(rng, replay_rng);
        assert_eq!(b.ships[enemy.0].shields, [6, 20, 20, 20]);
        let impact = b.effects.back().unwrap();
        assert!(impact.hits.is_some_and(|hits| hits > 0));
        assert!(impact.text.contains("front shield 20 → 6"));
        assert!(b.projectiles.is_empty());
        assert_eq!(b.pilot(&c), loaded.pilot(&c));
        assert_eq!(b.active(), loaded.active());
    }
    #[test]
    fn a_reserved_bank_reacts_once_and_a_torpedo_skips_one_round() {
        let (_, c, mut b) = scene();
        b.ships.truncate(2);
        b.ships[1].owner = b.target.defender;
        b.ships[1].position = [6, 2];
        b.ships[1].facing = 4;
        let bank = |key| TacticalBank {
            fit: WeaponBank::standard(weapon(&c, key).unwrap(), 1),
            working: 1,
            ammunition: 1,
            ready: true,
            deployed: 0,
            repeated: false,
            recharge: 0,
        };
        b.ships[0].banks = vec![bank("laser_cannon")];
        b.ships[1].banks = vec![bank("anti_matter_torpedoes")];
        b.begin_pass(false);
        let mut rng = SimRng::new(19);
        let a = BattleId(0);
        let d = BattleId(1);
        b.act(&c, &mut rng, a, Maneuver::Done).unwrap();
        b.act(&c, &mut rng, d, Maneuver::Move([5, 2])).unwrap();
        assert!(b.ships[0].reserved);
        assert!(!b.ships[0].banks[0].ready);
        b.act(
            &c,
            &mut rng,
            d,
            Maneuver::Fire {
                banks: vec![0],
                target: a,
            },
        )
        .unwrap();
        assert_eq!(b.ships[1].banks[0].recharge, 2);
        b.act(&c, &mut rng, d, Maneuver::Done).unwrap();
        assert_eq!(b.ships[1].banks[0].recharge, 1);
        assert!(!b.ships[1].banks[0].ready);
        b.act(&c, &mut rng, a, Maneuver::Done).unwrap();
        b.act(&c, &mut rng, d, Maneuver::Done).unwrap();
        assert!(b.ships[1].banks[0].ready);
    }
    #[test]
    fn concurrent_tractors_release_on_range_death_and_capture() {
        let (_, c, mut b) = scene();
        let target = BattleId(3);
        for i in [0, 1] {
            b.ships[i].position = [12, 3 + i as i32];
            let mut bank = b.ships[i].banks[0].clone();
            bank.fit = WeaponBank::standard(weapon(&c, "tractor_beam").unwrap(), 2);
            bank.working = 2;
            b.ships[i].banks = vec![bank];
            b.ships[i].systems.tractor = Some(target);
        }
        b.ships[3].position = [15, 3];
        let speed = b.ships[3].current_speed();
        b.refresh_links();
        assert_eq!(b.ships[3].current_speed(), 0);
        b.ships[1].position = [2, 2];
        b.refresh_links();
        assert_eq!(b.ships[3].current_speed(), speed - speed * 2 / 4);
        b.ships[0].status = TacticalStatus::Destroyed;
        b.refresh_links();
        assert_eq!(b.ships[3].current_speed(), speed);
        assert!(b.ships.iter().all(|s| s.systems.tractor.is_none()));
        b.ships[0].status = TacticalStatus::Flying;
        b.ships[0].systems.tractor = Some(target);
        b.ships[3].crew = 0;
        b.capture_party(&mut SimRng::new(13), BattleId(0), target, 4);
        assert_eq!(b.ships[3].owner, b.target.attacker);
        assert_eq!(b.ships[3].crew, 4);
        assert!(!b.can_board(BattleId(4), target));
        assert!(b.ships[0].systems.tractor.is_none());
    }
    #[test]
    fn web_and_gravity_persist_and_stasis_pauses_their_clock() {
        let (_, c, mut b) = scene();
        let (s, t) = (BattleId(0), BattleId(3));
        let mut rng = SimRng::new(235);
        b.ships[3].armor = 5000;
        b.ships[3].absorption = 0;
        b.ships[3].shields = [0; 4];
        b.device_attack(&mut rng, weapon(&c, "plasma_web").unwrap(), s, t, 1);
        let web = b.ships[3].systems.web;
        assert!((5..=25).contains(&web));
        b.device_attack(
            &mut rng,
            weapon(&c, "black_hole_generator").unwrap(),
            s,
            t,
            1,
        );
        b.ships[1].systems.stasis = Some(t);
        b.sustained_damage(&mut rng);
        assert_eq!(b.ships[3].systems.gravity_turns, 1);
        assert_eq!(b.ships[3].armor, 5000);
        b.ships[1].systems.stasis = None;
        b.sustained_damage(&mut rng);
        assert_eq!(b.ships[3].armor, 5000 - 4 * web);
        assert_eq!(b.ships[3].systems.web, web - 5);
        b.sustained_damage(&mut rng);
        assert!(!b.ships[3].live());
    }
    #[test]
    fn amoeba_web_expires_and_reloads_with_the_same_damage() {
        let (_, c, mut b) = scene();
        let target = BattleId(3);
        let mut rng = SimRng::new(109);
        b.ships[3].armor = 10000;
        b.ships[3].absorption = 0;
        b.ships[3].shields = [0; 4];
        b.device_attack(
            &mut rng,
            weapon(&c, "npc_weapon_45").unwrap(),
            BattleId(0),
            target,
            1,
        );
        assert!(b.ships[3].systems.web > 0);
        let mut resumed: TacticalBattle =
            serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        let mut saved_rng = rng;
        for _ in 0..40 {
            b.sustained_damage(&mut rng);
            resumed.sustained_damage(&mut saved_rng);
            assert_eq!(b, resumed);
            if b.ships[3].systems.web == 0 {
                break;
            }
        }
        assert_eq!(b.ships[3].systems.web, 0);
        let remaining = b.ships[3].armor;
        b.sustained_damage(&mut rng);
        assert_eq!(remaining, b.ships[3].armor);
    }
    #[test]
    fn interceptor_flight_replays_and_rocket_launchers_exhaust_their_ammunition() {
        let (_, c, mut b) = scene();
        let (carrier, attacker) = (BattleId(0), BattleId(3));
        b.ships[0].position = [2, 2];
        b.ships[3].position = [7, 2];
        let bank = |key, count, ammo| TacticalBank {
            fit: WeaponBank::standard(weapon(&c, key).unwrap(), count),
            working: count,
            ammunition: ammo,
            ready: true,
            deployed: 0,
            repeated: false,
            recharge: 0,
        };
        b.ships[0].banks = vec![
            bank("fighter_bays", 1, 0),
            bank("anti_missile_rockets", 8, 2),
        ];
        b.ships[3].banks = vec![bank("nuclear_missile", 8, 1)];
        let mut rng = SimRng::new(64);
        b.fire(&c, &mut rng, attacker, 0, carrier).unwrap();
        let key = b.projectiles[0].id;
        let mut torpedo = b.projectiles[0].clone();
        torpedo.weapon = "anti_matter_torpedoes".into();
        assert!(!b.can_intercept(&c, carrier, 0, &torpedo));
        assert!(!b.can_intercept(&c, carrier, 1, &torpedo));
        b.intercept(&c, &mut rng, carrier, 1, key).unwrap();
        assert_eq!(b.ships[0].banks[1].ammunition, 0);
        b.ships[0].ready();
        assert!(!b.can_intercept(&c, carrier, 1, &b.projectiles[0]));
        b.intercept(&c, &mut rng, carrier, 0, key).unwrap();
        assert_eq!(b.ships[0].banks[0].deployed, 4);
        assert_eq!(b.projectiles[1].intercepting, Some(key));
        let mut restored: TacticalBattle =
            serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        let mut replay_rng = rng;
        for _ in 0..4 {
            b.fly_projectiles(&c, &mut rng).unwrap();
            restored.fly_projectiles(&c, &mut replay_rng).unwrap();
        }
        assert_eq!(b, restored);
        assert_eq!(rng, replay_rng);
        assert_eq!(b.ships[0].banks[0].deployed, 0);
        assert!(b.projectiles.is_empty());
    }
    #[test]
    fn a_surviving_fighter_returns_to_the_matching_bay_and_relaunches() {
        let (_, c, mut b) = scene();
        let (s, t) = (BattleId(0), BattleId(3));
        b.ships[3].position = [5, 2];
        b.ships[3].armor = 10000;
        b.ships[3].shields = [10000; 4];
        let slot = &mut b.ships[0].banks[0];
        slot.fit = WeaponBank::standard(weapon(&c, "fighter_bays").unwrap(), 1);
        slot.working = 1;
        let mut rng = SimRng::new(83);
        b.fire(&c, &mut rng, s, 0, t).unwrap();
        assert_eq!(b.projectiles[0].count, 4);
        b.projectiles[0].count = 3;
        for _ in 0..4 {
            b.fly_projectiles(&c, &mut rng).unwrap();
        }
        assert!(b.projectiles[0].returning);
        b.fly_projectiles(&c, &mut rng).unwrap();
        assert_eq!(b.ships[0].banks[0].deployed, 1);
        b.ships[0].ready();
        b.fire(&c, &mut rng, s, 0, t).unwrap();
        assert_eq!(b.projectiles[0].count, 3);
        b.ships[3].status = TacticalStatus::Destroyed;
        b.refresh_links();
        assert_ne!(b.projectiles[0].target, t);
    }
    #[test]
    fn nebula_disables_ordinary_shields_but_hard_shields_work() {
        let (mut g, c, base) = scene();
        let t = base.target;
        let center = g.nebulae()[0].0;
        g.stars.get_mut(&t.star).unwrap().position = center;
        let id = g.fleets[&t.fleet].ships[0];
        let fit = g.ships.get_mut(&id).unwrap().fitted.as_mut().unwrap();
        fit.quote.absorption = 3;
        assert_eq!(
            TacticalBattle::deploy(&g, &c, t, false).unwrap().ships[0].shield_max,
            0
        );
        g.ships
            .get_mut(&id)
            .unwrap()
            .fitted
            .as_mut()
            .unwrap()
            .fit
            .specials
            .push("hard_shields".into());
        assert_eq!(
            TacticalBattle::deploy(&g, &c, t, false).unwrap().ships[0].shield_max,
            60
        );
    }
}
