use crate::{Diet, Government, Gravity};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("cannot read {file}: {source}")]
    Read {
        file: String,
        source: std::io::Error,
    },
    #[error("invalid {file}: {source}")]
    Toml {
        file: String,
        source: toml::de::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GalaxyPreset {
    /// Classic count, grid columns, rows and map scale. Larger campaigns use the extended dimensions.
    #[serde(default)]
    pub classic_layout: Option<[u32; 4]>,
    pub id: String,
    pub width: f32,
    pub height: f32,
    pub star_count: u32,
    #[serde(default)]
    pub score_rank: Option<u32>,
    pub min_star_spacing: f32,
    pub default_empires: usize,
    pub max_empires: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Race {
    #[serde(default)]
    pub trait_levels: [i8; 31],
    #[serde(default)]
    pub personalities: [u8; 10],
    #[serde(default)]
    pub government: Government,
    #[serde(default)]
    pub diet: Diet,
    #[serde(default)]
    pub gravity: Gravity,
    #[serde(default)]
    pub aquatic: bool,
    #[serde(default)]
    pub tolerant: bool,
    #[serde(default)]
    pub subterranean: bool,
    #[serde(default)]
    pub large_home: bool,
    #[serde(default)]
    pub rich_home: bool,
    #[serde(default)]
    pub artifact_home: bool,
    #[serde(default)]
    pub creative: bool,
    #[serde(default)]
    pub uncreative: bool,
    #[serde(default)]
    pub warlord: bool,
    #[serde(default)]
    pub fantastic_traders: bool,
    #[serde(default)]
    pub income_bonus: i32,

    pub original_index: Option<usize>,
    pub id: String,
    pub name: String,
    pub color_rgb: [u8; 3],
    #[serde(default)]
    pub food_bonus: i32,
    #[serde(default)]
    pub production_bonus: i32,
    #[serde(default)]
    pub research_bonus: i32,
    #[serde(default)]
    pub growth_bonus_pct: i32,
    #[serde(default = "starting_treasury")]
    pub starting_treasury: i32,
}

fn starting_treasury() -> i32 {
    50
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuildingEffects {
    pub flat_food: i32,
    pub per_farmer_food: i32,
    pub flat_production: i32,
    pub per_worker_production: i32,
    pub flat_research: i32,
    pub per_scientist_research: i32,
    pub max_population_bonus: i32,
    pub morale_bonus: i32,
    pub command_points: i32,
}

#[derive(Debug, Default, Deserialize, Copy, Clone, PartialEq, Eq)]
pub enum BuildingKind {
    #[default]
    Installation,
    Sentinel,
    EmpireGrant,
    Soil,
    Terraform,
    Gaia,
    ColonyBase,
    Artificial,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    #[serde(default)]
    pub kind: BuildingKind,
    #[serde(default)]
    pub replaces: Vec<String>,
    pub original_product: Option<usize>,
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub maintenance: i32,
    pub requires_tech: Option<String>,
    pub effects: BuildingEffects,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TechEffects {
    pub unlocks: Vec<String>,
    pub fuel_range_bonus: f32,
    pub unlimited_fuel: bool,
    pub fleet_speed_bonus: f32,
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub enum ApplicationSource {
    #[default]
    Research,
    External,
    Empty,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tech {
    #[serde(default)]
    pub tactical_only: bool,
    #[serde(default)]
    pub source: ApplicationSource,
    pub application: Option<u16>,
    /// Technology Review group, installed heading, and order within the group.
    pub review: Option<[u16; 3]>,
    pub description: Option<String>,
    #[serde(default)]
    pub category: u8,
    pub id: String,
    pub name: String,
    pub field: String,
    pub cost: i32,
    pub requires: Vec<String>,
    pub effects: TechEffects,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hull {
    #[serde(default)]
    pub landing_troops: u16,
    #[serde(default = "one_point")]
    pub command_points: i32,
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub speed: f32,
    pub fuel_range: f32,
    #[serde(default)]
    pub extended_fuel: bool,
    pub can_colonize: bool,
    pub hull_class: String,
    pub requires_tech: Option<String>,
}

fn one_point() -> i32 {
    1
}
impl Hull {
    pub(crate) fn movement(&self, (speed_bonus, fuel_bonus): (f32, f32)) -> (f32, f32) {
        let base = self.fuel_range + fuel_bonus;
        let range = if self.extended_fuel {
            (base * 1.5).ceil()
        } else {
            base
        };
        (self.speed + speed_bonus, range)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorldRules {
    pub size_threshold: [usize; 5],
    pub minerals: [[usize; 6]; 10],
    pub gravity: [[usize; 5]; 5],
    pub satellite_count: [[usize; 6]; 10],
    pub orbit_weight: [[usize; 3]; 5],
    pub satellite_type: [[usize; 5]; 10],
    pub planet_group: [[usize; 5]; 6],
    pub black_hole_weights: [usize; 3],
    pub placement_name_widths: Vec<u8>,
    pub stellar_weights: [[usize; 3]; 6],
    pub old_climate: [[usize; 4]; 10],
    pub normal_climate: [[usize; 4]; 10],
    pub special_weights: [usize; 12],
    pub no_special_percent: usize,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum ProjectKind {
    Spy,
    Freight,
    Housing,
    TradeGoods,
    Android(crate::Job),
}
#[derive(Debug, Deserialize)]
pub struct Project {
    pub requires_tech: Option<String>,
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub kind: ProjectKind,
    #[serde(default)]
    pub units: u32,
}
#[derive(Debug, Deserialize)]
pub struct CivilizationRules {
    pub spy_government_defense: [i16; 8],
    pub peace_duration: [u16; 7],
    pub relation_modifiers: [i16; 8],
    pub ai_production: [i8; 5],
    pub ai_income: [u8; 5],
    pub balance_weights: [u32; 2],
    pub building_order: Vec<String>,
    pub building_limits: [usize; 3],
    pub category_weights: Vec<u32>,
    pub category_additive: Vec<u8>,
    pub level_values: Vec<u32>,
    pub base_picks: i32,
    pub pick_costs: Vec<i32>,
    pub trait_bonuses: [[i8; 3]; 10],
}
#[derive(Debug)]
pub struct ContentRegistry {
    pub packs: crate::PackSet,
    pub(crate) legacy_review_fingerprint: String,
    pub portraits: BTreeMap<String, (String, std::path::PathBuf)>,
    pub(crate) authored: BTreeSet<(String, String)>,
    pub events: Vec<crate::EventRule>,
    pub(crate) antarans: crate::AntaranRules,
    pub(crate) encounter_designs: BTreeMap<String, crate::EncounterDesign>,
    pub officers: crate::OfficerRules,
    pub equipment: crate::Equipment,
    pub(crate) civilization: CivilizationRules,
    pub(crate) fields: BTreeMap<String, crate::ResearchField>,
    pub(crate) application_fields: BTreeMap<String, String>,
    pub(crate) projects: BTreeMap<String, Project>,
    pub(crate) worlds: WorldRules,
    pub(crate) sizes: BTreeMap<String, GalaxyPreset>,
    pub(crate) races: BTreeMap<String, Race>,
    pub(crate) buildings: BTreeMap<String, Building>,
    pub(crate) techs: BTreeMap<String, Tech>,
    pub(crate) hulls: BTreeMap<String, Hull>,
    pub(crate) star_names: Vec<String>,
    pub(crate) nebula_masks: Vec<(usize, Vec<bool>)>,
    pub(crate) original_names: Vec<String>,
    pub(crate) home_names: Vec<String>,
    pub(crate) starting_buildings: BTreeSet<String>,
    pub(crate) starting_fleets: Vec<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GalaxyPack {
    sizes: Vec<GalaxyPreset>,
    star_names: Vec<String>,
    starting_buildings: Vec<String>,
    starting_fleets: Vec<Vec<String>>,
}

fn parse<T: DeserializeOwned>(file: &Path, contents: &str) -> Result<T, ContentError> {
    toml::from_str(contents).map_err(|source| ContentError::Toml {
        file: file.display().to_string(),
        source,
    })
}

fn index<T>(
    table: &str,
    rows: Vec<T>,
    id: impl Fn(&T) -> &str,
) -> Result<BTreeMap<String, T>, ContentError> {
    let mut result = BTreeMap::new();
    for row in rows {
        let key = id(&row);
        if key.trim().is_empty() || result.contains_key(key) {
            return Err(ContentError::Invalid(format!(
                "{table}: empty or duplicate ID {key:?}"
            )));
        }
        result.insert(key.to_owned(), row);
    }
    if result.is_empty() {
        return Err(ContentError::Invalid(format!("{table}: empty catalog")));
    }
    Ok(result)
}

impl ContentRegistry {
    pub(crate) fn score_rank(&self, stars: u32) -> u32 {
        let mut ranked: Vec<_> = self
            .sizes
            .values()
            .filter_map(|s| s.score_rank.map(|rank| (s.star_count, rank)))
            .collect();
        ranked.sort_unstable();
        ranked
            .iter()
            .find(|(n, _)| *n >= stars)
            .or(ranked.last())
            .map_or(1, |(_, rank)| *rank)
    }

    table_accessors!(fields:String=>crate::ResearchField, projects:String=>Project,sizes: String => GalaxyPreset, races: String => Race,
        buildings: String => Building, techs: String => Tech, hulls: String => Hull);

    pub fn set_technology_names(
        &mut self,
        fields: &[String],
        applications: &[String],
        buildings: &[String],
    ) {
        for field in self.fields.values_mut() {
            if self
                .authored
                .contains(&("fields.toml".into(), field.id.clone()))
            {
                continue;
            }
            if let Some(name) = fields.get(usize::from(field.original)) {
                field.name.clone_from(name);
            }
        }
        for tech in self.techs.values_mut() {
            if self
                .authored
                .contains(&("techs.toml".into(), tech.id.clone()))
            {
                continue;
            }
            if let Some(name) = tech
                .application
                .and_then(|id| applications.get(usize::from(id)))
            {
                tech.name.clone_from(name);
            }
        }
        for building in self.buildings.values_mut() {
            if self
                .authored
                .contains(&("buildings.toml".into(), building.id.clone()))
            {
                continue;
            }
            if let Some(name) = building.original_product.and_then(|id| buildings.get(id)) {
                building.name.clone_from(name);
            }
        }
    }

    pub fn pick_cost(&self, slot: usize) -> Option<i32> {
        self.civilization.pick_costs.get(slot).copied()
    }
    pub fn set_race_names(&mut self, names: &[String]) {
        for race in self.races.values_mut() {
            if self
                .authored
                .contains(&("races.toml".into(), race.id.clone()))
            {
                continue;
            }
            if let Some(name) = race.original_index.and_then(|i| names.get(i)) {
                race.name.clone_from(name);
            }
        }
    }
    pub fn default_home_name(&self, race: &Race) -> Option<&str> {
        self.home_names
            .get(race.original_index?)
            .map(String::as_str)
    }
    pub fn set_nebula_masks(&mut self, masks: Vec<(usize, Vec<bool>)>) {
        self.nebula_masks = masks;
    }
    pub fn set_system_names(&mut self, homes: Vec<String>, systems: Vec<String>) {
        self.home_names = homes;
        self.original_names = systems;
    }

    /// Read a complete pack from the caller's directory.
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, ContentError> {
        Self::load_packs(Some(dir.as_ref()), &[])
    }
    pub(crate) fn vanilla() -> Result<Self, ContentError> {
        Self::load_packs(None, &[])
    }
    pub(crate) fn embedded(file: &str) -> Result<&'static str, ContentError> {
        Ok(match file {
            "encounters.toml" => include_str!("../../../data/vanilla/encounters.toml"),
            "events.toml" => include_str!("../../../data/vanilla/events.toml"),
            "officers.toml" => include_str!("../../../data/vanilla/officers.toml"),
            "buildings.toml" => include_str!("../../../data/vanilla/buildings.toml"),
            "civilization.toml" => include_str!("../../../data/vanilla/civilization.toml"),
            "equipment.toml" => include_str!("../../../data/vanilla/equipment.toml"),
            "fields.toml" => include_str!("../../../data/vanilla/fields.toml"),
            "galaxy.toml" => include_str!("../../../data/vanilla/galaxy.toml"),
            "hulls.toml" => include_str!("../../../data/vanilla/hulls.toml"),
            "projects.toml" => include_str!("../../../data/vanilla/projects.toml"),
            "races.toml" => include_str!("../../../data/vanilla/races.toml"),
            "techs.toml" => include_str!("../../../data/vanilla/techs.toml"),
            "worlds.toml" => include_str!("../../../data/vanilla/worlds.toml"),
            _ => {
                return Err(ContentError::Invalid(format!(
                    "Unknown vanilla file {file}"
                )));
            }
        })
    }
    pub(crate) fn read_pack(
        dir: &Path,
        read: impl Fn(&str) -> Result<String, ContentError>,
    ) -> Result<Self, ContentError> {
        let galaxy = parse::<GalaxyPack>(&dir.join("galaxy.toml"), &read("galaxy.toml")?)?;
        macro_rules! catalog {
            ($key:ident, $ty:ty) => {{
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Catalog {
                    $key: Vec<$ty>,
                }
                let file = concat!(stringify!($key), ".toml");
                let catalog: Catalog = parse(&dir.join(file), &read(file)?)?;
                index(file, catalog.$key, |entry| &entry.id)?
            }};
        }
        #[derive(Deserialize)]
        struct EventPack {
            events: Vec<crate::EventRule>,
        }
        let mut pack: EventPack = parse(&dir.join("events.toml"), &read("events.toml")?)?;
        pack.events.sort_by_key(|e| e.slot);
        let ids: BTreeSet<_> = pack.events.iter().map(|e| &e.id).collect();
        if pack.events.is_empty()
            || ids.len() != pack.events.len()
            || pack
                .events
                .iter()
                .enumerate()
                .any(|(i, e)| e.slot != i || e.id.is_empty())
        {
            return Err(ContentError::Invalid(
                "Event slots and identifiers must be unique and ordered from zero".into(),
            ));
        }
        #[derive(Deserialize)]
        struct EncountersPack {
            designs: Vec<crate::EncounterDesign>,
            antarans: crate::AntaranRules,
        }
        let designs: EncountersPack =
            parse(&dir.join("encounters.toml"), &read("encounters.toml")?)?;
        let mut registry = Self {
            packs: Default::default(),
            legacy_review_fingerprint: String::new(),
            portraits: Default::default(),
            authored: Default::default(),
            antarans: designs.antarans,
            encounter_designs: index("encounters.toml", designs.designs, |d| &d.id)?,

            events: pack.events,
            officers: parse(&dir.join("officers.toml"), &read("officers.toml")?)?,
            equipment: parse(&dir.join("equipment.toml"), &read("equipment.toml")?)?,
            fields: catalog!(fields, crate::ResearchField),
            application_fields: BTreeMap::new(),
            projects: catalog!(projects, Project),
            civilization: parse(&dir.join("civilization.toml"), &read("civilization.toml")?)?,
            worlds: parse(&dir.join("worlds.toml"), &read("worlds.toml")?)?,
            sizes: index("galaxy.toml", galaxy.sizes, |s| &s.id)?,
            star_names: galaxy.star_names,
            nebula_masks: Vec::new(),
            original_names: Vec::new(),
            home_names: Vec::new(),
            starting_buildings: galaxy.starting_buildings.into_iter().collect(),
            starting_fleets: galaxy.starting_fleets,
            races: catalog!(races, Race),
            buildings: catalog!(buildings, Building),
            techs: catalog!(techs, Tech),
            hulls: catalog!(hulls, Hull),
        };
        registry.validate()?;
        registry.validate_fields()?;
        Ok(registry)
    }

    fn validate(&self) -> Result<(), ContentError> {
        use ContentError::Invalid;
        if !self.officers.validate() {
            return Err(Invalid("Invalid officer rules".into()));
        }
        let eq = &self.equipment;
        let width = eq.classes.len();
        let per_hull = |row: &[i32]| row.len() == width;
        let valid_templates = eq.templates.iter().all(|t| {
            self.hulls.contains_key(&t.id)
                && eq.classes.iter().any(|h| h.id == t.hull)
                && eq.weapons.iter().any(|w| w.id == t.weapon)
                && t.specials
                    .iter()
                    .all(|id| eq.specials.iter().any(|s| s.id == *id))
        });
        if eq.strength.drive_speed.len() != eq.drives.len()
            || width == 0
            || !valid_templates
            || eq
                .classes
                .iter()
                .any(|h| h.space <= 0 || h.price <= 0 || !self.hulls.contains_key(&h.id))
            || eq.armor.len() < 2
            || eq.fuel.is_empty()
            || eq.drives.is_empty()
            || eq.shields.is_empty()
            || eq.computers.is_empty()
            || eq.modifiers.iter().any(|m| m.bit >= u16::BITS as u8)
            || eq.drives.iter().any(|d| {
                ![&d.price, &d.space, &d.minimum, &d.maximum]
                    .into_iter()
                    .all(|v| per_hull(v))
            })
            || eq
                .shields
                .iter()
                .chain(&eq.computers)
                .any(|r| !per_hull(&r.price) || !per_hull(&r.space))
            || eq
                .specials
                .iter()
                .any(|r| !per_hull(&r.price) || !per_hull(&r.space))
        {
            return Err(Invalid(
                "equipment.toml: invalid hull, template, equipment tier or modifier".into(),
            ));
        }
        if self.civilization.level_values.is_empty()
            || self.civilization.pick_costs.len() != 57
            || self.civilization.category_weights.len() != 50
            || self.civilization.category_additive.len() != 50
            || self
                .civilization
                .building_order
                .iter()
                .any(|key| !self.buildings.contains_key(key))
        {
            return Err(Invalid("Invalid civilization setup tables".into()));
        }
        for r in self.races.values() {
            let t = r.trait_levels;
            if !(0..=6).contains(&t[0])
                || t[0] % 2 != 0
                || t[1..10].iter().any(|v| !(0..=3).contains(v))
            {
                return Err(Invalid(format!("Invalid trait levels for {}", r.id)));
            }
        }
        for p in self.projects.values() {
            if p.kind == ProjectKind::Freight && (p.cost <= 0 || p.units == 0)
                || p.kind == ProjectKind::Housing && p.cost != 0
            {
                return Err(Invalid(format!("invalid project {}", p.id)));
            }
        }
        let w = &self.worlds;
        if w.placement_name_widths.is_empty()
            || w.black_hole_weights.iter().any(|&weight| weight > 255)
            || w.size_threshold[4] != 10
            || !w.size_threshold.is_sorted()
            || w.gravity.iter().flatten().any(|v| *v > 2)
            || w.minerals.iter().flatten().any(|v| *v > 4)
            || w.planet_group.iter().flatten().any(|v| *v > 3)
            || (0..3).any(|age| w.stellar_weights.iter().all(|row| row[age] == 0))
            || [&w.old_climate, &w.normal_climate]
                .iter()
                .any(|table| (0..4).any(|group| table.iter().all(|row| row[group] == 0)))
            || w.satellite_type.iter().all(|row| row[0] == 2)
            || w.satellite_count.iter().flatten().any(|&n| n > 5)
            || w.orbit_weight.iter().flatten().any(|&n| n == 0 || n > 255)
            || w.satellite_type
                .iter()
                .flatten()
                .any(|v| !(1..=4).contains(v))
            || w.special_weights
                .iter()
                .chain(w.normal_climate.iter().flatten())
                .chain(w.old_climate.iter().flatten())
                .chain(w.stellar_weights.iter().flatten())
                .any(|v| *v > 255)
        {
            return Err(Invalid("worlds.toml: invalid generation table".into()));
        }
        for size in self.sizes.values() {
            if size
                .classic_layout
                .is_some_and(|[count, cols, rows, scale]| {
                    count < 2
                        || count > size.star_count
                        || cols == 0
                        || rows == 0
                        || cols > count
                        || rows > count
                        || !matches!(scale, 10 | 15 | 20 | 30)
                })
                || size.score_rank == Some(0)
                || !size.width.is_finite()
                || !size.height.is_finite()
                || size.width <= 2.0 * super::galaxy::MARGIN
                || size.height <= 2.0 * super::galaxy::MARGIN
                || !size.min_star_spacing.is_finite()
                || size.min_star_spacing <= 0.0
                || size.default_empires == 0
                || size.default_empires > size.max_empires
                || size.max_empires > size.star_count as usize
                || size.star_count > u32::MAX / 5
            {
                return Err(Invalid(format!(
                    "galaxy.toml: invalid dimensions, spacing or counts for {}",
                    size.id
                )));
            }
        }
        let mut seen = BTreeSet::new();
        for name in &self.star_names {
            if name.trim().is_empty() || !seen.insert(name) {
                return Err(Invalid(format!(
                    "galaxy.toml: empty or repeated star name {name:?}"
                )));
            }
        }
        for id in &self.starting_buildings {
            if !self.buildings.contains_key(id) {
                return Err(Invalid(format!(
                    "galaxy.toml: unknown starting building {id}"
                )));
            }
        }
        for fleet in &self.starting_fleets {
            if fleet.is_empty() {
                return Err(Invalid("galaxy.toml: empty starting fleet".into()));
            }
            for id in fleet {
                if !self.hulls.contains_key(id) {
                    return Err(Invalid(format!("galaxy.toml: unknown starting hull {id}")));
                }
            }
        }
        let check_tech = |item: &str, id: &str| {
            if self.techs.contains_key(id) {
                Ok(())
            } else {
                Err(Invalid(format!("{item}: unknown required tech {id}")))
            }
        };
        for hull in self.hulls.values() {
            if hull.cost <= 0
                || !hull.speed.is_finite()
                || hull.speed <= 0.0
                || !hull.fuel_range.is_finite()
                || hull.fuel_range <= 0.0
            {
                return Err(Invalid(format!(
                    "hulls.toml: invalid cost, speed or range for {}",
                    hull.id
                )));
            }
            if let Some(id) = &hull.requires_tech {
                check_tech(&hull.id, id)?;
            }
        }
        for building in self.buildings.values() {
            if (building.cost <= 0 && building.kind != BuildingKind::Sentinel)
                || building.maintenance < 0
            {
                return Err(Invalid(format!(
                    "buildings.toml: invalid cost or maintenance for {}",
                    building.id
                )));
            }
            if let Some(id) = &building.requires_tech {
                check_tech(&building.id, id)?;
            }
        }
        let mut products = BTreeSet::new();
        for b in self.buildings.values() {
            if b.original_product.is_some_and(|i| !products.insert(i))
                || b.replaces.iter().any(|id| {
                    self.buildings.get(id).is_none_or(|old| {
                        old.cost >= b.cost || old.kind != BuildingKind::Installation
                    })
                })
            {
                return Err(Invalid(format!(
                    "invalid product index or replacement for {}",
                    b.id
                )));
            }
        }
        for p in self.projects.values() {
            if let Some(key) = &p.requires_tech {
                check_tech(&p.id, key)?;
            }
        }
        for tech in self.techs.values() {
            if tech
                .review
                .is_some_and(|[group, heading, _]| group >= 4 || heading > 25)
                || tech.category >= 50
                || tech.cost <= 0
                || !tech.effects.fuel_range_bonus.is_finite()
                || !tech.effects.fleet_speed_bonus.is_finite()
                || tech.effects.fuel_range_bonus < 0.0
                || tech.effects.fleet_speed_bonus < 0.0
            {
                return Err(Invalid(format!(
                    "techs.toml: invalid cost or movement bonus for {}",
                    tech.id
                )));
            }
            for id in &tech.requires {
                check_tech(&tech.id, id)?;
            }
            for id in &tech.effects.unlocks {
                if self
                    .buildings
                    .get(id)
                    .and_then(|b| b.requires_tech.as_ref())
                    != Some(&tech.id)
                {
                    return Err(Invalid(format!(
                        "techs.toml: {} unlocks {id} without matching building prerequisite",
                        tech.id
                    )));
                }
            }
        }
        let mut reachable = BTreeSet::new();
        while reachable.len() < self.techs.len() {
            let before = reachable.len();
            for tech in self.techs.values() {
                if tech.requires.iter().all(|id| reachable.contains(id)) {
                    reachable.insert(tech.id.clone());
                }
            }
            if before == reachable.len() {
                return Err(Invalid(format!(
                    "techs.toml: cyclic prerequisites prevent researching {}",
                    self.techs
                        .keys()
                        .find(|id| !reachable.contains(*id))
                        .unwrap()
                )));
            }
        }
        Ok(())
    }
}
