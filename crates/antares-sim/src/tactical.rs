//! Tactical combat has its own clock. Physical ships remain on the strategic map
//! until the result transaction writes back damage, crew and fleet membership.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
mod captains;
mod internals;
mod ordnance;
pub use internals::CombatInternals;
mod geometry;
pub use geometry::{heading, turn_steps, weapon_distance};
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
    pub selection: BankSelection,
    #[serde(default)]
    pub deployed: u16,
    #[serde(default)]
    pub repeated: bool,
    pub ammunition: u32,
    pub recharge: u8,
}
impl TacticalBank {
    pub fn available(&self, kind: WeaponKind) -> u16 {
        match kind {
            WeaponKind::Craft => self
                .working
                .saturating_mul(4)
                .saturating_sub(self.deployed)
                .div_ceil(4),
            WeaponKind::Missile | WeaponKind::Bomb if self.ammunition == 0 => 0,
            _ if self.recharge > 0 => 0,
            _ => self.working,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BankSelection {
    #[default]
    Ready,
    Standby,
    Off,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CombatObject {
    Ship(ShipId),
    Planet { world: PlanetId },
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
        matches!(self, Self::Planet { .. })
            || matches!(self, Self::Installation { building, .. } if matches!(building.as_str(), "missile_base" | "fighter_garrison" | "ground_batteries" | "stellar_converter"))
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundBattery {
    pub building: String,
    pub banks: std::ops::Range<usize>,
    pub lost: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanetaryDefenses {
    pub colony: ColonyId,
    pub width: i32,
    pub batteries: Vec<GroundBattery>,
    pub durability: i32,
    pub damage: i32,
    pub surface_damage: i32,
    pub conventional_hits: u32,
    pub population: i32,
    pub surface_shield: i32,
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalSystems {
    #[serde(default)]
    pub internals: CombatInternals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planet: Option<PlanetaryDefenses>,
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
    #[serde(default)]
    pub phase_turns: u8,
    #[serde(default)]
    pub cybernetic: bool,
    #[serde(default)]
    pub transdimensional: bool,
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
    #[serde(default)]
    pub defensive_range: i32,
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
            && !self.systems.internals.broken.iter().any(|s| s == id)
    }
    pub fn current_speed(&self) -> i32 {
        if self.speed == 0 || self.systems.gravity_source.is_some() {
            return 0;
        }
        let half = self.engines_max / 2;
        let travel_bonus = 4 * i32::from(self.systems.transdimensional);
        let broken_engine = self
            .systems
            .internals
            .broken
            .iter()
            .any(|s| s == "augmented_engines");
        let base = (self.speed - travel_bonus - 5 * i32::from(broken_engine)).max(0);
        let speed =
            (base * (self.engines - half) / (self.engines_max - half).max(1)).max(0) + travel_bonus;
        let mass = self.hull as i32 + 1;
        speed - speed * self.systems.tractor_load.min(mass as u32) as i32 / mass
    }
    pub fn beam_defense(&self) -> i32 {
        let speed = self.current_speed();
        let movement = if speed == 0 && self.speed > 0 {
            -20
        } else {
            5 * speed
        };
        self.defense + movement - 5 * self.speed
            + 80 * i32::from(self.systems.cloaked && self.systems.phase_turns == 0)
            - self
                .systems
                .internals
                .broken
                .iter()
                .map(|k| match k.as_str() {
                    "inertial_stabilizer" => 50,
                    "inertial_nullifier" => 100,
                    _ => 0,
                })
                .sum::<i32>()
    }
    pub fn initiative(&self) -> i32 {
        self.current_speed() + self.offense / 10
    }
    fn center_in_pixels(&self) -> [i64; 2] {
        self.position
            .map(|v| i64::from(v) * 20 + i64::from(self.width()) * 10)
    }
    pub fn internal_condition(&self) -> (i32, i32) {
        let i = &self.systems.internals;
        let current = self.engines / 2
            + i.computer
            + i.shield
            + i.weapons.iter().sum::<i32>()
            + i.devices.iter().sum::<i32>();
        let maximum = self.engines_max / 2
            + i.computer_initial
            + i.shield_initial
            + i.device_initial.iter().sum::<i32>()
            + i.unit_size
                .iter()
                .zip(&self.banks)
                .map(|(v, b)| *v * i32::from(b.fit.count))
                .sum::<i32>();
        (current, maximum)
    }
    fn defenses_from(&self, from: Cell) -> [i32; 4] {
        [
            self.shields[self.face_hit(from)],
            self.armor,
            self.structure,
            self.internal_condition().0,
        ]
    }
    fn ready(&mut self) {
        self.systems.boarded = false;
        self.systems.displaced = false;
        self.movement = self.current_speed();
        self.reserved = false;
        self.waited = false;
        for b in &mut self.banks {
            if b.selection == BankSelection::Standby {
                b.selection = BankSelection::Ready;
            }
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
    pub durability: i32,
    #[serde(default)]
    pub travel_spent: i32,
    #[serde(default)]
    pub resting: bool,
    #[serde(default)]
    pub damage: i32,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleVisual {
    #[default]
    Notice,
    Motion {
        ship: BattleId,
        before: u8,
        after: u8,
    },
    Shot {
        source: BattleId,
        target: BattleId,
        weapon: String,
        count: u16,
        mods: u16,
        shield: i32,
        physical: i32,
    },
    Launch {
        #[serde(default)]
        count: u16,
        #[serde(default)]
        group: u32,
        weapon: String,
    },
    Blast {
        #[serde(default)]
        wave: bool,
        #[serde(default)]
        detonator: bool,
        victim: BattleId,
    },
    Device {
        weapon: String,
    },
    Intercept {
        weapon: String,
        losses: u16,
    },
    Transit {
        group: u32,
        weapon: String,
        count: u16,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleEffect {
    #[serde(default)]
    pub visual: BattleVisual,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<CombatCue>,
    #[serde(default)]
    pub sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hits: Option<u32>,
    /// Condition on the facing that will be struck, followed by armor, structure and internals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_hit: Option<(usize, [i32; 4])>,
    pub from: Cell,
    pub to: Cell,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatCue {
    Sample(usize),
    EngineStop,
    Weapon(String),
    Shield,
    ShieldContact { hull: u8, reflected: bool },
    Impact,
    Boarding,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalBattle {
    #[serde(default)]
    cue_cursor: usize,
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
    #[serde(default)]
    second_side: bool,
    #[serde(default)]
    defender_first: bool,
    retreat: [Option<StarId>; 2],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Maneuver {
    Turn(i8),
    Face(Cell),
    Select(BattleId),
    EndTurn,
    CycleBank(usize),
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
    ReleaseStasis(BattleId),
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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TacticalOutcome {
    Victory(EmpireId),
    MutualElimination,
}
impl TacticalOutcome {
    pub fn victor(self) -> Option<EmpireId> {
        match self {
            Self::Victory(owner) => Some(owner),
            Self::MutualElimination => None,
        }
    }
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
                    transdimensional: g.empires[&s.owner].race(c).trait_levels[29] == 1,
                    cybernetic: g.empires[&s.owner].race(c).trait_levels[17] != 0,
                    phase_turns: if has("phasing_cloak") { 10 } else { 0 },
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
                speed: q.combat_speed
                    + 4 * i32::from(g.empires[&s.owner].race(c).trait_levels[29] == 1),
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
                        selection: BankSelection::Ready,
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
                defensive_range: 0,
            };
            let mut unit = unit;
            if let Some(force) = g.monsters.forces.get(&s.owner)
                && !matches!(force.kind.as_str(), "antaran_raid" | "antares_defense")
            {
                unit.crew = s.battle_wear.crew.unwrap_or(255);
                unit.systems.monster = Some(force.kind.clone());
            }
            unit.systems.internals.computer_bonus = c
                .equipment
                .computers
                .iter()
                .find(|v| v.tech == q.computer)
                .map_or(0, |v| v.value);
            unit.systems.internals.impervious_armor = q.armor == "xentronium_armor";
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
            cue_cursor: 0,
            effects: VecDeque::new(),
            extra: false,
            second_side: false,
            defender_first: g
                .monsters
                .forces
                .get(&t.defender)
                .is_some_and(|v| matches!(v.kind.as_str(), "antaran_raid" | "antares_defense")),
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
        for s in &mut b.ships {
            s.fit_internals(c);
        }
        b.form_up(g.player_empire);
        b.begin_pass(false);
        b.rotate_orbitals(c, None)?;
        Ok(b)
    }
    fn begin_pass(&mut self, extra: bool) {
        self.second_side = false;
        self.start_side(extra);
    }
    fn start_side(&mut self, extra: bool) {
        self.extra = extra;
        let side = if self.second_side ^ self.defender_first {
            self.target.defender
        } else {
            self.target.attacker
        };
        let mut ids: Vec<_> = self
            .ships
            .iter()
            .filter(|s| {
                s.live()
                    && !s.systems.captured
                    && !self.in_stasis(s.id)
                    && (self.initiative || s.owner == side)
                    && (s.systems.planet.is_none() || s.banks.iter().any(|b| b.working > 0))
                    && (!extra || s.has("time_warp_facilitator"))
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
    fn rotate_orbitals(
        &mut self,
        c: &ContentRegistry,
        mut rng: Option<&mut SimRng>,
    ) -> Result<(), CommandError> {
        if self.order.is_empty() {
            return Ok(());
        }
        for index in 0..self.ships.len() {
            let id = BattleId(index);
            if !matches!(self.ships[index].ship, CombatObject::Installation { .. })
                || self.ships[index].ship.surface()
                || self.in_stasis(id)
                || self.ships[index].systems.captured
            {
                continue;
            }
            for _ in 0..2 {
                let s = &mut self.ships[index];
                if !s.live() {
                    break;
                }
                let before = s.facing;
                s.facing = (before + 1) % 16;
                let (pos, after) = (s.position, s.facing);
                self.visual(
                    pos,
                    pos,
                    String::new(),
                    BattleVisual::Motion {
                        ship: id,
                        before,
                        after,
                    },
                );
                if let Some(r) = rng.as_deref_mut() {
                    self.reaction(c, r, id, pos)?;
                }
            }
        }
        Ok(())
    }
    pub(crate) fn take_cues(&mut self) -> Vec<CombatCue> {
        self.cue_cursor = 0;
        std::mem::take(&mut self.cues)
    }
    pub fn active(&self) -> Option<&BattleShip> {
        self.order.front().and_then(|i| self.ships.get(i.0))
    }
    pub fn winner(&self) -> Option<TacticalOutcome> {
        let holds = |side| {
            self.ships.iter().any(|s| {
                s.owner == side
                    && s.live()
                    && !s.systems.captured
                    && s.systems
                        .planet
                        .as_ref()
                        .is_none_or(|p| p.batteries.iter().any(|b| !b.lost))
            })
        };
        match (holds(self.target.attacker), holds(self.target.defender)) {
            (false, false) => Some(TacticalOutcome::MutualElimination),
            (_, false) => Some(TacticalOutcome::Victory(self.target.attacker)),
            (false, true) => Some(TacticalOutcome::Victory(self.target.defender)),
            _ if self.round > 50 => Some(TacticalOutcome::Victory(self.target.defender)),
            _ => None,
        }
    }
    fn effect(&mut self, from: Cell, to: Cell, text: String) {
        self.visual(from, to, text, BattleVisual::Notice)
    }
    fn visual(&mut self, from: Cell, to: Cell, text: String, visual: BattleVisual) {
        let cues = self.cues[self.cue_cursor.min(self.cues.len())..].to_vec();
        self.cue_cursor = self.cues.len();
        let sequence = self
            .effects
            .back()
            .map_or(1, |last| last.sequence.saturating_add(1));
        self.effects.push_back(BattleEffect {
            sequence,
            visual,
            cues,
            hits: None,
            before_hit: None,
            from,
            to,
            text,
        });
    }
    fn impact(&mut self, shot: Shot, from: Cell, target: BattleId, hits: u32, before: [i32; 4]) {
        let ship = &self.ships[target.0];
        let weapon = shot.weapon;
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
        let facing = ship.face_hit(from);
        self.visual(
            from,
            ship.position,
            result,
            BattleVisual::Shot {
                source: shot.source,
                target,
                weapon: weapon.into(),
                count: shot.count,
                mods: shot.mods,
                shield: (before[0] - after[0]).max(0),
                physical: (before[1] + before[2] + before[3] - after[1] - after[2] - after[3])
                    .max(0),
            },
        );
        if let Some(effect) = self.effects.back_mut() {
            effect.hits = Some(hits);
            effect.before_hit = Some((facing, before));
        }
    }
    fn order_impact(&mut self, first: usize) {
        if first + 1 >= self.effects.len() {
            return;
        }
        let sequence = self.effects[first].sequence;
        let mut shot = self.effects.pop_back().unwrap();
        let nested = &mut self.effects[first];
        std::mem::swap(&mut nested.cues, &mut shot.cues);
        self.effects.insert(first, shot);
        for (offset, e) in self.effects.iter_mut().skip(first).enumerate() {
            e.sequence = sequence + offset as u64;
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
                && t.systems.phase_turns > 0
                && s.weapon_range(t) > 1)
        {
            return Err(error("Target is phased or in stasis"));
        }
        if !s.live()
            || !b.ready
            || b.selection != BankSelection::Ready
            || b.working == 0
            || b.recharge > 0
        {
            return Err(error("Bank unavailable"));
        }
        if !s.bears(t, b.fit.arc) {
            return Err(error("Outside firing arc"));
        }
        let range = s.weapon_range(t);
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
        (0..2).all(|axis| (0..self.size[axis]).contains(&p[axis]))
            && !self
                .antares_planet
                .is_some_and(|a| (0..2).all(|i| (a[i]..a[i] + 6).contains(&p[i])))
            && !self.ships.iter().any(|s| s.live() && s.occupies(p))
    }
    pub fn can_retreat(&self, s: &BattleShip) -> bool {
        s.ship.ship_id().is_some()
            && s.engines > 0
            && !s.systems.tractored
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
        while self.effects.len() > 48 {
            self.effects.pop_front();
        }
        let s = &self.ships[id.0];
        let from = s.position;
        match action {
            Maneuver::CycleBank(n) => {
                let b = self.ships[id.0]
                    .banks
                    .get_mut(n)
                    .ok_or(error("Unknown weapon bank"))?;
                b.selection = match b.selection {
                    BankSelection::Ready => BankSelection::Standby,
                    BankSelection::Standby => BankSelection::Off,
                    BankSelection::Off => BankSelection::Ready,
                };
            }
            Maneuver::Select(other) => {
                if self.initiative
                    || !self.order.contains(&other)
                    || self.ships[other.0].owner != s.owner
                {
                    return Err(error("Ship is not eligible in this pass"));
                }
                self.order.retain(|i| *i != other);
                self.order.push_front(other);
            }
            Maneuver::EndTurn => {
                let owner = s.owner;
                for unit in self
                    .order
                    .iter()
                    .copied()
                    .filter(|i| self.ships[i.0].owner == owner)
                    .collect::<Vec<_>>()
                {
                    self.reserve(c, unit);
                    self.order.retain(|i| *i != unit);
                }
            }
            Maneuver::Face(to) => self.rotate(c, rng, id, heading(from, to), from)?,
            Maneuver::Turn(step) => {
                if !matches!(step, -1 | 1) {
                    return Err(error("Invalid turn"));
                }
                self.rotate(
                    c,
                    rng,
                    id,
                    (s.facing as i8 + step).rem_euclid(16) as u8,
                    from,
                )?;
            }
            Maneuver::Move(to) => self.move_ship(c, rng, id, to)?,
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
            Maneuver::ReleaseStasis(target) => {
                let source = self
                    .ships
                    .iter()
                    .position(|ship| ship.owner == s.owner && ship.systems.stasis == Some(target))
                    .ok_or(error("No friendly stasis field holds this target"))?;
                self.ships[source].systems.stasis = None;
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
                self.ships[id.0].engines = 0;
                self.destroy(rng, id);
            }
            Maneuver::Teleport(to) => {
                if !(s.has("sub_space_teleporter") || s.has("phase_shifter"))
                    || s.systems.displaced
                    || !self.fits(s, to)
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
                for _ in 0..18 {
                    rng.next_u64();
                }
                self.visual(
                    from,
                    to,
                    "Displacement".into(),
                    BattleVisual::Device {
                        weapon: "sub_space_teleporter".into(),
                    },
                );
                self.reaction(c, rng, id, to)?;
            }
            Maneuver::Wait => {
                let owner = s.owner;
                self.ships[id.0].waited = true;
                self.order.pop_front();
                let i = if self.initiative {
                    self.order.len()
                } else {
                    self.order
                        .iter()
                        .position(|v| self.ships[v.0].owner != owner)
                        .unwrap_or(self.order.len())
                };
                self.order.insert(i, id);
            }
            Maneuver::Done => {
                self.reserve(c, id);
                self.order.pop_front();
            }
            Maneuver::Retreat => {
                if !self.can_retreat(s) {
                    return Err(error(
                        "Retreat needs working engines and a clear warp field",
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
                self.visual(
                    pos,
                    pos,
                    format!("{name} withdrew"),
                    BattleVisual::Device {
                        weapon: "withdraw".into(),
                    },
                );
                continue;
            }
            if !self.extra {
                let side = if self.second_side ^ self.defender_first {
                    self.target.defender
                } else {
                    self.target.attacker
                };
                self.seek_groups(c, rng, None, None, (!self.initiative).then_some(side))?;
                if self.winner().is_some() {
                    return Ok(());
                }
            }
            if !self.initiative && !self.second_side {
                self.second_side = true;
                self.start_side(self.extra);
                self.rotate_orbitals(c, Some(rng))?;
                continue;
            }
            if !self.extra {
                self.begin_pass(true);
                self.rotate_orbitals(c, Some(rng))?;
                continue;
            }
            self.sustained_damage(rng);
            for group in &mut self.projectiles {
                group.travel_spent = 0;
                group.resting = false;
            }
            self.round += 1;
            for s in &mut self.ships {
                let mut budget =
                    s.shield_max * (if s.has("shield_capacitors") { 100 } else { 30 }) / 100;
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
            self.rotate_orbitals(c, Some(rng))?;
        }
    }
    fn reserve(&mut self, c: &ContentRegistry, id: BattleId) {
        let s = &self.ships[id.0];
        let armed = s.banks.iter().any(|b| {
            b.ready
                && b.working > 0
                && b.selection != BankSelection::Off
                && b.fit.modifications & 6 == 0
                && weapon(c, &b.fit.weapon).is_ok_and(|w| w.kind == WeaponKind::Beam)
        });
        let range = if armed {
            self.ships
                .iter()
                .filter(|t| t.live() && t.owner != s.owner && !t.systems.captured)
                .map(|t| (t.cost_to(s.position) - t.current_speed()).clamp(1, 24))
                .min()
                .unwrap_or(24)
        } else {
            0
        };
        self.ships[id.0].defensive_range = range;
        self.ships[id.0].reserved = true;
    }
    fn reaction(
        &mut self,
        c: &ContentRegistry,
        rng: &mut SimRng,
        target: BattleId,
        destination: Cell,
    ) -> Result<(), CommandError> {
        self.seek_groups(c, rng, Some(target), None, None)?;
        for i in 0..self.ships.len() {
            if !self.ships[target.0].live() {
                break;
            }
            let s = &self.ships[i];
            if !s.reserved
                || s.owner == self.ships[target.0].owner
                || !s.live()
                || s.systems.cloaked
                || self.in_stasis(s.id)
                || s.defensive_range <= 0
            {
                continue;
            }
            let banks: Vec<_> = s
                .banks
                .iter()
                .enumerate()
                .filter(|(n, b)| {
                    weapon(c, &b.fit.weapon).is_ok_and(|w| w.kind == WeaponKind::Beam)
                        && b.fit.modifications & 6 == 0
                        && self.inspect_fire(c, s.id, *n, target).is_ok()
                })
                .map(|(n, _)| n)
                .collect();
            let offset = self.ships[target.0].width() / 2;
            let current = s
                .range_to_contact(self.ships[target.0].position.map(|v| v + offset))
                .max(1);
            let arrival = destination.map(|v| v + offset);
            if banks.is_empty()
                || current > 8
                || current > s.range_to_contact(arrival)
                || roll(rng, 100) > (9 - current) * 100 / (9 - (s.defensive_range + 2) / 3).max(1)
            {
                continue;
            }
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
        let range = self.ships[source.0].weapon_range(&self.ships[target.0]);
        let s = &mut self.ships[source.0];
        let repeat_beam = s.has("hyper_x_capacitors");
        let repeat_missile = s.has("fast_missile_racks");
        let analyzer = s.has("structural_analyzer");
        let achilles = s.has("achilles_targeting_unit");
        s.systems.cloaked = false;
        s.systems.cloak_delay = 1;
        let energy = std::mem::take(&mut s.systems.energy);
        if energy > 0 && range < 8 {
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
                durability: w.projectile_hits * (1 + i32::from(mods & 2048 != 0)),
                travel_spent: 0,
                resting: false,
                damage: 0,
            });
            self.next_projectile += 1;
            self.visual(
                from,
                from,
                format!(
                    "{} launched {} × {}",
                    self.ships[source.0].name, count, w.id
                ),
                BattleVisual::Launch {
                    group: self.next_projectile - 1,
                    count,
                    weapon: w.id.clone(),
                },
            );
            if w.id == "proton_torpedoes" {
                self.seek_groups(c, rng, None, Some(self.next_projectile - 1), None)?;
            }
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
            self.ships[target.0].beam_defense(),
            self.ships[source.0].weapon_range(&self.ships[target.0]),
        );
        let packet = self.effects.len();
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
                self.visual(
                    to,
                    to,
                    String::new(),
                    BattleVisual::Device {
                        weapon: "reflection".into(),
                    },
                );
                let shield = self.ships[source.0].defenses_from(to);
                self.cues.push(CombatCue::ShieldContact {
                    hull: self.ships[target.0].hull.min(6) as u8,
                    reflected: true,
                });
                self.beam_strike(rng, source, to, damage, profile.mods, w.flags);
                self.impact(
                    Shot {
                        source: target,
                        weapon: &w.id,
                        count: 1,
                        mods: profile.mods,
                    },
                    to,
                    source,
                    1,
                    shield,
                );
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
        self.impact(
            Shot {
                source,
                weapon: &w.id,
                count,
                mods,
            },
            from,
            target,
            hits,
            before,
        );
        self.order_impact(packet);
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
        if self.hit(rng, target, from, damage, mods, flags) {
            self.destroy(rng, target);
        }
    }
    fn hit(
        &mut self,
        rng: &mut SimRng,
        target: BattleId,
        from: Cell,
        damage: i32,
        mods: u16,
        flags: u16,
    ) -> bool {
        if self.ships[target.0].systems.planet.is_some() {
            for _ in 0..if mods & 256 != 0 { 4 } else { 1 } {
                self.hit_planet(rng, target, damage, flags);
            }
            return false;
        }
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
                    self.cues.push(CombatCue::ShieldContact {
                        hull: s.hull.min(6) as u8,
                        reflected: false,
                    });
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
            let bypass =
                mods & 8 != 0 && !s.has("heavy_armor") && !s.systems.internals.impervious_armor;
            if !bypass {
                let plating = left.min(s.armor);
                s.armor -= plating;
                left -= plating;
            }
            if left > 0 {
                s.penetrate(rng, left, bypass, mods & 8192 != 0);
                if s.structure == 0 || (s.engines == 0 && s.speed > 0) {
                    return true;
                }
            }
        }
        false
    }
    fn destroy(&mut self, rng: &mut SimRng, id: BattleId) {
        let s = &mut self.ships[id.0];
        if !s.live() {
            return;
        }
        let breach = s.structure > 0 && s.engines == 0 && s.speed > 0;
        let monster_sound = match s.systems.monster.as_deref() {
            Some("space_dragon") => Some(65),
            Some("space_hydra") => Some(62),
            Some("space_amoeba") => Some(63),
            _ => None,
        };
        if let Some(cue) = monster_sound {
            self.cues.push(CombatCue::Sample(cue));
        } else if s.has("quantum_detonator") {
            self.cues
                .extend([CombatCue::Sample(25), CombatCue::Sample(8)]);
        } else if breach {
            self.cues
                .extend([CombatCue::Sample(47), CombatCue::Sample(8)]);
            if roll(rng, 10) == 1 {
                self.cues.push(CombatCue::Sample(33));
            }
        } else {
            self.cues.push(CombatCue::Sample(match s.hull {
                0 => 29,
                5 => 30,
                _ => 24,
            }));
            if s.hull == 5 {
                self.cues.push(CombatCue::Sample(43));
            }
        }
        let detonator = s.has("quantum_detonator");
        let crystal = s.systems.monster.as_deref() == Some("space_crystal");
        s.status = TacticalStatus::Destroyed;
        s.structure = 0;
        let (cell, power, name) = (
            s.position,
            s.engines_max * 5 * if detonator { 3 } else { 1 },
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
        self.visual(
            cell,
            cell,
            format!("{name} exploded"),
            BattleVisual::Blast {
                victim: id,
                wave: breach || detonator,
                detonator,
            },
        );
        if !breach && !detonator {
            return;
        }
        self.refresh_links();
        // Both installed spherical death resources have radius 135 at 20 pixels per cell.
        let origin = self.ships[id.0].center_in_pixels();
        let distance = |at: [i64; 2]| (at[0] - origin[0]).pow(2) + (at[1] - origin[1]).pow(2);
        let bound =
            |d: i64| (i64::from(power) * (100 - d * 100 / (135 * 135)) / 100).max(1) as usize;
        self.projectiles.retain_mut(|group| {
            let d = distance(group.position.map(|v| i64::from(v) * 20 + 10));
            if d > 135 * 135 || group.weapon.ends_with("_torpedoes") {
                return true;
            }
            let threshold = (bound(d) * 25 / group.durability.max(1) as usize).min(100) as i32;
            group.count -= (0..group.count)
                .filter(|_| roll(rng, 100) <= threshold)
                .count() as u16;
            group.count > 0
        });
        let mut casualties = Vec::new();
        for other in 0..self.ships.len() {
            let t = &self.ships[other];
            let d = distance(t.center_in_pixels());
            if !t.live() || t.ship.surface() || self.in_stasis(t.id) || d > 135 * 135 {
                continue;
            }
            let mut damage = 0;
            for _ in 0..=t.hull {
                damage += if roll(rng, bound(d)) > 1 {
                    roll(rng, bound(d))
                } else {
                    1
                };
            }
            if self.hit(rng, BattleId(other), cell, damage, 0, 0) {
                casualties.push(BattleId(other));
            }
        }
        for next in casualties {
            self.destroy(rng, next);
        }
    }
}
struct Shot<'a> {
    source: BattleId,
    weapon: &'a str,
    count: u16,
    mods: u16,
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
        self.damage_at(roll(rng, 100))
    }
    fn damage_at(&self, roll: i32) -> Option<i32> {
        let Self {
            threshold,
            aim,
            lo,
            hi,
            ..
        } = *self;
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
        c: &ContentRegistry,
        b: &TacticalBattle,
        outcome: TacticalOutcome,
    ) -> Result<BattleReport, CommandError> {
        let t = b.target;
        let mut ships = vec![];
        let winner = outcome.victor();
        let attacker_won = winner == Some(t.attacker);
        let experience = (b
            .ships
            .iter()
            .filter(|s| Some(s.owner) != winner && s.status == TacticalStatus::Destroyed)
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
                if Some(owner) == winner && u.status != TacticalStatus::Destroyed {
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
            if unit.is_some_and(|u| {
                (u.systems.engineer > 0 || u.has("automated_repair_unit"))
                    && u.status != TacticalStatus::Destroyed
            }) {
                s.structure_damage = 0;
                s.armor_damage = 0;
                s.battle_wear.banks.clear();
                s.battle_wear.engine_damage = 0;
            }
            let fate = if unit.is_some_and(|u| u.status == TacticalStatus::Destroyed)
                || unit.is_none()
                    && Some(owner) != winner
                    && !b.ships.iter().any(|u| {
                        u.owner == owner
                            && u.ship.ship_id().is_some()
                            && u.status != TacticalStatus::Destroyed
                    }) {
                ShipFate::Destroyed
            } else if Some(owner) != winner
                || unit.is_some_and(|u| u.status == TacticalStatus::Escaped)
            {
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
        let colony_strength = |g: &Self| -> SurfaceCasualties {
            t.planet
                .and_then(|p| g.planets[&p].colony_id)
                .and_then(|id| g.colonies.get(&id))
                .map_or_else(Default::default, |col| SurfaceCasualties {
                    population: col.population(),
                    marines: col.occupation.marines,
                    armor: col.occupation.armor,
                })
        };
        let before = colony_strength(self);
        let mut lost_buildings = vec![];
        for s in &b.ships {
            if let Some(planet) = &s.systems.planet {
                for battery in planet.batteries.iter().filter(|b| b.lost) {
                    if self
                        .colonies
                        .get_mut(&planet.colony)
                        .is_some_and(|col| col.buildings.remove(&battery.building))
                    {
                        lost_buildings.push(battery.building.clone());
                    }
                }
                let mut hits = planet.conventional_hits;
                while hits > 0
                    && self
                        .colonies
                        .get(&planet.colony)
                        .is_some_and(|p| !p.residents.is_empty())
                {
                    if let crate::occupation::SurfaceLoss::Building(k) =
                        self.conventional_hit(c, planet.colony, &mut hits)?
                    {
                        lost_buildings.push(k);
                    }
                }
                if self
                    .colonies
                    .get(&planet.colony)
                    .is_some_and(|p| p.residents.is_empty())
                {
                    lost_buildings.extend(self.colonies[&planet.colony].buildings.iter().cloned());
                    self.destroy_settlement(planet.colony);
                }
            }
            if let CombatObject::Installation { colony, building } = &s.ship
                && (s.status == TacticalStatus::Destroyed
                    || self
                        .colonies
                        .get(colony)
                        .is_some_and(|col| s.owner != col.owner))
            {
                if let Some(col) = self.colonies.get_mut(colony) {
                    col.buildings.remove(building);
                }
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
        let after = colony_strength(self);
        Ok(BattleReport {
            surface_losses: SurfaceCasualties {
                population: before.population.saturating_sub(after.population),
                marines: before.marines.saturating_sub(after.marines),
                armor: before.armor.saturating_sub(after.armor),
            },
            target: t,
            attacker_won,
            mutual_elimination: winner.is_none(),
            rounds: b.round.min(50),
            ships,
            lost_buildings,
        })
    }
}
impl TacticalBattle {
    pub(crate) fn valid(&self, g: &GameState) -> bool {
        self.size.iter().all(|n| *n > 0 && *n <= i32::MAX / 80)
            && g.battle_targets(self.target.fleet).contains(&self.target)
            && self.round > 0
            && self.active().is_some()
            && self.winner().is_none()
            && self.ships.iter().enumerate().all(|(i, s)| {
                s.id.0 == i
                    && s.facing < 16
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
                        CombatObject::Planet { world } => {
                            Some(*world) == self.target.planet
                                && s.systems.planet.as_ref().is_some_and(|d| {
                                    g.colonies.contains_key(&d.colony)
                                        && d.width > 0
                                        && d.width <= self.size[0].min(self.size[1])
                                        && d.durability > 0
                                        && d.batteries.iter().all(|battery| {
                                            battery.banks.start <= battery.banks.end
                                                && battery.banks.end <= s.banks.len()
                                        })
                                })
                        }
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
mod tests;
