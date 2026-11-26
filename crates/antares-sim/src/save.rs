use crate::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};
use thiserror::Error;

pub const SAVE_VERSION: u32 = 20;

/// Upgrade only messages emitted by the former report formatter.
fn keep_legacy_report(report: &mut Report) -> bool {
    match report.target {
        Destination::Colony(_) if report.message.starts_with("Turn ") => {
            if let Some((_, id)) = report.message.rsplit_once(" · resident #")
                && id
                    .strip_suffix(" born")
                    .is_some_and(|n| n.parse::<u32>().is_ok())
            {
                return false;
            }
        }
        Destination::Fleet(fleet, _) => {
            if let Some(star) = report
                .message
                .strip_prefix(&format!("Fleet {} arrived at ", fleet.0))
            {
                report.message = format!("Your fleet has arrived at {star}");
            }
        }
        _ => {}
    }
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveFile {
    #[serde(default)]
    pub content: Option<PackSet>,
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
    #[error(
        "Campaign expects {expected}. Available: {available}. Activate the listed versions in that order (one --pack DIRECTORY each), then reopen this save."
    )]
    PackMismatch {
        expected: Box<PackSet>,
        available: Box<PackSet>,
    },
    #[error("invalid saved state: {0}")]
    InvalidState(String),
}

impl GameState {
    pub fn campaign_id(&self) -> &str {
        &self.campaign_id
    }
    /// Set the lineage once at New Game, independently of simulation random draws.
    pub fn with_campaign_id(mut self, id: u128) -> Self {
        self.campaign_id = format!("campaign-v1-{id:032x}");
        self
    }
    pub fn save_to_json(&self) -> Result<String, SaveError> {
        Ok(serde_json::to_string_pretty(&SaveFile {
            save_version: SAVE_VERSION,
            content: Some(self.packs.clone()),
            state: self.clone(),
        })?)
    }

