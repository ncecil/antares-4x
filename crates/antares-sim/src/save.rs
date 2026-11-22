use crate::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};
use thiserror::Error;

pub const SAVE_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveFile {
    pub save_version: u32,
    pub state: GameState,
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("unsupported save version {0} (expected {SAVE_VERSION})")]
    UnsupportedVersion(u32),
    #[error("invalid save JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("save file I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid saved state: {0}")]
    InvalidState(String),
}

impl GameState {
    pub fn save_to_json(&self) -> Result<String, SaveError> {
        Ok(serde_json::to_string_pretty(&SaveFile {
            save_version: SAVE_VERSION,
            state: self.clone(),
        })?)
    }

    pub fn load_from_json(json: &str) -> Result<Self, SaveError> {
        // Inspect the version before interpreting the payload in the v1 schema.
        #[derive(Deserialize)]
        struct Header {
            save_version: u32,
        }
        let header: Header = serde_json::from_str(json)?;
        if !(1..=SAVE_VERSION).contains(&header.save_version) {
            return Err(SaveError::UnsupportedVersion(header.save_version));
        }
        let mut save: SaveFile = if header.save_version == 1 {
            migrate_v1(json)?
        } else {
            serde_json::from_str(json)?
        };
        if save
            .state
            .empires
            .values()
            .any(|e| e.research_fields.is_none())
        {
            // Legacy saves used Pack 0 application IDs and predate field progression.
            #[derive(Deserialize)]
            struct LegacyTree {
                fields: Vec<ResearchField>,
            }
            let tree: LegacyTree =
                toml::from_str(include_str!("../../../data/vanilla/fields.toml"))
                    .map_err(|e| SaveError::InvalidState(e.to_string()))?;
            let fields = tree.fields.into_iter().map(|f| (f.id.clone(), f)).collect();
            for e in save
                .state
                .empires
                .values_mut()
                .filter(|e| e.research_fields.is_none())
            {
                e.research_seed = u64::from(e.id.0);
                e.initialize_fields(&fields);
            }
        }
        if header.save_version < 3 {
            for p in save
                .state
                .planets
                .values()
                .filter(|p| p.special == Special::Artifacts)
            {
                if save
                    .state
                    .empires
                    .values()
                    .any(|e| e.explored_stars.contains(&p.star_id))
                {
                    save.state.claimed_artifacts.insert(p.star_id);
                }
            }
        }
        save.state.validate_links()?;
        Ok(save.state)
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), SaveError> {
        let path = path.as_ref();
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let tmp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(
            tmp.as_file(),
            &SaveFile {
                save_version: SAVE_VERSION,
                state: self.clone(),
            },
        )?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, SaveError> {
        Self::load_from_json(&fs::read_to_string(path)?)
    }

    fn validate_links(&self) -> Result<(), SaveError> {
        use SaveError::InvalidState;
        macro_rules! check_table {
            ($table:ident, $next:ident) => {
                for (id, row) in &self.$table {
                    if row.id != *id || id.0 >= self.$next {
                        return Err(InvalidState(format!(
                            "{}: inconsistent ID or next ID at {id:?}",
                            stringify!($table)
                        )));
                    }
                }
            };
        }
        check_table!(stars, next_star_id);
        check_table!(planets, next_planet_id);
        check_table!(empires, next_empire_id);
        check_table!(colonies, next_colony_id);
        check_table!(ships, next_ship_id);
        check_table!(fleets, next_fleet_id);
        if self.turn == 0
            || !self.galaxy_width.is_finite()
            || self.galaxy_width <= 0.0
            || !self.galaxy_height.is_finite()
            || self.galaxy_height <= 0.0
            || !self.empires.contains_key(&self.player_empire)
        {
            return Err(InvalidState(
                "invalid turn, galaxy dimensions or player empire".into(),
            ));
        }
        if self.claimed_artifacts.iter().any(|id| {
            self.stars.get(id).is_none_or(|star| {
                !star.planets.iter().any(|p| {
                    self.planets
                        .get(p)
                        .is_some_and(|p| p.special == Special::Artifacts)
                })
            })
        }) {
            return Err(InvalidState("unknown artifact site".into()));
        }
        for e in self.empires.values() {
            if e.evolved_traits.is_some_and(|t| {
                !(0..=6).contains(&t[0])
                    || t[0] % 2 != 0
                    || t[1..10].iter().any(|v| !(0..=3).contains(v))
                    || !e.known_techs.contains("evolutionary_mutation")
            }) || e.is_human != (e.id == self.player_empire)
                || e.tax_percent > 50
                || !e.tax_percent.is_multiple_of(10)
                || e.research_progress < 0
                || !e
                    .explored_stars
                    .iter()
                    .all(|id| self.stars.contains_key(id))
            {
                return Err(InvalidState(format!(
                    "invalid player, research or exploration data for {:?}",
                    e.id
                )));
            }
        }
        let inside = |[x, y]: [f32; 2]| {
            (0.0..=self.galaxy_width).contains(&x) && (0.0..=self.galaxy_height).contains(&y)
        };
        let mut seen_planets = BTreeSet::new();
        for star in self.stars.values() {
            let mut orbits = BTreeSet::new();
            if !inside(star.position)
                || star.planets.is_empty()
                || !star.planets.iter().all(|id| {
                    self.planets.get(id).is_some_and(|p| {
                        p.star_id == star.id
                            && p.orbit <= 4
                            && p.variant <= 2
                            && orbits.insert(p.orbit)
                            && seen_planets.insert(*id)
                    })
                })
            {
                return Err(InvalidState(format!(
                    "invalid position or planet orbits at {:?}",
                    star.id
                )));
            }
        }
        if seen_planets.len() != self.planets.len() {
            return Err(InvalidState("planet has no star".into()));
        }
        for planet in self.planets.values() {
            if let Some(id) = planet.colony_id
                && self
                    .colonies
                    .get(&id)
                    .is_none_or(|c| c.planet_id != planet.id)
            {
                return Err(InvalidState(format!("invalid colony at {:?}", planet.id)));
            }
        }
        let mut residents = BTreeSet::new();
        for c in self.colonies.values() {
            if self
                .planets
                .get(&c.planet_id)
                .is_none_or(|p| p.colony_id != Some(c.id) || p.star_id != c.star_id)
                || !self.empires.contains_key(&c.owner)
                || c.residents.is_empty() != c.outpost
                || !c.residents.iter().all(|r| {
                    r.id.0 < self.next_resident_id
                        && residents.insert(r.id)
                        && self.empires.contains_key(&r.allegiance)
                        && match &r.species {
                            Species::Stock(key) => !key.is_empty() && r.specialty.is_none(),
                            Species::Native => {
                                r.specialty == Some(Job::Farmer) && r.job == Job::Farmer
                            }
                            Species::Android => r.specialty == Some(r.job),
                        }
                })
                || c.growth.values().any(|v| !(0..1000).contains(v))
                || c.last_sale.is_some_and(|turn| turn > self.turn)
                || c.paid_work > 0 && c.build_queue.is_empty()
                || c.paid_work < 0
                || c.production_stored < 0
            {
                return Err(InvalidState(format!(
                    "invalid colony links or population/production at {:?}",
                    c.id
                )));
            }
        }
        for s in &self.settlers {
            if s.eta == 0
                || !self.empires.contains_key(&s.owner)
                || !self.empires.contains_key(&s.resident.allegiance)
                || !self.colonies.contains_key(&s.destination)
                || s.resident.id.0 >= self.next_resident_id
                || !residents.insert(s.resident.id)
            {
                return Err(InvalidState("invalid settler in transit".into()));
            }
        }
        for e in self.empires.values() {
            if self.reserved_freight(e.id) > e.freight {
                return Err(InvalidState("settlers exceed freight pool".into()));
            }
        }
        let mut seen_ships = BTreeSet::new();
        for fleet in self.fleets.values() {
            let valid_location = match fleet.location {
                FleetLocation::Orbiting(id) => self
                    .stars
                    .get(&id)
                    .is_some_and(|s| s.position == fleet.position),
                FleetLocation::InTransit {
                    origin,
                    destination,
                } => {
                    origin != destination
                        && self.stars.contains_key(&origin)
                        && self.stars.contains_key(&destination)
                }
            };
            if !valid_location
                || !inside(fleet.position)
                || !self.empires.contains_key(&fleet.owner)
                || fleet.ships.is_empty()
                || !fleet.ships.iter().all(|id| {
                    self.ships.get(id).is_some_and(|s| s.owner == fleet.owner)
                        && seen_ships.insert(*id)
                })
            {
                return Err(InvalidState(format!(
                    "invalid location, owner or ships at {:?}",
                    fleet.id
                )));
            }
        }
        if seen_ships.len() != self.ships.len() {
            return Err(InvalidState("ship has no fleet".into()));
        }
        Ok(())
    }
}

fn migrate_v1(json: &str) -> Result<SaveFile, SaveError> {
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    #[derive(Deserialize)]
    struct LegacyColony {
        owner: EmpireId,
        population: u32,
        farmers: u32,
        workers: u32,
        scientists: u32,
        growth_progress: i32,
    }
    #[derive(Deserialize)]
    struct Owner {
        race_id: String,
    }
    #[derive(Deserialize)]
    struct State {
        colonies: BTreeMap<ColonyId, LegacyColony>,
        empires: BTreeMap<EmpireId, Owner>,
    }
    #[derive(Deserialize)]
    struct Legacy {
        state: State,
    }
    let old = serde_json::from_str::<Legacy>(json)?.state;
    let mut file: Value = serde_json::from_str(json)?;
    let state = &mut file["state"];
    let mut next = 0;
    for (id, c) in old.colonies {
        let owner = old
            .empires
            .get(&c.owner)
            .ok_or_else(|| SaveError::InvalidState("unknown v1 colony owner".into()))?;
        let jobs = [c.farmers, c.workers, c.scientists];
        if jobs.into_iter().map(u64::from).sum::<u64>() != u64::from(c.population)
            || !(0..1000).contains(&c.growth_progress)
        {
            return Err(SaveError::InvalidState("invalid v1 population".into()));
        }
        let mut people = Vec::new();
        for (job, count) in Job::ALL.into_iter().zip(jobs) {
            for _ in 0..count {
                people.push(
                    crate::galaxy::make_resident(
                        &mut next,
                        c.owner,
                        Species::Stock(owner.race_id.clone()),
                        job,
                    )
                    .map_err(|e| SaveError::InvalidState(e.to_string()))?,
                );
            }
        }
        let row = &mut state["colonies"][id.0.to_string()];
        row["residents"] = serde_json::to_value(people)?;
        row["growth"] = json!({&owner.race_id:c.growth_progress});
        row["paid_work"] = json!(0);
        row["blockaded"] = json!(false);
    }
    for id in old.empires.keys() {
        let row = &mut state["empires"][id.0.to_string()];
        row["tax_percent"] = json!(0);
        row["freight"] = json!(0);
    }
    state["next_resident_id"] = json!(next);
    file["save_version"] = json!(SAVE_VERSION);
    Ok(serde_json::from_value(file)?)
}
