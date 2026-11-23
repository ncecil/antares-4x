use crate::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub enum FieldKind {
    #[default]
    Ordinary,
    External,
    Repeatable,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchField {
    pub id: String,
    pub name: String,
    pub discipline: String,
    #[serde(default = "no_original_field")]
    pub original: u16,
    #[serde(default)]
    pub rank: usize,
    pub cost: i32,
    pub previous: Option<String>,
    pub members: Vec<String>,
    /// External applications indexed to this field by the original reward table.
    #[serde(default)]
    pub grants: Vec<String>,
    #[serde(default)]
    pub starting: bool,
    #[serde(default)]
    pub kind: FieldKind,
}
fn no_original_field() -> u16 {
    u16::MAX
}
impl Empire {
    pub(crate) fn initialize_fields(&mut self, fields: &BTreeMap<String, ResearchField>) {
        let mut completed = BTreeSet::new();
        for field in fields.values() {
            if field.starting {
                self.known_techs.extend(field.members.iter().cloned());
            }
            let learned =
                field.starting || field.members.iter().any(|k| self.known_techs.contains(k));
            let researching = self
                .active_research
                .as_ref()
                .is_some_and(|k| field.members.contains(k));
            let mut prior = if learned {
                Some(field.id.as_str())
            } else if researching {
                field.previous.as_deref()
            } else {
                None
            };
            while let Some(key) = prior {
                if !completed.insert(key.to_owned()) {
                    break;
                }
                prior = fields.get(key).and_then(|f| f.previous.as_deref());
            }
        }
        self.research_fields = Some(completed);
    }
    pub(crate) fn initialize_knowledge(&mut self, c: &ContentRegistry, level: Civilization) {
        self.research_fields = Some(BTreeSet::new());
        for f in c.fields.values().filter(|f| {
            f.starting && (level != Civilization::PreWarp || matches!(f.original, 0 | 29))
        }) {
            self.research_fields.as_mut().unwrap().insert(f.id.clone());
            for key in &f.members {
                if f.original == 0 || self.legal_application(c, &c.techs[key]) {
                    self.known_techs.insert(key.clone());
                }
            }
        }
    }

    pub fn research_cost(&self, c: &ContentRegistry, tech: &Tech) -> i32 {
        let level = c
            .research_field(&tech.id)
            .and_then(|f| self.hyper_levels.get(&f.id))
            .copied()
            .unwrap_or(0);
        tech.cost.saturating_add(
            i32::try_from(level)
                .unwrap_or(i32::MAX)
                .saturating_mul(10_000),
        )
    }

    fn legal_application(&self, c: &ContentRegistry, tech: &Tech) -> bool {
        if tech.tactical_only && self.ship_rules == ShipRules::Strategic {
            return false;
        }
        let race = self.race(c);
        match tech.id.as_str() {
            "confederation" => race.government == Government::Feudal,
            "imperium" => race.government == Government::Dictatorship,
            "federation" => race.government == Government::Democracy,
            "galactic_unification" => race.government == Government::Unification,
            "holo_simulator" | "pleasure_dome" | "virtual_reality_network" => {
                race.government != Government::Unification
            }
            "pollution_processor"
            | "atmospheric_renewer"
            | "core_waste_dumps"
            | "nano_disassemblers" => !race.tolerant,
            "android_farmers" | "biomorphic_fungi" | "food_replicators" | "hydroponic_farms"
            | "soil_enrichment" | "subterranean_farms" => race.diet != Diet::Lithovore,
            _ => true,
        }
    }
    fn open_field(&self, field: &ResearchField) -> bool {
        self.research_fields.as_ref().is_some_and(|done| {
            !done.contains(&field.id)
                && field.previous.as_ref().is_none_or(|p| done.contains(p))
                && field.kind != FieldKind::External
        })
    }

    pub(crate) fn receives_outside(&self, c: &ContentRegistry, tech: &Tech) -> bool {
        if self.known_techs.contains(&tech.id)
            || tech.tactical_only && self.ship_rules == ShipRules::Strategic
        {
            return false;
        }
        match tech.application {
            None => tech.source == ApplicationSource::Research && self.legal_application(c, tech),
            Some(0 | 32 | 125 | 204..) => false,
            Some(42 | 65 | 77 | 92) => self.legal_application(c, tech),
            _ => true,
        }
    }
    pub fn can_research(&self, c: &ContentRegistry, tech: &Tech) -> bool {
        if tech.source != ApplicationSource::Research
            || self.known_techs.contains(&tech.id)
            || !tech
                .requires
                .iter()
                .all(|key| self.known_techs.contains(key))
        {
            return false;
        }
        if self.active_research.as_ref() == Some(&tech.id) {
            return true;
        }
        let Some(field) = c.research_field(&tech.id) else {
            return true;
        };
        if !self.open_field(field) || !self.legal_application(c, tech) {
            return false;
        }
        if self.race(c).uncreative && !field.starting && field.cost != 50 {
            let mut choices: Vec<_> = field
                .members
                .iter()
                .filter(|key| self.legal_application(c, &c.techs[*key]))
                .collect();
            let mut rng = SimRng::new(
                self.research_seed
                    ^ if field.original == u16::MAX {
                        field.id.bytes().fold(0xcbf29ce484222325u64, |n, b| {
                            (n ^ u64::from(b)).wrapping_mul(0x100000001b3)
                        })
                    } else {
                        u64::from(field.original).wrapping_mul(0x9e3779b97f4a7c15)
                    },
            );
            while !choices.is_empty() {
                let choice = choices.swap_remove(rng.index(choices.len()));
                if !self.known_techs.contains(choice) {
                    return choice == &tech.id;
                }
            }
            return false;
        }
        true
    }
    pub(crate) fn grant_outside(&mut self, c: &ContentRegistry, tech: &Tech) {
        self.known_techs.insert(tech.id.clone());
        let Some(field) = c.research_field(&tech.id) else {
            return;
        };
        if self.active_research.as_ref() == Some(&tech.id) {
            let redirect = (field.starting || self.race(c).creative)
                .then(|| {
                    field
                        .members
                        .iter()
                        .rev()
                        .find(|k| self.can_research(c, &c.techs[*k]))
                        .cloned()
                })
                .flatten();
            if self.race(c).uncreative && !field.starting {
                self.research_fields
                    .get_or_insert_default()
                    .insert(field.id.clone());
            }
            self.active_research = redirect;
            if self.active_research.is_none() {
                self.research_progress = 0;
            }
        }
        self.advance_exhausted_fields(c);
    }

    fn advance_exhausted_fields(&mut self, c: &ContentRegistry) {
        while let Some(field) = c.fields.values().find(|f| {
            f.kind == FieldKind::Ordinary
                && self.open_field(f)
                && !f.members.iter().any(|key| {
                    !self.known_techs.contains(key) && self.legal_application(c, &c.techs[key])
                })
        }) {
            self.research_fields
                .get_or_insert_default()
                .insert(field.id.clone());
        }
    }

    pub(crate) fn grant_selected(&mut self, c: &ContentRegistry, id: String) -> Vec<String> {
        let mut grants = vec![id.clone()];
        if let Some(field) = c.research_field(&id) {
            if field.kind == FieldKind::Repeatable {
                let level = self.hyper_levels.entry(field.id.clone()).or_default();
                *level = level.saturating_add(1);
                return Vec::new();
            }
            self.research_fields
                .get_or_insert_with(BTreeSet::new)
                .insert(field.id.clone());
            if self.race(c).creative || field.starting {
                grants = field
                    .members
                    .iter()
                    .filter(|k| self.legal_application(c, &c.techs[*k]))
                    .cloned()
                    .collect();
            }
        }
        grants.retain(|key| self.known_techs.insert(key.clone()));
        self.advance_exhausted_fields(c);
        grants
    }
}
impl GameState {
    pub(crate) fn search_artifacts(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        star: StarId,
        events: &mut Vec<TurnEvent>,
    ) {
        if !self.stars[&star]
            .planets
            .iter()
            .any(|id| self.planets[id].special == Special::Artifacts)
            || !self.claimed_artifacts.insert(star)
        {
            return;
        }
        let mut applications: Vec<_> = c
            .techs
            .values()
            .filter(|t| {
                t.application
                    .map_or(t.source == ApplicationSource::Research, |n| {
                        (1..204).contains(&n)
                    })
            })
            .collect();
        applications.sort_by_key(|t| t.application.unwrap_or(u16::MAX));
        let count = if self.rng.index(4) == 3 { 2 } else { 1 };
        let empire = self.empires.get_mut(&owner).unwrap();
        let mut grants = Vec::new();
        for _ in 0..count {
            let mut selected = None;
            for (i, tech) in applications
                .iter()
                .filter(|tech| {
                    empire.receives_outside(c, tech)
                        && c.research_field(&tech.id)
                            .is_some_and(|f| empire.open_field(f))
                })
                .enumerate()
            {
                if self.rng.index(i + 1) == 0 {
                    selected = Some(*tech);
                }
            }
            if let Some(tech) = selected {
                empire.grant_outside(c, tech);
                grants.push(tech.id.clone());
            }
        }
        events.push(TurnEvent::ArtifactDiscovery {
            empire: owner,
            star_id: star,
            grants,
        });
    }
}
impl ContentRegistry {
    pub fn research_field(&self, tech: &str) -> Option<&ResearchField> {
        self.application_fields
            .get(tech)
            .and_then(|k| self.fields.get(k))
    }
    pub(crate) fn validate_fields(&mut self) -> Result<(), ContentError> {
        let mut originals = BTreeSet::new();
        for f in self.fields.values() {
            if let Some(id) = &f.previous
                && !self.fields.contains_key(id)
            {
                return Err(ContentError::Invalid(format!(
                    "fields.toml: {} references missing previous field {id}",
                    f.id
                )));
            }
            if f.original != u16::MAX && !originals.insert(f.original)
                || (f.members.is_empty() != (f.kind == FieldKind::External))
                || f.cost < 0
            {
                return Err(ContentError::Invalid(format!(
                    "Invalid research field {}",
                    f.id
                )));
            }
            if f.grants.iter().any(|key| {
                self.techs
                    .get(key)
                    .is_none_or(|t| t.source != ApplicationSource::External)
            }) {
                return Err(ContentError::Invalid(format!(
                    "Invalid external grant in {}",
                    f.id
                )));
            }
            for key in &f.members {
                if self.techs.get(key).is_none_or(|t| t.cost != f.cost.max(1))
                    || self
                        .application_fields
                        .insert(key.clone(), f.id.clone())
                        .is_some()
                {
                    return Err(ContentError::Invalid(format!(
                        "Invalid field member {key} in {}",
                        f.id
                    )));
                }
            }
            if f.kind == FieldKind::External && f.previous.as_ref() == Some(&f.id) {
                continue;
            }
            let mut seen = BTreeSet::new();
            let mut previous = Some(f);
            while let Some(field) = previous {
                if !seen.insert(&field.id) {
                    return Err(ContentError::Invalid(format!(
                        "Cyclic research field {}",
                        f.id
                    )));
                }
                previous = field.previous.as_ref().and_then(|k| self.fields.get(k));
            }
        }
        Ok(())
    }
}
