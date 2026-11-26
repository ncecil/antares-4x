use super::*;
mod front;
mod people;
use antares_sim::{Founding, GalaxyAge, RaceDraft};
pub(crate) use people::trait_grid;
pub(super) enum SetupAction {
    Intro,
    RetryLoad,
    RepairPacks,
    Packs,
    Resume,
    Hall,
    Audio,
    Start,
    Load,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Title,
    Galaxy,
    Race,
    Custom,
    Naming,
    Banner,
    HomeName,
}
pub(super) struct Setup {
    advanced: bool,
    custom_armed: bool,
    template_page: usize,
    preview_race: Option<String>,
    founding: Founding,
    page: Page,
    error: String,
    options: antares_sim::CampaignOptions,
    difficulty: Difficulty,
    civilization: Civilization,
    ship_rules: ShipRules,
    size: String,
    race: String,
    empires: usize,
    pub(super) seed: String,
}
impl Setup {
    pub(super) fn new(content: &ContentRegistry) -> Self {
        let size = content
            .sizes()
            .get("small")
            .unwrap_or_else(|| content.sizes().first_key_value().unwrap().1);
        let race = content
            .races()
            .get("human")
            .unwrap_or_else(|| content.races().first_key_value().unwrap().1);
        Self {
            advanced: false,
            custom_armed: false,
            template_page: 0,
            preview_race: None,
            founding: Founding::default(),
            page: Page::Title,
            error: String::new(),
            options: Default::default(),
            difficulty: Difficulty::Average,
            civilization: Civilization::Average,
            ship_rules: ShipRules::Tactical,
            size: size.id.clone(),
            race: race.id.clone(),
            empires: size.default_empires,
            seed: String::new(),
        }
    }
    pub(super) fn feedback_view(&self) -> serde_json::Value {
        serde_json::json!({"screen": format!("{:?}", self.page), "race": self.race, "seed": self.seed, "galaxy_size": self.size})
    }
    pub(super) fn generate(&self, content: &ContentRegistry) -> Result<GameState, String> {
        let seed = match self.seed.trim() {
            "" => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64,
            s => s.parse().map_err(|_| {
                "Enter a whole-number seed between 0 and 18446744073709551615.".to_owned()
            })?,
        };
        let mut identity = [0; 16];
        getrandom::fill(&mut identity)
            .map_err(|e| format!("Could not identify the new campaign: {e}"))?;
        GameState::found_empire(
            content,
            GalaxyConfig {
                seed,
                size_id: self.size.clone(),
                empire_count: self.empires,
                player_race_id: self.race.clone(),
            },
            self.civilization,
            self.ship_rules,
            self.difficulty,
            self.options,
            &self.founding,
        )
        .map(|g| g.with_campaign_id(u128::from_le_bytes(identity)))
        .map_err(|e| e.to_string())
    }
    fn remembered_path() -> PathBuf {
        audio::profile_dir().join("last-race.json")
    }
    pub(super) fn remember(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(custom) = &self.founding.custom {
            let dir = audio::profile_dir();
            std::fs::create_dir_all(&dir)?;
            let file = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer_pretty(file.as_file(), custom)?;
            file.persist(Self::remembered_path())?;
        }
        Ok(())
    }
    fn recall(&mut self, c: &ContentRegistry) -> Result<(), String> {
        let bytes = std::fs::read(Self::remembered_path()).map_err(|e| e.to_string())?;
        let draft: RaceDraft = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        draft.validate(c).map_err(|e| e.to_string())?;
        self.race.clone_from(&draft.template);
        self.founding.custom = Some(draft);
        self.page = Page::Custom;
        Ok(())
    }
    fn back(&mut self) {
        self.error.clear();
        self.page = match self.page {
            Page::Galaxy | Page::Title => Page::Title,
            Page::Race => Page::Galaxy,
            Page::Custom => {
                self.custom_armed = false;
                self.founding.custom = None;
                Page::Race
            }
            Page::Naming if self.founding.custom.is_some() => Page::Custom,
            Page::Naming => Page::Race,
            Page::Banner => Page::Naming,
            Page::HomeName => Page::Banner,
        };
    }
    pub(super) fn show(
        &mut self,
        ctx: &Context,
        c: &ContentRegistry,
        art: &Art,
        can_resume: bool,
        load_error: Option<&LoadFailure>,
        title_shortcut: Option<Key>,
    ) -> Option<SetupAction> {
        if matches!(self.page, Page::Title | Page::Galaxy) {
            return self.front(ctx, c, art, can_resume, load_error, title_shortcut);
        }
        self.people(ctx, c, art)
    }
}
const GROUPS: [&str; 9] = [
    "Growth",
    "Food / farmer",
    "PP / worker",
    "RP / scientist",
    "BC / resident",
    "Ship defense",
    "Ship attack",
    "Ground combat",
    "Spying",
];
const VALUES: [[&str; 3]; 9] = [
    ["−50%", "+50%", "+100%"],
    ["−0.5", "+1", "+2"],
    ["−1", "+1", "+2"],
    ["−1", "+1", "+2"],
    ["−0.5", "+0.5", "+1"],
    ["−20", "+25", "+50"],
    ["−20", "+20", "+50"],
    ["−10", "+10", "+20"],
    ["−10", "+10", "+20"],
];
const ABILITIES: [(&str, &str); 26] = [
    ("Feudal", "Cheaper ships, reduced science"),
    ("Dictatorship", "Garrison morale and defensive spying"),
    ("Democracy", "More research and income"),
    ("Unification", "More industry and food, no ordinary morale"),
    ("Low-G", "Workers suffer on heavier worlds"),
    ("High-G", "Work heavy worlds without penalty"),
    ("Aquatic", "Ocean and wet climates support more residents"),
    ("Subterranean", "Extra population capacity"),
    ("Large home", "Larger starting planet"),
    ("Rich home", "Higher starting industry"),
    ("Poor home", "Lower starting industry"),
    ("Artifacts home", "Home scientists produce extra research"),
    ("Cybernetic", "Residents consume food and industry"),
    ("Lithovore", "Residents need no food and cannot farm"),
    ("Repulsive", "Restricted audiences and offers"),
    ("Charismatic", "Improved diplomacy and recruitment"),
    ("Uncreative", "One available application per field"),
    ("Creative", "Earn all eligible applications in a field"),
    ("Tolerant", "Greater capacity and pollution tolerance"),
    ("Fantastic traders", "Increased trade income"),
    ("Telepathic", "Cruisers can subjugate colonies"),
    ("Lucky", "Changes event and raid targeting"),
    ("Omniscient", "Observe distant fleets"),
    (
        "Stealthy ships",
        "Harder for other empires to detect fleets",
    ),
    ("Trans-Dimensional", "Faster fleets and combat maneuvering"),
    ("Warlord", "Extra command capacity from colonies"),
];
fn pick_label(slot: usize) -> String {
    if slot < 27 {
        format!("{} {}", GROUPS[slot / 3], VALUES[slot / 3][slot % 3])
    } else {
        ABILITIES[slot - 27].0.to_owned()
    }
}
