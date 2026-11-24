//! Headless strategic simulation. Commands are the only mutable gameplay interface.

// Expose read-only entity and catalog tables to the client.
macro_rules! table_accessors {
    ($($name:ident: $key:ty => $value:ty),+ $(,)?) => {
        $(pub fn $name(&self) -> &BTreeMap<$key, $value> { &self.$name })+
    };
}

mod council;
pub use council::*;
mod antarans;
pub use antarans::*;
mod monsters;
pub use monsters::*;
mod events;
pub use events::*;
mod officers;
pub use officers::*;
mod espionage;
pub use espionage::*;
mod agreements;
mod deals;
pub use agreements::TreatyAccount;
pub use deals::*;
mod diplomacy;
pub use diplomacy::*;
mod ai;
mod strategy;
pub use strategy::Invasion;
mod battle;
pub use battle::*;
mod budget;
mod commands;
mod content;
mod design;
mod economy;
mod strategic;
mod tactical;
mod travel;
pub use design::*;
pub use tactical::*;
mod evolution;
mod expedition;
mod founding;
pub use founding::*;
mod freight;
mod frontier;
pub use evolution::*;
mod packs;
pub use packs::*;
mod production;
pub use freight::*;
mod galaxy;
mod ground;
mod intelligence;
mod observation;
pub use intelligence::*;
pub use observation::Survey;
mod occupation;
pub use ground::*;
pub use occupation::*;
mod labor;
mod model;
mod refit;
mod research;
pub use refit::*;
mod save;
mod starting_research;
mod strength;
pub use research::{FieldKind, ResearchField};

pub use commands::*;
pub use content::*;
pub use economy::{
    ColonyYields, EmpireSummary, breakthrough_chance, construction_turns, first_research_chance_in,
};
pub use galaxy::{GalaxyConfig, GalaxyError};
pub use model::*;
pub use save::{SAVE_VERSION, SaveError, SaveFile};

pub const PARSECS_TO_WORLD: f32 = 60.0;

#[cfg(test)]
mod tests;