    pub fn load_from_json(json: &str) -> Result<Self, SaveError> {
        Self::load_campaign_json(json, None)
    }
    pub fn load_campaign_json(
        json: &str,
        content: Option<&ContentRegistry>,
    ) -> Result<Self, SaveError> {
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
        let available = match content {
            Some(c) => c,
            None => ContentRegistry::default_content()
                .map_err(|e| SaveError::InvalidState(e.to_string()))?,
        };
        let expected = match &save.content {
            Some(p) => p,
            None if header.save_version < 17 => {
                &ContentRegistry::default_content()
                    .map_err(|e| SaveError::InvalidState(e.to_string()))?
                    .packs
            }
            None => {
                return Err(SaveError::InvalidState(
                    "Missing ordered content identity".into(),
                ));
            }
        };
        if !available.accepts_pack_set(expected) {
            return Err(SaveError::PackMismatch {
                expected: Box::new(expected.clone()),
                available: Box::new(available.packs.clone()),
            });
        }
        if header.save_version < 19 {
            save.state.migrate_tactical_grid(available)?;
        }
        save.state.assign_banners();
        save.state.packs = available.packs.clone();
        let content = Some(available);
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
        if header.save_version < 12 {
            save.state.galaxy_events = GalacticEvents::migrated(save.state.turn, save.state.rng);
        }
        if header.save_version == 12 {
            save.state.galaxy_events.retire_legacy_monster_warnings();
        }
        // Only convert the exact former generated name. Preserve player-authored names.
        if header.save_version < 18 {
            let stars = &save.state.stars;
            let officers = &save.state.officers.people;
            let migrate_rescue = |r: &mut Report| {
                let Destination::System(star) = r.target else {
                    return;
                };
                let Some(star) = stars.get(&star) else { return };
                if r.scene.is_some() {
                    return;
                }
                for officer in officers.values() {
                    if r.message
                        == format!(
                            "{} · Rescued {:?} #{} · available in Officers",
                            star.name, officer.profession, officer.id.0
                        )
                    {
                        r.scene = Some(NewsScene::Rescue(officer.id));
                        r.message = format!(
                            "Explorers at {} rescued a stranded {:?}.",
                            star.name, officer.profession
                        );
                        break;
                    }
                }
            };
            for report in &mut save.state.galaxy_events.news {
                migrate_rescue(report);
            }
            for e in save.state.empires.values_mut() {
                e.intel.reports.retain_mut(keep_legacy_report);
                for report in &mut e.intel.reports {
                    migrate_rescue(report);
                }
            }
            for event in &mut save.state.event_log {
                if let TurnEvent::News { report, .. } = event {
                    migrate_rescue(report);
                }
            }
            let renamed: Vec<_> = save
                .state
                .colonies
                .values()
                .filter_map(|col| {
                    let p = save.state.planets.get(&col.planet_id)?;
                    let star = save.state.stars.get(&p.star_id)?;
                    (star.planets.contains(&p.id)
                        && star
                            .planets
                            .iter()
                            .all(|pid| save.state.planets.contains_key(pid))
                        && col.name == format!("{} {}", star.name, p.orbit as u16 + 1))
                    .then(|| (col.id, save.state.planet_name(p.id, true)))
                })
                .collect();
            for (id, name) in renamed {
                if let Some(col) = save.state.colonies.get_mut(&id) {
                    col.name = name;
                }
            }
        }
        save.state.validate_monsters()?;
        save.state.validate_antarans()?;
        save.state.validate_galactic_events()?;
        if header.save_version <= 14 {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            hash.update(b"antares/legacy-map/v1\0");
            // Through v14 all stars in this table are generated map systems. The
            // portal battlefield and roaming forces are stored separately.
            for star in save.state.stars.values() {
                hash.update(star.id.0.to_le_bytes());
                for coordinate in star.position {
                    hash.update(coordinate.to_bits().to_le_bytes());
                }
            }
            save.state.campaign_id = format!("legacy-map-v1-{:x}", hash.finalize());
        }
        if save.state.campaign_id.is_empty() {
            return Err(SaveError::InvalidState("Missing campaign identity".into()));
        }
        for e in save.state.empires.values() {
            if let Some(draft) = &e.custom_race {
                let vanilla;
                let rules = if let Some(c) = content {
                    c
                } else {
                    vanilla = ContentRegistry::vanilla()
                        .map_err(|e| SaveError::InvalidState(e.to_string()))?;
                    &vanilla
                };
                if e.race_id != draft.template {
                    return Err(SaveError::InvalidState("Mismatched race template".into()));
                }
                draft
                    .validate(rules)
                    .map_err(|e| SaveError::InvalidState(e.to_string()))?;
            }
        }
        save.state.validate_links()?;
        if header.save_version < 4 {
            static VANILLA: std::sync::OnceLock<Result<ContentRegistry, String>> =
                std::sync::OnceLock::new();
            let c = match content {
                Some(c) => c,
                None => VANILLA
                    .get_or_init(|| ContentRegistry::vanilla().map_err(|e| e.to_string()))
                    .as_ref()
                    .map_err(|e| SaveError::InvalidState(e.clone()))?,
            };
            save.state
                .migrate_shipyard(c)
                .map_err(|e| SaveError::InvalidState(e.to_string()))?;
        }
        if save
            .state
            .empires
            .values()
            .any(|e| !e.is_human && e.government_plan.is_none())
        {
            let vanilla;
            let c = match content {
                Some(c) => c,
                None => {
                    vanilla = ContentRegistry::vanilla()
                        .map_err(|e| SaveError::InvalidState(e.to_string()))?;
                    &vanilla
                }
            };
            save.state
                .initialize_governments(c)
                .map_err(|e| SaveError::InvalidState(e.to_string()))?;
        }
        save.state.validate_yards(available)?;
        save.state.validate_encounters()?;
        if save.state.invasions.iter().any(|(owner, m)| {
            *owner == m.defender
                || !save.state.empires.contains_key(owner)
                || !save.state.empires.contains_key(&m.defender)
                || !save.state.planets.contains_key(&m.target)
                || !save.state.stars.contains_key(&m.rally)
                || m.fleet.is_some_and(|id| id.0 >= save.state.next_fleet_id)
        }) {
            return Err(SaveError::InvalidState(
                "Unknown invasion participants or objective".into(),
            ));
        }
        if header.save_version < 10 {
            save.state.register_contacts(true, &mut vec![]);
        }
        save.state.validate_diplomacy()?;
        save.state.validate_networks()?;
        save.state.validate_council()?;
        save.state.validate_officers(content)?;
        if (13..20).contains(&header.save_version) {
            // A guardian could destroy the discovering fleet before the old end-turn
            // survey pass. An uncleared stationary site still has its original worlds.
            let mut missing = Vec::new();
            for force in save
                .state
                .monsters
                .forces
                .values()
                .filter(|f| f.stationary_guard() && !f.ships.is_empty())
            {
                let planets = &save.state.stars[&force.star].planets;
                for empire in save.state.empires.values() {
                    if empire.explored_stars.contains(&force.star)
                        && planets.iter().all(|p| !empire.surveys.contains_key(p))
                        && planets.iter().all(|p| {
                            save.state.planets[p].colony_id.is_none()
                                && !save.state.outposts.contains_key(p)
                        })
                    {
                        missing.push((empire.id, force.star));
                    }
                }
            }
            for (owner, star) in missing {
                save.state.record_system_survey(owner, star);
            }
        }
        Ok(save.state)
    }

