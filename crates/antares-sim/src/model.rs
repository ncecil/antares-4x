use super::{DesignOffer, FittedShip, LibraryEntry, Reservation, TurnEvent};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! ids {
    ($($id:ident),+) => { $(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $id(pub u32);
    )+ };
}
ids!(
    EmpireId, StarId, PlanetId, ColonyId, FleetId, ShipId, ResidentId, DesignId, LeaderId
);

/// SplitMix64, including the complete continuation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimRng {
    pub(crate) state: u64,
}

impl SimRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    /// Sample an index below a nonzero bound.
    pub(crate) fn index(&mut self, len: usize) -> usize {
        ((u128::from(self.next_u64()) * len as u128) >> 64) as usize
    }
    pub fn gen_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }
}

/// Strategic fleet sprites are indexed by these eight installed banner colors.
pub const BANNER_COLORS: [[u8; 3]; 8] = [
    [210, 45, 40],
    [225, 200, 50],
    [48, 179, 73],
    [215, 215, 214],
    [65, 137, 211],
    [114, 79, 53],
    [141, 81, 178],
    [215, 133, 72],
];
pub fn banner_distance(a: [u8; 3], b: [u8; 3]) -> i32 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| (i32::from(x) - i32::from(y)).pow(2))
        .sum()
}
impl GameState {
    pub(crate) fn assign_banners(&mut self) {
        let mut taken = [false; 8];
        for e in self.empires.values_mut().take(8) {
            let nearest = |available: bool| {
                (0..8)
                    .filter(|&i| !available || !taken[i])
                    .min_by_key(|&i| banner_distance(e.color_rgb, BANNER_COLORS[i]))
                    .unwrap()
            };
            let preferred = nearest(false);
            let slot = nearest(true);
            if preferred != slot {
                e.color_rgb = BANNER_COLORS[slot];
            }
            taken[slot] = true;
        }
    }
}

