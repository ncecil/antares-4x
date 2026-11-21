use crate::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};
use thiserror::Error;

pub const SAVE_VERSION: u32 = 1;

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
        if header.save_version != SAVE_VERSION {
            return Err(SaveError::UnsupportedVersion(header.save_version));
        }
        let save: SaveFile = serde_json::from_str(json)?;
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
        for e in self.empires.values() {
            if e.is_human != (e.id == self.player_empire)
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
        for c in self.colonies.values() {
            if self
                .planets
                .get(&c.planet_id)
                .is_none_or(|p| p.colony_id != Some(c.id) || p.star_id != c.star_id)
                || !self.empires.contains_key(&c.owner)
                || c.population == 0
                || u64::from(c.farmers) + u64::from(c.workers) + u64::from(c.scientists)
                    != u64::from(c.population)
                || !(0..1000).contains(&c.growth_progress)
                || c.production_stored < 0
            {
                return Err(InvalidState(format!(
                    "invalid colony links or population/production at {:?}",
                    c.id
                )));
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
