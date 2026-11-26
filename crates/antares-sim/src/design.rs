//! Fitting and pricing a blueprint is independent of the colony UI and its draft.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
pub struct StrengthRules {
    pub range_hit: [i32; 9],
    pub range_damage: [i32; 9],
    pub drive_speed: Vec<i32>,
    pub crew_attack: [i32; 5],
    pub damage_modifiers: [i32; 11],
    pub crew_thresholds: [u32; 4],
}
#[derive(Debug, Deserialize)]
pub struct Equipment {
    pub ground_gear: Vec<GroundGear>,
    pub orbitals: Vec<OrbitalClass>,
    pub strength: StrengthRules,
    pub templates: Vec<StartingTemplate>,
    pub classes: Vec<CombatHull>,
    pub weapons: Vec<Weapon>,
    pub specials: Vec<SpecialSystem>,
    pub modifiers: Vec<Modification>,
    pub drives: Vec<Drive>,
    pub shields: Vec<Electronics>,
    pub computers: Vec<Electronics>,
    pub armor: Vec<Armor>,
    pub fuel: Vec<Fuel>,
}
#[derive(Debug, Deserialize)]
pub struct OrbitalClass {
    pub tactical_hp: i32,
    pub space: i32,
    pub crew: u16,
    pub building: String,
    pub hits: i32,
    pub beams: u16,
    pub missiles: u16,
    pub dodge: i32,
}
#[derive(Debug, Deserialize)]
pub struct CombatHull {
    #[serde(default)]
    pub computer_hits: i32,
    #[serde(default)]
    pub shield_hits: i32,
    pub crew: u16,
    pub engines: i32,
    pub dodge: i32,
    pub net_chance: i32,
    pub id: String,
    pub price: i32,
    pub space: i32,
    pub structure: i32,
    pub armor: i32,
    pub hits: i32,
    pub strategic: [i32; 4],
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub enum EquipmentAccess {
    Player,
    Npc,
    Empty,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum WeaponKind {
    Beam,
    Missile,
    Torpedo,
    Bomb,
    Craft,
    Device,
}
#[derive(Debug, Deserialize)]
pub struct Weapon {
    #[serde(default)]
    pub sound: Option<usize>,
    #[serde(default)]
    pub sound_offset_hz: i32,
    #[serde(default)]
    pub rounds_per_launcher: u16,
    #[serde(default)]
    pub projectile_picture: Option<usize>,
    #[serde(default)]
    pub projectile_speed: i32,
    #[serde(default)]
    pub projectile_hits: i32,
    #[serde(default)]
    pub projectile_defense: i32,
    pub flags: u16,
    pub min_damage: i32,
    pub max_damage: i32,
    pub id: String,
    pub access: EquipmentAccess,
    pub kind: WeaponKind,
    pub price: i32,
    pub space: i32,
    pub damage: i32,
    pub modifications: u16,
    pub priority: i32,
    pub shrink: u8,
}
#[derive(Debug, Deserialize)]
pub struct SpecialSystem {
    pub id: String,
    pub access: EquipmentAccess,
    pub price: Vec<i32>,
    pub space: Vec<i32>,
    pub excludes: Vec<String>,
    pub shrink: u8,
    pub group: i32,
    pub value: i32,
}
#[derive(Debug, Deserialize)]
pub struct Modification {
    pub bit: u8,
    pub level: usize,
    pub price: i32,
    pub space: i32,
}
#[derive(Debug, Deserialize)]
pub struct Drive {
    pub tech: String,
    pub price: Vec<i32>,
    pub space: Vec<i32>,
    pub minimum: Vec<i32>,
    pub maximum: Vec<i32>,
    pub warp: i32,
}
#[derive(Debug, Deserialize)]
pub struct Electronics {
    pub tech: String,
    pub price: Vec<i32>,
    pub space: Vec<i32>,
    pub value: i32,
}
#[derive(Debug, Deserialize)]
pub struct Armor {
    pub tech: String,
    pub price_percent: i32,
    pub protection: i32,
}
#[derive(Debug, Deserialize)]
pub struct Fuel {
    pub tech: String,
    pub range: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiringArc {
    Forward,
    ForwardExtended,
    AftExtended,
    Aft,
    Left,
    Right,
    All,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponBank {
    pub weapon: String,
    pub count: u16,
    pub arc: FiringArc,
    pub ammunition: u8,
    pub modifications: u16,
}
impl WeaponBank {
    pub fn standard(w: &Weapon, count: u16) -> Self {
        Self {
            weapon: w.id.clone(),
            count,
            arc: if w.kind == WeaponKind::Beam {
                FiringArc::Forward
            } else {
                FiringArc::All
            },
            ammunition: if w.kind == WeaponKind::Missile { 2 } else { 0 },
            modifications: 0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    #[serde(default)]
    pub picture_variant: u8,
    pub shield: Option<String>,
    pub computer: Option<String>,
    pub name: String,
    pub hull: String,
    pub banks: Vec<WeaponBank>,
    pub specials: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FuelRange {
    Limited(i32),
    Unlimited,
}
impl FuelRange {
    pub fn parsecs(&self) -> f32 {
        match self {
            Self::Limited(n) => *n as f32,
            Self::Unlimited => f32::INFINITY,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipQuote {
    pub price: i32,
    pub site_adjustment: i32,
    pub capacity: i32,
    pub used: i32,
    pub range: FuelRange,
    pub warp: i32,
    pub combat_speed: i32,
    pub attack: i32,
    pub defense: i32,
    pub missile_defense: i32,
    pub structure: i32,
    pub plating: i32,
    pub absorption: i32,
    pub drive: String,
    pub armor: String,
    pub shield: String,
    pub computer: String,
    pub fuel: String,
}
impl ShipQuote {
    pub fn free_space(&self) -> i32 {
        self.capacity - self.used
    }
}

fn mini_price(base: i32, stage: usize) -> i32 {
    let percent = [100, 75, 55, 40, 30, 25][stage.min(5)];
    ((i64::from(base) * percent / 100) as i32).max(i32::from(base > 0))
}
fn mini_space(base: i32, stage: usize, kind: u8) -> i32 {
    if kind >= 2 || base <= 0 {
        return base;
    }
    let percent = if kind == 0 {
        [100, 80, 65, 50, 35, 25]
    } else {
        [100, 80, 70, 60, 50, 40]
    };
    (((i64::from(base) * percent[stage.min(5)] + 50) / 100) as i32).max(1)
}
impl Empire {
    pub fn miniaturization(&self, c: &ContentRegistry, tech: &str) -> usize {
        let Some(mut field) = c.research_field(tech) else {
            return 0;
        };
        let mut stage = 0;
        while let Some(next) = c
            .fields
            .values()
            .find(|f| f.previous.as_deref() == Some(&field.id) && f.id != field.id)
        {
            if next.kind == FieldKind::Repeatable {
                stage += self.hyper_levels.get(&next.id).copied().unwrap_or(0) as usize;
                break;
            }
            if !self
                .research_fields
                .as_ref()
                .is_some_and(|fs| fs.contains(&next.id))
            {
                break;
            }
            stage += 1;
            field = next;
        }
        stage
    }
    pub fn modifier_mask(&self, c: &ContentRegistry, w: &Weapon) -> u16 {
        let level = self.miniaturization(c, &w.id);
        c.equipment
            .modifiers
            .iter()
            .filter(|m| {
                m.bit > 0
                    && if m.bit == 13 {
                        w.kind == WeaponKind::Missile
                            && self.known_techs.contains("emissions_guidance_system")
                    } else {
                        w.modifications & (1 << m.bit) != 0 && level >= m.level
                    }
            })
            .fold(0, |mask, m| mask | 1 << m.bit)
    }
    pub fn ship_price(&self, c: &ContentRegistry, price: i32) -> i32 {
        if self.known_techs.contains("confederation") {
            (price + 2) / 3
        } else if self.race(c).government == Government::Feudal {
            (2 * price + 2) / 3
        } else {
            price
        }
    }
    fn equipment_access(&self, key: &str, access: &EquipmentAccess) -> Result<(), CommandError> {
        if *access != EquipmentAccess::Player {
            return Err(missing("player equipment", key));
        }
        if !self.known_techs.contains(key) {
            return Err(CommandError::MissingTech(key.into()));
        }
        Ok(())
    }
    pub fn fit_quote(&self, c: &ContentRegistry, b: &Blueprint) -> Result<ShipQuote, CommandError> {
        let eq = &c.equipment;
        let h = eq
            .classes
            .iter()
            .position(|h| h.id == b.hull)
            .ok_or_else(|| missing("combat hull", &b.hull))?;
        let hull = &eq.classes[h];
        let known = |key: &str| self.known_techs.contains(key);
        let armor = eq
            .armor
            .iter()
            .rev()
            .find(|x| known(&x.tech))
            .unwrap_or(&eq.armor[1]);
        let drive = eq
            .drives
            .iter()
            .rev()
            .find(|x| known(&x.tech))
            .unwrap_or(&eq.drives[0]);
        let shield = eq
            .shields
            .iter()
            .rev()
            .find(|x| {
                (known(&x.tech) || x.tech == "none")
                    && b.shield.as_ref().is_none_or(|k| k == &x.tech)
                    && !b.specials.iter().any(|s| s == "damper_field")
            })
            .unwrap_or(&eq.shields[0]);
        let computer = eq
            .computers
            .iter()
            .rev()
            .find(|x| {
                (known(&x.tech) || x.tech == "none")
                    && b.computer.as_ref().is_none_or(|k| k == &x.tech)
            })
            .unwrap_or(&eq.computers[0]);
        let fuel = eq.fuel.iter().rev().find(|x| known(&x.tech));
        let stage = |tech: &str| self.miniaturization(c, tech);
        if b.shield.as_ref().is_some_and(|k| k != &shield.tech)
            || b.computer.as_ref().is_some_and(|k| k != &computer.tech)
        {
            return Err(CommandError::Order(
                "Selected shield or computer unavailable",
            ));
        }
        let capacity = hull.space * if known("megafluxers") { 125 } else { 100 } / 100;
        let mut price = hull.price
            + hull.price * armor.price_percent / 100
            + mini_price(drive.price[h], stage(&drive.tech))
            + mini_price(shield.price[h], stage(&shield.tech))
            + mini_price(computer.price[h], stage(&computer.tech));
        let mut used = mini_space(drive.space[h], stage(&drive.tech), 1)
            + mini_space(shield.space[h], stage(&shield.tech), 0);
        let tactical = self.ship_rules == ShipRules::Tactical;
        for bank in &b.banks {
            let w = eq
                .weapons
                .iter()
                .find(|w| w.id == bank.weapon)
                .ok_or_else(|| missing("weapon", &bank.weapon))?;
            if tactical {
                self.equipment_access(&w.id, &w.access)?;
                if bank.count == 0
                    || bank.modifications & !self.modifier_mask(c, w) != 0
                    || bank.modifications & 6 == 6
                    || w.kind == WeaponKind::Missile
                        && ![2, 5, 10, 15, 20].contains(&bank.ammunition)
                    || w.kind != WeaponKind::Missile && bank.ammunition != 0
                    || !matches!(w.kind, WeaponKind::Beam | WeaponKind::Missile)
                        && bank.arc != FiringArc::All
                {
                    return Err(CommandError::Order(
                        "Invalid weapon count, magazine, arc or modification",
                    ));
                }
            }
            let arc = if w.kind == WeaponKind::Beam {
                match bank.arc {
                    FiringArc::ForwardExtended
                    | FiringArc::AftExtended
                    | FiringArc::Left
                    | FiringArc::Right => 25,
                    FiringArc::All => 50,
                    _ => 0,
                }
            } else {
                0
            };
            let ammo = if w.kind == WeaponKind::Missile {
                match bank.ammunition {
                    2 => 10,
                    5 => 20,
                    10 => 30,
                    15 => 35,
                    20 => 40,
                    _ => 0,
                }
            } else {
                0
            };
            let scaled = |base: i32, expense: bool| {
                let mut mount = 100;
                let mut other = 100 + arc;
                for m in eq
                    .modifiers
                    .iter()
                    .filter(|m| bank.modifications & (1 << m.bit) != 0)
                {
                    let add = if expense { m.price } else { m.space };
                    if matches!(m.bit, 1 | 2) {
                        mount += add
                    } else if m.bit >= 3 {
                        other += add
                    }
                }
                (base + ammo) * mount / 100 * other / 100
            };
            let count = i32::from(bank.count);
            let level = stage(&w.id);
            price = price
                .checked_add(mini_price(
                    scaled(w.price, true)
                        .checked_mul(count)
                        .ok_or(CommandError::LimitReached)?,
                    level,
                ))
                .ok_or(CommandError::LimitReached)?;
            used = used
                .checked_add((count * mini_space(scaled(w.space, false), level, w.shrink)).max(1))
                .ok_or(CommandError::LimitReached)?;
        }
        let mut fitted = BTreeSet::new();
        for key in &b.specials {
            let s = eq
                .specials
                .iter()
                .find(|s| s.id == *key)
                .ok_or_else(|| missing("special", key))?;
            if tactical {
                self.equipment_access(key, &s.access)?;
                if !fitted.insert(key)
                    || s.excludes
                        .iter()
                        .any(|k| b.specials.contains(k) && k != key)
                    || shield.value == 0
                        && matches!(
                            key.as_str(),
                            "hard_shields" | "multi_phased_shields" | "shield_capacitors"
                        )
                {
                    return Err(CommandError::Order(
                        "These special systems cannot be fitted together",
                    ));
                }
            }
            let level = if key == "battle_pods" { 0 } else { stage(key) };
            price = price
                .checked_add(mini_price(s.price[h], level))
                .ok_or(CommandError::LimitReached)?;
            used += mini_space(s.space[h], level, s.shrink);
        }
        let has = |key: &str| i32::from(b.specials.iter().any(|s| s == key));
        let occupied = (i64::from(used) * 100 / i64::from(capacity)).min(100) as i32;
        let speed = drive.maximum[h] - occupied * (drive.maximum[h] - drive.minimum[h]) / 100;
        let speed = speed.max(drive.minimum[h]) + 5 * has("augmented_engines");
        let race = self.race(c);
        let bonus = |i: usize| {
            if race.trait_levels[i] == 0 {
                0
            } else {
                i32::from(c.civilization.trait_bonuses[i][race.trait_levels[i] as usize - 1])
            }
        };
        let trans = i32::from(race.trait_levels[29] == 1);
        let defense = 5 * speed
            + 100 * has("inertial_nullifier")
            + 50 * has("inertial_stabilizer")
            + bonus(6)
            + 20 * trans;
        let missile_defense = 70 * has("ecm_jammer")
            + 100 * has("multi_wave_ecm_jammer")
            + 130 * has("wide_area_jammer")
            + 50 * has("inertial_nullifier")
            + 25 * has("inertial_stabilizer")
            + bonus(6) / 2;
        let attack = computer.value + 50 * has("battle_scanner") + bonus(7);
        let range = match fuel {
            Some(f) if f.range == 255 => FuelRange::Unlimited,
            Some(f) => FuelRange::Limited(if has("extended_fuel_tanks") == 1 {
                (3 * f.range + 1) / 2
            } else {
                f.range
            }),
            None => FuelRange::Limited(0),
        };
        let hits =
            |base: i32, key: &str| base * (100 + armor.protection) / 100 * (1 + 2 * has(key));
        let price = self.ship_price(c, if tactical { price } else { hull.price * 3 / 2 });
        Ok(ShipQuote {
            price,
            site_adjustment: 0,
            capacity,
            used,
            range,
            warp: drive.warp + 2 * trans,
            combat_speed: speed,
            attack,
            defense,
            missile_defense,
            structure: hits(hull.structure, "reinforced_hull"),
            plating: hits(hull.armor, "heavy_armor"),
            absorption: shield.value,
            drive: drive.tech.clone(),
            shield: shield.tech.clone(),
            computer: computer.tech.clone(),
            armor: armor.tech.clone(),
            fuel: fuel.map_or_else(|| "none".into(), |f| f.tech.clone()),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct StartingTemplate {
    pub id: String,
    pub hull: String,
    pub weapon: String,
    pub count: u16,
    pub specials: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignRevision {
    pub owner: EmpireId,
    pub id: DesignId,
    pub revision: u32,
    pub fit: Blueprint,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub original: String,
    pub retired: bool,
    pub current: DesignRevision,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FittedShip {
    pub origin: Option<(DesignId, u32)>,
    pub fit: Blueprint,
    pub quote: ShipQuote,
    pub original_price: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignOffer {
    pub owner: EmpireId,
    pub id: DesignId,
    pub revision: u32,
    pub name: String,
    pub hull: String,
    pub price: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reservation {
    #[serde(default)]
    pub veteran: Option<Box<Ship>>,
    pub ship: ShipId,
    pub colony: ColonyId,
    pub owner: EmpireId,
    pub hull: String,
    pub name: String,
    pub price: i32,
    pub fitted: Option<Box<FittedShip>>,
}

impl Blueprint {
    pub fn empty(hull: &str, name: &str) -> Self {
        Self {
            hull: hull.into(),
            picture_variant: 0,
            name: name.into(),
            shield: None,
            computer: None,
            banks: Vec::new(),
            specials: Vec::new(),
        }
    }
}
impl Empire {
    pub(crate) fn initial_library(&mut self, c: &ContentRegistry) {
        if self.ship_rules == ShipRules::Tactical {
            for t in &c.equipment.templates {
                let mut fit = Blueprint::empty(&t.hull, &c.hulls[&t.id].name);
                if self.known_techs.contains(&t.weapon)
                    && let Some(w) = c.equipment.weapons.iter().find(|w| w.id == t.weapon)
                {
                    fit.banks.push(WeaponBank::standard(w, t.count));
                }
                fit.specials.extend(
                    t.specials
                        .iter()
                        .filter(|s| self.known_techs.contains(*s))
                        .cloned(),
                );
                self.insert_initial(&t.id, fit);
            }
        } else {
            for h in &c.equipment.classes {
                self.insert_initial(&h.id, self.standard_design(c, h));
            }
        }
    }
    fn insert_initial(&mut self, original: &str, fit: Blueprint) {
        let id = DesignId(self.library.len() as u32);
        self.library.insert(
            id,
            LibraryEntry {
                original: original.into(),
                retired: false,
                current: DesignRevision {
                    owner: self.id,
                    id,
                    revision: 1,
                    fit,
                },
            },
        );
    }
    fn standard_design(&self, c: &ContentRegistry, h: &CombatHull) -> Blueprint {
        let eq = &c.equipment;
        let mut b = Blueprint::empty(&h.id, &c.hulls[&h.id].name);
        let defaults = ["laser_cannon", "nuclear_missile", "", "nuclear_bomb"];
        for (group, mut count) in h.strategic.iter().copied().enumerate() {
            if group == 0 && self.known_techs.contains("megafluxers") {
                count = count * 3 / 2;
            }
            if count == 0 {
                continue;
            }
            let mut best = eq.weapons.iter().find(|w| w.id == defaults[group]);
            let mut score = 0;
            for w in eq
                .weapons
                .iter()
                .filter(|w| w.access == EquipmentAccess::Player && self.known_techs.contains(&w.id))
            {
                let kind = match w.kind {
                    WeaponKind::Beam => 0,
                    WeaponKind::Missile | WeaponKind::Torpedo => 1,
                    WeaponKind::Device | WeaponKind::Craft => 2,
                    WeaponKind::Bomb => 3,
                };
                if kind != group
                    || w.id == "black_hole_generator"
                        && !matches!(h.id.as_str(), "titan" | "doom_star")
                    || w.id == "stellar_converter" && h.id != "doom_star"
                {
                    continue;
                }
                let rating = if group == 2 { w.priority } else { w.damage };
                if rating > score {
                    best = Some(w);
                    score = rating;
                }
            }
            if let Some(w) = best {
                let mut bank = WeaponBank::standard(w, count as u16);
                bank.arc = FiringArc::All;
                bank.ammunition = if group == 3 { 10 } else { 5 };
                b.banks.push(bank);
            }
        }
        for group in 1..=5 {
            let mut score = 0;
            let mut best = None;
            for s in &eq.specials {
                let eligible = s.group == group
                    || matches!(group, 2 | 5) && s.group == 7
                    || matches!(group, 3 | 4) && s.group == 6;
                if eligible
                    && s.access == EquipmentAccess::Player
                    && self.known_techs.contains(&s.id)
                    && s.value > score
                {
                    score = s.value;
                    best = Some(s);
                }
            }
            if let Some(s) = best
                && !(group == 5 && s.id == "time_warp_facilitator")
                && !b.specials.contains(&s.id)
            {
                b.specials.push(s.id.clone());
            }
        }
        if self.known_techs.contains("hard_shields")
            && !b.specials.iter().any(|s| s == "hard_shields")
        {
            b.specials.push("hard_shields".into());
        }
        b
    }
    pub fn design_offer(
        &self,
        c: &ContentRegistry,
        id: DesignId,
    ) -> Result<DesignOffer, CommandError> {
        let entry = self
            .library
            .get(&id)
            .filter(|e| !e.retired)
            .ok_or(CommandError::UnknownDesign(id))?;
        let rev = &entry.current;
        let quote = self.fit_quote(c, &rev.fit)?;
        Ok(DesignOffer {
            owner: self.id,
            id,
            revision: rev.revision,
            hull: rev.fit.hull.clone(),
            name: rev.fit.name.clone(),
            price: quote.price,
        })
    }
    pub(crate) fn stock_design(&self, key: &str) -> Option<&LibraryEntry> {
        let key = if key == "scout" && self.ship_rules == ShipRules::Strategic {
            "frigate"
        } else {
            key
        };
        self.library
            .values()
            .find(|e| e.original == key && !e.retired)
    }
    pub(crate) fn fitted(
        &self,
        c: &ContentRegistry,
        entry: &LibraryEntry,
    ) -> Result<FittedShip, CommandError> {
        let quote = self.fit_quote(c, &entry.current.fit)?;
        Ok(FittedShip {
            origin: Some((entry.current.id, entry.current.revision)),
            fit: entry.current.fit.clone(),
            original_price: quote.price,
            quote,
        })
    }
    pub(crate) fn refresh_standards(&mut self, c: &ContentRegistry) {
        if self.ship_rules != ShipRules::Strategic {
            return;
        }
        for h in &c.equipment.classes {
            let fit = self.standard_design(c, h);
            if let Some(e) = self.library.values_mut().find(|e| e.original == h.id)
                && e.current.fit != fit
            {
                e.current.fit = fit;
                e.current.revision = e.current.revision.saturating_add(1);
            }
        }
    }
}

impl GameState {
    pub(crate) fn reserve_queue(
        &mut self,
        c: &ContentRegistry,
        colony: ColonyId,
        items: Vec<BuildItem>,
    ) -> Result<Vec<BuildItem>, CommandError> {
        let col = &self.colonies[&colony];
        let e = &self.empires[&col.owner];
        let mut ids = BTreeSet::new();
        let mut next = self.next_ship_id;
        let mut queue = Vec::new();
        for item in items {
            let (hull, name, price, fitted) = match &item {
                BuildItem::Design(o) => {
                    if o.owner != col.owner {
                        return Err(CommandError::NotOwner);
                    }
                    if e.design_offer(c, o.id)? != *o {
                        return Err(CommandError::StaleDesign);
                    }
                    let fitted = e.fitted(c, &e.library[&o.id])?;
                    (
                        o.hull.clone(),
                        o.name.clone(),
                        o.price,
                        Some(Box::new(fitted)),
                    )
                }
                BuildItem::Ship(key) => {
                    let hull = c.hulls.get(key).ok_or_else(|| missing("hull", key))?;
                    if e.stock_design(key).is_none()
                        && (c.equipment.classes.iter().any(|h| h.id == *key)
                            || c.equipment.templates.iter().any(|t| t.id == *key))
                    {
                        return Err(CommandError::Order(
                            "Choose a published design for this hull",
                        ));
                    }
                    let fit = e
                        .stock_design(key)
                        .map(|entry| e.fitted(c, entry))
                        .transpose()?;
                    if e.ship_rules == ShipRules::Tactical
                        && let Some(f) = &fit
                        && f.quote.free_space() < 0
                    {
                        return Err(CommandError::InsufficientSpace(-f.quote.free_space()));
                    }
                    let price = fit
                        .as_ref()
                        .map_or_else(|| e.ship_price(c, hull.cost), |f| f.original_price);
                    let mut physical_hull = key.clone();
                    let mut name = hull.name.clone();
                    if let Some(f) = &fit {
                        name.clone_from(&f.fit.name);
                        let original = c
                            .equipment
                            .templates
                            .iter()
                            .find(|t| t.id == *key)
                            .map_or(key.as_str(), |t| t.hull.as_str());
                        if f.fit.hull != original {
                            self.check_product(c, col, &BuildItem::Ship(f.fit.hull.clone()))?;
                            physical_hull.clone_from(&f.fit.hull);
                        }
                    }
                    (physical_hull, name, price, fit.map(Box::new))
                }
                BuildItem::Reserved(r) => {
                    if !ids.insert(r.ship)
                        || !col.build_queue.contains(&item)
                        || r.colony != colony
                        || r.owner != col.owner
                    {
                        return Err(CommandError::InvalidReservation);
                    }
                    queue.push(item);
                    continue;
                }
                _ => {
                    queue.push(item);
                    continue;
                }
            };
            let ship = ShipId(next);
            next = next.checked_add(1).ok_or(CommandError::LimitReached)?;
            queue.push(BuildItem::Reserved(Box::new(Reservation {
                veteran: None,
                ship,
                colony,
                owner: col.owner,
                hull,
                name,
                price,
                fitted,
            })));
        }
        self.next_ship_id = next;
        Ok(queue)
    }
    pub(crate) fn renew_order(&self, c: &ContentRegistry, r: &Reservation) -> Option<BuildItem> {
        if r.veteran.is_some() {
            return None;
        }
        if let Some((design, _)) = r.fitted.as_ref().and_then(|f| f.origin) {
            self.empires[&r.owner]
                .design_offer(c, design)
                .ok()
                .map(BuildItem::Design)
        } else {
            Some(BuildItem::Ship(r.hull.clone()))
        }
    }
    pub(crate) fn commission(
        &mut self,
        c: &ContentRegistry,
        r: &Reservation,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let col = &self.colonies[&r.colony];
        let star_id = col.star_id;
        let relocation = col.relocation.filter(|target| *target != star_id);
        let fleet_id = match self.fleets.values().find(|f| {
            relocation.is_none()
                && f.owner == r.owner
                && f.location == FleetLocation::Orbiting(star_id)
        }) {
            Some(f) => f.id,
            None => self.orbiting_fleet(r.owner, star_id)?,
        };
        if self.ships.contains_key(&r.ship) {
            return Err(CommandError::InvalidReservation);
        }
        self.ships.insert(
            r.ship,
            Ship {
                encounter_picture: None,
                battle_wear: Default::default(),
                ai_mission: 0,
                captain_attack: r.veteran.as_ref().map_or(0, |s| s.captain_attack),
                structure_damage: 0,
                armor_damage: 0,
                builder: Some(r.owner),
                crew_experience: r.veteran.as_ref().map_or(0, |s| s.crew_experience),
                id: r.ship,
                name: r.veteran.as_ref().map_or_else(
                    || format!("{} {}", r.name, u64::from(r.ship.0) + 1),
                    |s| s.name.clone(),
                ),
                owner: r.owner,
                hull_id: r.hull.clone(),
                recorded_price: r.fitted.as_ref().map_or(r.price, |f| f.original_price),
                fitted: r.fitted.as_deref().cloned(),
            },
        );
        self.fleets.get_mut(&fleet_id).unwrap().ships.push(r.ship);
        if let Some(destination) = relocation
            && self.in_range(r.owner, destination, self.ship_movement(c, r.ship)?.1)
        {
            self.fleets.get_mut(&fleet_id).unwrap().location = FleetLocation::InTransit {
                origin: star_id,
                destination,
            };
        }
        if r.veteran.is_some() {
            events.push(TurnEvent::ShipRefitted {
                ship: r.ship,
                colony: r.colony,
                name: self.ships[&r.ship].name.clone(),
                turn: self.turn,
            });
            return Ok(());
        }
        events.push(TurnEvent::ShipBuilt {
            colony_id: Some(r.colony),
            turn: self.turn,
            ship_id: r.ship,
            fleet_id,
            star_id,
            hull_id: r.hull.clone(),
        });
        Ok(())
    }
    pub(crate) fn refresh_equipment(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
    ) -> Result<(), CommandError> {
        let e = self.empires.get_mut(&owner).unwrap();
        e.refresh_standards(c);
        for col in self.colonies.values_mut().filter(|col| col.owner == owner) {
            for item in &mut col.build_queue {
                if let BuildItem::Reserved(r) = item
                    && let Some(fitted) = &mut r.fitted
                {
                    let current = e.fit_quote(c, &fitted.fit)?;
                    if fitted.quote.drive != current.drive {
                        let h = c
                            .equipment
                            .classes
                            .iter()
                            .position(|h| h.id == fitted.fit.hull)
                            .ok_or_else(|| missing("combat hull", &fitted.fit.hull))?;
                        let drive = c
                            .equipment
                            .drives
                            .iter()
                            .find(|d| d.tech == current.drive)
                            .ok_or_else(|| missing("drive", &current.drive))?;
                        let occupied = (100 * i64::from(fitted.quote.used)
                            / i64::from(fitted.quote.capacity))
                        .clamp(0, 100) as i32;
                        let speed = drive.maximum[h]
                            - occupied * (drive.maximum[h] - drive.minimum[h]) / 100
                            + 5 * i32::from(
                                fitted.fit.specials.iter().any(|s| s == "augmented_engines"),
                            );
                        fitted.quote.defense += 5 * (speed - fitted.quote.combat_speed);
                        fitted.quote.combat_speed = speed;
                    }
                    fitted.quote.drive = current.drive;
                    fitted.quote.warp = current.warp;
                    fitted.quote.armor = current.armor;
                    fitted.quote.structure = current.structure;
                    fitted.quote.plating = current.plating;
                    fitted.quote.range = current.range;
                    fitted.quote.fuel = current.fuel;
                }
            }
        }
        Ok(())
    }
    pub fn ship_movement(
        &self,
        c: &ContentRegistry,
        ship: ShipId,
    ) -> Result<(f32, f32), CommandError> {
        let s = self
            .ships
            .get(&ship)
            .ok_or(CommandError::Order("Unknown ship"))?;
        let e = &self.empires[&s.owner];
        let hull = c
            .hulls
            .get(&s.hull_id)
            .ok_or_else(|| missing("hull", &s.hull_id))?;
        let fuel = c
            .equipment
            .fuel
            .iter()
            .rev()
            .find(|f| e.known_techs.contains(&f.tech))
            .map_or(0, |f| f.range);
        let extra = s.fitted.as_ref().map_or(hull.extended_fuel, |f| {
            f.fit.specials.iter().any(|s| s == "extended_fuel_tanks")
        });
        let range = if fuel == 255 {
            f32::INFINITY
        } else if extra {
            ((3 * fuel + 1) / 2) as f32
        } else {
            fuel as f32
        };
        let warp = c
            .equipment
            .drives
            .iter()
            .rev()
            .find(|d| e.known_techs.contains(&d.tech))
            .map_or(0, |d| d.warp);
        Ok((
            (warp + 2 * i32::from(e.race(c).trait_levels[29] == 1)) as f32,
            range,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_price_and_space_round_independently() {
        assert_eq!((mini_price(10, 2), mini_space(10, 2, 0)), (5, 7));
        assert_eq!(
            (
                mini_space(20, 2, 0),
                mini_space(20, 2, 1),
                mini_space(20, 2, 2)
            ),
            (13, 14, 20)
        );
        assert_eq!((mini_price(1, 6), mini_space(1, 6, 0)), (1, 1));
    }
}
