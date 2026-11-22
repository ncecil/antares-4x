use crate::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchField {
    pub id: String,
    pub name: String,
    pub discipline: String,
    pub original: u16,
    pub cost: i32,
    pub previous: Option<String>,
    pub members: Vec<String>,
    #[serde(default)]
    pub starting: bool,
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
    fn legal_application(&self, c: &ContentRegistry, tech: &Tech) -> bool {
        let race = &c.races[&self.race_id];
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
    pub fn can_research(&self, c: &ContentRegistry, tech: &Tech) -> bool {
        if self.known_techs.contains(&tech.id)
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
        let Some(done) = &self.research_fields else {
            return false;
        };
        if done.contains(&field.id)
            || field.previous.as_ref().is_some_and(|p| !done.contains(p))
            || !self.legal_application(c, tech)
        {
            return false;
        }
        if c.races[&self.race_id].uncreative && !field.starting && field.cost != 50 {
            let choices: Vec<_> = field
                .members
                .iter()
                .filter(|key| self.legal_application(c, &c.techs[*key]))
                .collect();
            let mut rng = SimRng::new(
                self.research_seed ^ u64::from(field.original).wrapping_mul(0x9e3779b97f4a7c15),
            );
            return !choices.is_empty() && choices[rng.index(choices.len())] == &tech.id;
        }
        true
    }
    pub(crate) fn grant_selected(&mut self, c: &ContentRegistry, id: String) -> Vec<String> {
        let mut grants = vec![id.clone()];
        if let Some(field) = c.research_field(&id) {
            self.research_fields
                .get_or_insert_with(BTreeSet::new)
                .insert(field.id.clone());
            if c.races[&self.race_id].creative || field.starting {
                grants = field
                    .members
                    .iter()
                    .filter(|k| self.legal_application(c, &c.techs[*k]))
                    .cloned()
                    .collect();
            }
        }
        grants.retain(|key| self.known_techs.insert(key.clone()));
        grants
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
            if !originals.insert(f.original)
                || f.members.is_empty()
                || f.cost < 0
                || f.previous
                    .as_ref()
                    .is_some_and(|id| !self.fields.contains_key(id))
            {
                return Err(ContentError::Invalid(format!(
                    "Invalid research field {}",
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