macro_rules! categories {
    ($name:ident { $($v:ident),+ }) => {
        #[repr(u8)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $($v),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$v),+];

        }
    }
}
categories!(StarClass {
    Blue,
    White,
    Yellow,
    Orange,
    Red,
    Brown,
    BlackHole
});
categories!(PlanetClimate {
    Toxic,
    Radiated,
    Barren,
    Desert,
    Tundra,
    Ocean,
    Swamp,
    Arid,
    Terran,
    Gaia
});
categories!(PlanetSize {
    Tiny,
    Small,
    Medium,
    Large,
    Huge
});
categories!(MineralRichness {
    UltraPoor,
    Poor,
    Abundant,
    Rich,
    UltraRich
});

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gravity {
    Low,
    #[default]
    Normal,
    High,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    #[default]
    Planet,
    AsteroidBelt,
    GasGiant,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Special {
    #[default]
    None,
    Gold,
    Gems,
    Natives,
    Artifacts,
    Orion,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Government {
    Feudal,
    #[default]
    Dictatorship,
    Democracy,
    Unification,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Diet {
    #[default]
    Organic,
    Cybernetic,
    Lithovore,
}

impl PlanetClimate {
    pub fn food_per_farmer(self) -> i32 {
        use PlanetClimate::*;
        match self {
            Toxic | Radiated | Barren => 0,
            Desert | Tundra | Arid => 1,
            Ocean | Swamp | Terran => 2,
            Gaia => 3,
        }
    }
    pub fn supports_farming(self) -> bool {
        self.food_per_farmer() > 0
    }

    pub fn building_upkeep(self, base: i64) -> i64 {
        let percent = match self {
            Self::Toxic => 150,
            Self::Radiated | Self::Desert => 125,
            _ => 100,
        };
        // Round once after summing all installed buildings.
        (base * percent + 50) / 100
    }
}
impl MineralRichness {
    pub fn production_per_worker(self) -> i32 {
        match self {
            Self::UltraPoor => 1,
            Self::Poor => 2,
            Self::Abundant => 3,
            Self::Rich => 5,
            Self::UltraRich => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Star {
    pub id: StarId,
    pub name: String,
    pub class: StarClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<[u8; 2]>,
    pub position: [f32; 2],
    pub planets: Vec<PlanetId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planet {
    pub id: PlanetId,
    pub star_id: StarId,
    pub orbit: u8,
    pub climate: PlanetClimate,
    pub size: PlanetSize,
    pub richness: MineralRichness,
    pub variant: u8,
    #[serde(default)]
    pub gravity: Gravity,
    #[serde(default)]
    pub body: Body,
    #[serde(default)]
    pub special: Special,
    #[serde(default)]
    pub soil_enriched: bool,
    #[serde(default)]
    pub terraform_count: u32,
    pub colony_id: Option<ColonyId>,
}
impl Planet {
    pub fn capacity(
        &self,
        aquatic: bool,
        tolerant: bool,
        subterranean: bool,
        climate: PlanetClimate,
    ) -> u32 {
        let level = self.size as u32 + 1;
        let habitable = match climate.for_species(aquatic) {
            PlanetClimate::Gaia => 100,
            PlanetClimate::Terran => 80,
            PlanetClimate::Arid => 60,
            PlanetClimate::Swamp => 40,
            _ => 25,
        };
        let share = (habitable + 25 * u32::from(tolerant)).min(100);
        (5 * level * share + 50) / 100 + 2 * level * u32::from(subterranean)
    }
    pub fn base_max_population(&self) -> u32 {
        self.capacity(false, false, false, self.climate)
    }
}
impl PlanetClimate {
    pub fn for_species(self, aquatic: bool) -> Self {
        use PlanetClimate::*;
        match (aquatic, self) {
            (true, Ocean | Terran) => Gaia,
            (true, Tundra | Swamp) => Terran,
            _ => self,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildItem {
    Design(DesignOffer),
    Reserved(Box<Reservation>),
    Site(String, PlanetId),
    Project(String),
    Building(String),
    Ship(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    Farmer,
    Worker,
    Scientist,
}
impl Job {
    pub const ALL: [Self; 3] = [Self::Farmer, Self::Worker, Self::Scientist];
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Species {
    Stock(String),
    Native,
    Android,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resident {
    #[serde(default)]
    pub origin: Option<EmpireId>,
    pub id: ResidentId,
    pub species: Species,
    pub allegiance: EmpireId,
    pub conquered: bool,
    pub job: Job,
    pub specialty: Option<Job>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colony {
    #[serde(default)]
    pub completed_bases: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub establishment_notice: bool,
    #[serde(default)]
    pub occupation: crate::Occupation,
    #[serde(default)]
    pub relocation: Option<StarId>,
    pub id: ColonyId,
    pub planet_id: PlanetId,
    pub star_id: StarId,
    pub owner: EmpireId,
    pub name: String,
    pub residents: Vec<Resident>,
    pub growth: BTreeMap<String, i32>,
    pub paid_work: i32,
    #[serde(default)]
    pub auto_build: bool,
    #[serde(default)]
    pub repeat: bool,
    #[serde(default)]
    pub last_sale: Option<u32>,
    pub blockaded: bool,
    #[serde(default)]
    pub outpost: bool,
    pub buildings: BTreeSet<String>,
    pub build_queue: Vec<BuildItem>,
    pub production_stored: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settler {
    pub source: ColonyId,
    pub destination: ColonyId,
    pub owner: EmpireId,
    pub resident: Resident,
    pub eta: u32,
}
impl Colony {
    pub fn population(&self) -> u32 {
        self.residents.len() as u32
    }
    pub fn jobs(&self, job: Job) -> u32 {
        self.residents.iter().filter(|r| r.job == job).count() as u32
    }
    pub fn farmers(&self) -> u32 {
        self.jobs(Job::Farmer)
    }
    pub fn workers(&self) -> u32 {
        self.jobs(Job::Worker)
    }
    pub fn scientists(&self) -> u32 {
        self.jobs(Job::Scientist)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ship {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encounter_picture: Option<usize>,
    #[serde(default)]
    pub battle_wear: crate::BattleWear,
    #[serde(default)]
    pub ai_mission: u8,
    #[serde(default)]
    pub captain_attack: i32,
    #[serde(default)]
    pub structure_damage: u32,
    #[serde(default)]
    pub armor_damage: u32,
    #[serde(default)]
    pub builder: Option<EmpireId>,
    #[serde(default)]
    pub crew_experience: u32,
    #[serde(default)]
    pub fitted: Option<FittedShip>,
    #[serde(default)]
    pub recorded_price: i32,
    pub id: ShipId,
    pub owner: EmpireId,
    pub hull_id: String,
    pub name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FleetLocation {
    Orbiting(StarId),
    InTransit { origin: StarId, destination: StarId },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fleet {
    /// The current voyage departed through a Jump Gate lane.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jump_lane: bool,
    #[serde(default)]
    pub returning: bool,
    pub id: FleetId,
    pub owner: EmpireId,
    pub ships: Vec<ShipId>,
    pub position: [f32; 2],
    pub location: FleetLocation,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Civilization {
    PreWarp,
    #[default]
    Average,
    Advanced,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipRules {
    #[default]
    Tactical,
    Strategic,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Tutor,
    Easy,
    #[default]
    Average,
    Hard,
    Impossible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Empire {
    #[serde(default)]
    pub intel: crate::Intelligence,
    #[serde(default)]
    pub(crate) surveys: BTreeMap<PlanetId, crate::Survey>,
    #[serde(default)]
    pub(crate) government_plan: Option<crate::starting_research::Preferences>,
    #[serde(default)]
    pub(crate) last_income: i32,
    #[serde(default)]
    pub visible_empires: BTreeSet<EmpireId>,
    #[serde(default)]
    pub eliminated: bool,
    #[serde(default)]
    pub library: BTreeMap<DesignId, LibraryEntry>,
    #[serde(default)]
    pub ship_rules: ShipRules,
    #[serde(default)]
    pub custom_race: Option<crate::RaceDraft>,
    #[serde(default)]
    pub evolved_traits: Option<[i8; 31]>,
    #[serde(default)]
    pub hyper_levels: BTreeMap<String, u32>,
    pub id: EmpireId,
    /// Personal name, stored separately from the empire label in new campaigns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruler_name: Option<String>,
    pub name: String,
    pub race_id: String,
    pub color_rgb: [u8; 3],
    pub is_human: bool,
    pub treasury: i32,
    pub freight: u32,
    pub tax_percent: u8,
    #[serde(default)]
    pub research_fields: Option<BTreeSet<String>>,
    #[serde(default)]
    pub research_seed: u64,
    pub known_techs: BTreeSet<String>,
    pub active_research: Option<String>,
    pub research_progress: i32,
    pub explored_stars: BTreeSet<StarId>,
}

/// The sky is a campaign property. Its on-disk name survives changes to the art pool.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GalaxySky {
    #[default]
    DustLane,
    BrokenShell,
    GlacialShoals,
    TidalVeil,
    CinderRift,
}

impl GalaxySky {
    pub(crate) fn for_seed(seed: u64) -> Self {
        use GalaxySky::*;
        let skies = [DustLane, BrokenShell, GlacialShoals, TidalVeil, CinderRift];
        // Give presentation its own random stream, independent of world generation.
        let mut rng = SimRng::new(seed ^ u64::from_le_bytes(*b"sky-art1"));
        skies[rng.index(skies.len())]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameState {
    #[serde(skip)]
    pub(crate) packs: crate::PackSet,
    #[serde(default = "crate::GalaxyAge::legacy")]
    pub galaxy_age: crate::GalaxyAge,
    #[serde(default)]
    pub(crate) galaxy_sky: GalaxySky,
    #[serde(default)]
    pub(crate) campaign_id: String,
    #[serde(default)]
    pub(crate) council: crate::Council,
    #[serde(default)]
    pub(crate) antarans: crate::AntaranState,
    #[serde(default)]
    pub(crate) monsters: crate::MonsterForces,
    #[serde(default)]
    pub(crate) galaxy_events: crate::GalacticEvents,
    #[serde(default)]
    pub(crate) officers: crate::Officers,
    #[serde(default)]
    pub(crate) espionage: crate::Espionage,
    #[serde(default)]
    pub(crate) diplomacy: crate::Diplomacy,
    #[serde(default)]
    pub(crate) difficulty: Difficulty,
    #[serde(default)]
    pub(crate) invasions: BTreeMap<EmpireId, crate::Invasion>,
    #[serde(default)]
    pub(crate) encounters: crate::Encounters,
    #[serde(default)]
    pub(crate) outposts: BTreeMap<PlanetId, EmpireId>,
    #[serde(default)]
    pub(crate) missions: BTreeMap<ShipId, PlanetId>,
    #[serde(default)]
    pub(crate) civilization: Civilization,
    #[serde(default)]
    pub(crate) claimed_artifacts: BTreeSet<StarId>,
    pub(crate) turn: u32,
    #[serde(default)]
    pub(crate) settlers: Vec<Settler>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) generated_nebulae: Option<Vec<([f32; 2], usize)>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) nebular_stars: BTreeSet<StarId>,
    pub(crate) galaxy_width: f32,
    pub(crate) galaxy_height: f32,
    pub(crate) rng: SimRng,
    pub(crate) player_empire: EmpireId,
    pub(crate) empires: BTreeMap<EmpireId, Empire>,
    pub(crate) stars: BTreeMap<StarId, Star>,
    pub(crate) planets: BTreeMap<PlanetId, Planet>,
    pub(crate) colonies: BTreeMap<ColonyId, Colony>,
    pub(crate) fleets: BTreeMap<FleetId, Fleet>,
    pub(crate) ships: BTreeMap<ShipId, Ship>,
    pub(crate) next_empire_id: u32,
    pub(crate) next_star_id: u32,
    pub(crate) next_planet_id: u32,
    pub(crate) next_colony_id: u32,
    pub(crate) next_fleet_id: u32,
    pub(crate) next_ship_id: u32,
    pub(crate) next_resident_id: u32,
    pub(crate) event_log: Vec<TurnEvent>,
}
impl GameState {
    table_accessors!(empires: EmpireId => Empire, stars: StarId => Star, planets: PlanetId => Planet,
        colonies: ColonyId => Colony, fleets: FleetId => Fleet, ships: ShipId => Ship);
    table_accessors!(outposts:PlanetId=>EmpireId,missions:ShipId=>PlanetId);
    table_accessors!(invasions:EmpireId=>crate::Invasion);
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }
    pub fn civilization(&self) -> Civilization {
        self.civilization
    }
    pub fn turn(&self) -> u32 {
        self.turn
    }
    pub fn stardate(&self) -> f32 {
        3500.0 + (self.turn - 1) as f32 * 0.1
    }
    pub fn galaxy_sky(&self) -> GalaxySky {
        self.galaxy_sky
    }
    pub fn galaxy_dimensions(&self) -> [f32; 2] {
        [self.galaxy_width, self.galaxy_height]
    }
    pub fn player_empire(&self) -> EmpireId {
        self.player_empire
    }
    pub fn event_log(&self) -> &[TurnEvent] {
        &self.event_log
    }
}

pub(crate) fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}