    fn migrate_shipyard(&mut self, c: &ContentRegistry) -> Result<(), CommandError> {
        // v2 and v3 stored a hull product, with no per-ship purchase record.
        let legacy_cost = |key: &str| match key {
            "scout" => Ok(40),
            "frigate" => Ok(75),
            "destroyer" => Ok(140),
            "colony_ship" => Ok(250),
            other => c
                .hulls
                .get(other)
                .map(|h| h.cost)
                .ok_or_else(|| missing("legacy hull", other)),
        };
        for e in self.empires.values_mut() {
            if !c.races.contains_key(&e.race_id) {
                return Err(missing("race", &e.race_id));
            }
            if e.library.is_empty() {
                e.initial_library(c);
            }
        }
        for ship in self.ships.values_mut().filter(|s| s.recorded_price == 0) {
            let owner = &self.empires[&ship.owner];
            ship.recorded_price = legacy_cost(&ship.hull_id)?;
            ship.fitted = owner
                .stock_design(&ship.hull_id)
                .map(|entry| owner.fitted(c, entry))
                .transpose()?;
            if let Some(f) = &mut ship.fitted {
                f.original_price = ship.recorded_price;
                f.quote.price = ship.recorded_price;
            }
        }
        let ids: Vec<_> = self.colonies.keys().copied().collect();
        for id in ids {
            let old = self.colonies[&id].build_queue.clone();
            if !old.iter().any(|i| matches!(i, BuildItem::Ship(_))) {
                continue;
            }
            let mut queue = self.reserve_queue(c, id, old.clone())?;
            for (item, prior) in queue.iter_mut().zip(old) {
                if let (BuildItem::Reserved(r), BuildItem::Ship(key)) = (item, prior) {
                    r.price = legacy_cost(&key)?;
                    if let Some(f) = &mut r.fitted {
                        f.original_price = r.price;
                        f.quote.price = r.price;
                    }
                }
            }
            self.colonies.get_mut(&id).unwrap().build_queue = queue;
        }
        Ok(())
    }
    fn validate_yards(&self, content: &ContentRegistry) -> Result<(), SaveError> {
        let mut reserved = BTreeSet::new();
        if self.outposts.iter().any(|(p, e)| {
            self.planets.get(p).is_none_or(|p| p.colony_id.is_some())
                || !self.empires.contains_key(e)
        }) || self.missions.iter().any(|(id, p)| {
            let Some(planet) = self.planets.get(p) else {
                return true;
            };
            !self.ships.get(id).is_some_and(|s| {
                s.hull_id == "outpost_ship"
                    || content
                        .hulls()
                        .get(&s.hull_id)
                        .is_some_and(|h| h.can_colonize)
            }) || !self.fleet_of(*id).is_some_and(|f| match f.location {
                FleetLocation::Orbiting(at) => at == planet.star_id,
                FleetLocation::InTransit { destination, .. } => destination == planet.star_id,
            })
        }) {
            return Err(SaveError::InvalidState(
                "Invalid outpost or settlement order".into(),
            ));
        }
        for (owner, e) in &self.empires {
            if e.visible_empires
                .iter()
                .any(|id| !self.empires.contains_key(id))
            {
                return Err(SaveError::InvalidState(
                    "Unknown empire in visibility table".into(),
                ));
            }
            if e.library.iter().any(|(id, entry)| {
                entry.current.owner != *owner
                    || entry.current.id != *id
                    || entry.current.revision == 0
            }) {
                return Err(SaveError::InvalidState(
                    "Invalid blueprint owner or revision".into(),
                ));
            }
        }
        for col in self.colonies.values() {
            if col
                .relocation
                .is_some_and(|id| !self.stars.contains_key(&id))
            {
                return Err(SaveError::InvalidState("Unknown relocation target".into()));
            }
            for item in &col.build_queue {
                match item {
                    BuildItem::Reserved(r)
                        if r.ship.0 >= self.next_ship_id
                            || self.ships.contains_key(&r.ship)
                            || !reserved.insert(r.ship)
                            || r.owner != col.owner
                            || r.colony != col.id
                            || r.veteran.as_ref().is_some_and(|s| {
                                s.id != r.ship
                                    || s.owner != r.owner
                                    || s.fitted.is_none()
                                    || r.fitted.is_none()
                            })
                            || r.price <= 0 =>
                    {
                        return Err(SaveError::InvalidState("Invalid ship reservation".into()));
                    }
                    BuildItem::Ship(_) | BuildItem::Design(_) => {
                        return Err(SaveError::InvalidState("Unreserved ship order".into()));
                    }
                    _ => {}
                }
            }
        }
        let fits = self
            .ships
            .values()
            .filter_map(|s| Some((s.builder.unwrap_or(s.owner), s.fitted.as_ref()?)))
            .chain(self.colonies.values().flat_map(|c| {
                c.build_queue.iter().filter_map(|i| {
                    if let BuildItem::Reserved(r) = i {
                        Some((r.owner, r.fitted.as_deref()?))
                    } else {
                        None
                    }
                })
            }));
        for (owner, fit) in fits {
            if let Some((id, rev)) = fit.origin
                && !self
                    .empires
                    .get(&owner)
                    .and_then(|e| e.library.get(&id))
                    .is_some_and(|e| rev > 0 && rev <= e.current.revision)
            {
                return Err(SaveError::InvalidState(
                    "Unknown fitted blueprint revision".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), SaveError> {
        self.save_named_to_file(path, None)
    }

    /// Optional user-facing description stays in the same atomic JSON file as the game.
    pub fn save_named_to_file(
        &self,
        path: impl AsRef<Path>,
        description: Option<&str>,
    ) -> Result<(), SaveError> {
        #[derive(Serialize)]
        struct Named<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            description: Option<&'a str>,
            save_version: u32,
            content: &'a PackSet,
            state: &'a GameState,
        }
        let path = path.as_ref();
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let tmp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(
            tmp.as_file(),
            &Named {
                description,
                save_version: SAVE_VERSION,
                content: &self.packs,
                state: self,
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
        if self.generated_nebulae.as_ref().is_some_and(|clouds| {
            clouds
                .iter()
                .any(|&(point, kind)| kind >= 12 || !inside(point))
        }) || self
            .nebular_stars
            .iter()
            .any(|id| !self.stars.contains_key(id))
        {
            return Err(InvalidState(
                "invalid nebula position, picture or star".into(),
            ));
        }
        let mut seen_planets = BTreeSet::new();
        for star in self.stars.values() {
            let mut orbits = BTreeSet::new();
            if !inside(star.position)
                || star
                    .appearance
                    .is_some_and(|v| v.into_iter().any(|n| n > 2))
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
                || c.residents.is_empty() != (c.outpost || c.occupation.vacant)
                || !c.residents.iter().all(|r| {
                    r.id.0 < self.next_resident_id
                        && residents.insert(r.id)
                        && r.origin.is_none_or(|id| self.empires.contains_key(&id))
                        && self.empires.contains_key(&r.allegiance)
                        && match &r.species {
                            Species::Stock(key) => !key.is_empty() && r.specialty.is_none(),
                            Species::Native => {
                                r.specialty == Some(Job::Farmer) && r.job == Job::Farmer
                            }
                            Species::Android => r.specialty == Some(r.job),
                        }
                })
                || !c.occupation.valid()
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
                    self.stars.get(&origin).is_some_and(|star| {
                        origin != destination || fleet.position != star.position
                    }) && self.stars.contains_key(&destination)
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
