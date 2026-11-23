use super::*;
use antares_sim::{Founding, GalaxyAge, RaceDraft};
pub(super) enum SetupAction {
    RetryLoad,
    Packs,
    Resume,
    Hall,
    Audio,
    Start,
    Load,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Galaxy,
    Race,
    Custom,
    Naming,
    Banner,
    Confirm,
}
pub(super) struct Setup {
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
            founding: Founding::default(),
            page: Page::Galaxy,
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
    fn galaxy(&mut self, ui: &mut Ui, content: &ContentRegistry) {
        let mut sizes: Vec<_> = content.sizes().values().collect();
        sizes.sort_by_key(|s| s.star_count);
        Grid::new("galaxy options").spacing([20., 12.]).show(ui, |ui| {
            ui.label("Galaxy size");
            ComboBox::from_id_salt("size").selected_text(title_case(&self.size)).show_ui(ui, |ui| {
                for p in sizes {
                    if ui
                        .selectable_value(&mut self.size, p.id.clone(), format!("{} · {} stars", title_case(&p.id), p.star_count))
                        .changed()
                    {
                        self.empires = p.default_empires;
                    }
                }
            });
            ui.end_row();
            ui.label("Galaxy age");
            ui.horizontal(|ui| {
                for age in [GalaxyAge::Young, GalaxyAge::Average, GalaxyAge::Old, GalaxyAge::Legacy] {
                    ui.selectable_value(&mut self.founding.age, age, format!("{age:?}"));
                }
            });
            ui.end_row();
            ui.label("Empires");
            ui.add(Slider::new(&mut self.empires, 1..=content.sizes()[&self.size].max_empires));
            ui.end_row();
            ui.label("Civilization");
            ui.horizontal(|ui| {
                for (value, label) in [
                    (Civilization::PreWarp, "Pre-Warp"),
                    (Civilization::Average, "Average"),
                    (Civilization::Advanced, "Advanced"),
                ] {
                    ui.selectable_value(&mut self.civilization, value, label);
                }
            });
            ui.end_row();
            ui.label("Difficulty");
            ComboBox::from_id_salt("difficulty")
                .selected_text(format!("{:?}", self.difficulty))
                .show_ui(ui, |ui| {
                    for level in [
                        Difficulty::Tutor,
                        Difficulty::Easy,
                        Difficulty::Average,
                        Difficulty::Hard,
                        Difficulty::Impossible,
                    ] {
                        ui.selectable_value(&mut self.difficulty, level, format!("{level:?}"));
                    }
                });
            ui.end_row();
            ui.label("Ship rules");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.ship_rules, ShipRules::Tactical, "Tactical");
                ui.selectable_value(&mut self.ship_rules, ShipRules::Strategic, "Strategic");
            });
            ui.end_row();
            ui.checkbox(&mut self.options.random_events, "Random Events");
            ui.checkbox(&mut self.options.antaran_attacks, "Antaran Attacks");
            ui.end_row();
            ui.label("Initiative");
            ui.add_enabled(
                self.ship_rules == ShipRules::Tactical,
                Checkbox::new(&mut self.founding.initiative, "Fastest ship first"),
            )
            .on_hover_text("Tactical battles order ships by initiative instead of moving one side at a time.");
            ui.end_row();
            ui.label("Galaxy seed");
            ui.add(TextEdit::singleline(&mut self.seed).desired_width(170.).hint_text("Random"));
            ui.end_row();
        });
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
            Page::Galaxy | Page::Race => Page::Galaxy,
            Page::Custom => {
                self.founding.custom = None;
                Page::Race
            }
            Page::Naming if self.founding.custom.is_some() => Page::Custom,
            Page::Naming => Page::Race,
            Page::Banner => Page::Naming,
            Page::Confirm => Page::Banner,
        };
    }
    pub(super) fn show(
        &mut self,
        ctx: &Context,
        c: &ContentRegistry,
        art: &Art,
        can_resume: bool,
        load_error: Option<&(PathBuf, String)>,
    ) -> Option<SetupAction> {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            art.backdrop(ui.painter(), ui.max_rect(), Vec2::ZERO)
        });
        let mut action = None;
        Window::new("New game setup")
            .id("setup".into())
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(Frame::window(&ctx.style()).inner_margin(18))
            .show(ctx, |ui| {
                ui.set_width(620.0_f32.min(ctx.screen_rect().width() - 64.));
                let page = self.page;
                ui.horizontal(|ui| {
                    ui.image((art.suns[3].id(), vec2(38., 38.)));
                    ui.heading(match page {
                        Page::Galaxy => "Antares",
                        Page::Race => "Choose a people",
                        Page::Custom => "Design a race",
                        Page::Naming => "Name your empire",
                        Page::Banner => "Choose a banner",
                        Page::Confirm => "Found your empire",
                    });
                    if page == Page::Custom
                        && let Some(d) = &self.founding.custom
                    {
                        ui.separator();
                        ui.colored_label(AMBER, format!("{} picks remaining", d.remaining(c)));
                    }
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(format!("setup-{page:?}"))
                    .max_height((ctx.screen_rect().height() - 215.).max(150.))
                    .show(ui, |ui| match page {
                        Page::Galaxy => {
                            self.galaxy(ui, c);
                            if c.packs.order.len() > 1 {
                                ui.label(format!("Packs: {}", c.packs.order.iter().map(|p|p.id.as_str()).collect::<Vec<_>>().join(" / ")));
                            }
                            if let Some((path, reason))=load_error {
                                ui.label("Previous load attempt");
                                ui.colored_label(AMBER,reason);
                                if ui.button("Retry requested save").on_hover_text(path.display().to_string()).clicked() {
                                    action=Some(SetupAction::RetryLoad);
                                }
                            }
                        },
                        Page::Race => {
                            ui.horizontal_top(|ui| {
                                if let Some(tex) = art.portrait(&c.races()[&self.race]) {
                                    ui.image((tex.id(), vec2(172., 190.)));
                                }
                                ui.vertical(|ui| {
                                    ComboBox::from_id_salt("race-template")
                                        .selected_text(&c.races()[&self.race].name)
                                        .show_ui(ui, |ui| {
                                            for r in c.races().values() {
                                                if ui.selectable_value(&mut self.race, r.id.clone(), &r.name).changed() {
                                                    self.founding = Founding {
                                                        age: self.founding.age,
                                                        initiative: self.founding.initiative,
                                                        ..Default::default()
                                                    };
                                                }
                                            }
                                        });
                                    let race = &c.races()[&self.race];
                                    let stock = RaceDraft::from_template(race);
                                    ui.label((0..53).filter(|&slot| stock.selected(slot)).map(pick_label).collect::<Vec<_>>().join(" · "));
                                    if ui.button("Customize").clicked() {
                                        self.founding.custom = Some(stock);
                                        self.page = Page::Custom;
                                    }
                                    if ui.add_enabled(Self::remembered_path().is_file(), Button::new("Recall last race")).clicked()
                                        && let Err(e) = self.recall(c)
                                    {
                                        self.error = e;
                                    }
                                });
                            });
                        }
                        Page::Custom => {
                            let draft = self.founding.custom.as_mut().unwrap();
                            ui.horizontal(|ui| {
                                ui.label("Species name");
                                ui.text_edit_singleline(&mut draft.name);
                                if ui.button("Clear traits").clicked() {
                                    draft.clear();
                                    self.error.clear();
                                }
                            });
                            for (group, label) in GROUPS.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add_sized([128., 20.], Label::new(*label));
                                    for n in 0..3 {
                                        pick_button(ui, c, draft, group * 3 + n, &mut self.error);
                                    }
                                });
                            }
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                for slot in 27..31 {
                                    pick_button(ui, c, draft, slot, &mut self.error);
                                }
                            });
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                for slot in 31..53 {
                                    pick_button(ui, c, draft, slot, &mut self.error);
                                }
                            });
                        }
                        Page::Naming => {
                            Grid::new("names").min_col_width(160.).show(ui, |ui| {
                                ui.label("Ruler");
                                ui.add(TextEdit::singleline(&mut self.founding.ruler).hint_text(&c.races()[&self.race].name));
                                ui.end_row();
                                ui.label("Home system");
                                ui.add(TextEdit::singleline(&mut self.founding.home).hint_text("Use generated name"));
                                ui.end_row();
                            });
                        }
                        Page::Banner => {
                            ui.horizontal_wrapped(|ui| {
                                for r in c.races().values() {
                                    let [red, green, blue] = r.color_rgb;
                                    if ui
                                        .add(Button::new("").min_size(vec2(38., 28.)).fill(Color32::from_rgb(red, green, blue)).stroke(
                                            if self.founding.banner.unwrap_or(c.races()[&self.race].color_rgb) == r.color_rgb {
                                                Stroke::new(3.0_f32, Color32::WHITE)
                                            } else {
                                                Stroke::NONE
                                            },
                                        ))
                                        .on_hover_text(&r.name)
                                        .clicked()
                                    {
                                        self.founding.banner = Some(r.color_rgb);
                                    }
                                }
                            });
                        }
                        Page::Confirm => {
                            let template = &c.races()[&self.race];
                            let draft = self.founding.custom.clone().unwrap_or_else(|| RaceDraft::from_template(template));
                            let [r, g, b] = self.founding.banner.unwrap_or(template.color_rgb);
                            ui.colored_label(Color32::from_rgb(r, g, b), &draft.name);
                            ui.label(format!(
                                "Ruler {}   ·   Home {}",
                                if self.founding.ruler.trim().is_empty() {
                                    &draft.name
                                } else {
                                    self.founding.ruler.trim()
                                },
                                if self.founding.home.trim().is_empty() {
                                    "(generated)"
                                } else {
                                    self.founding.home.trim()
                                }
                            ));
                            ui.label((0..53).filter(|&s| draft.selected(s)).map(pick_label).collect::<Vec<_>>().join(" · "));
                            ui.label(format!(
                                "{} stars · {:?} galaxy · {} empires · {:?} · {:?} civilization · {:?} combat",
                                c.sizes()[&self.size].star_count,
                                self.founding.age,
                                self.empires,
                                self.difficulty,
                                self.civilization,
                                self.ship_rules
                            ));
                            ui.label(format!(
                                "Events {} · Antarans {} · Ship initiative {} · Seed {}",
                                self.options.random_events,
                                self.options.antaran_attacks,
                                self.ship_rules == ShipRules::Tactical && self.founding.initiative,
                                if self.seed.trim().is_empty() { "random" } else { &self.seed }
                            ));
                        }
                    });
                if !self.error.is_empty() {
                    ui.colored_label(AMBER, &self.error);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if page != Page::Galaxy && ui.button("Back").clicked() {
                        self.back();
                    }
                    match page {
                        Page::Galaxy => {
                            if ui.add(primary("New Game")).clicked() {
                                self.page = Page::Race;
                                self.error.clear();
                            }
                            if ui.button("Packs…").on_hover_text(c.packs.to_string()).clicked(){action=Some(SetupAction::Packs);}
                            if ui.button("Audio").clicked() {
                                action = Some(SetupAction::Audio);
                            }
                            if ui.button("Load Save").on_hover_text(QUICK_SAVE).clicked() {
                                action = Some(SetupAction::Load);
                            }
                            if ui.button("Hall of Fame").clicked() {
                                action = Some(SetupAction::Hall);
                            }
                            if can_resume && ui.button("Resume game").clicked() {
                                action = Some(SetupAction::Resume);
                            }
                        }
                        Page::Race => {
                            if ui.add(primary("Choose stock race")).clicked() {
                                self.founding.custom = None;
                                self.page = Page::Naming;
                            }
                        }
                        Page::Custom => {
                            let draft = self.founding.custom.as_ref().unwrap();
                            let valid = draft.validate(c);
                            if ui
                                .add_enabled(valid.is_ok(), primary("Accept race"))
                                .on_disabled_hover_text(valid.err().map_or(String::new(), |e| e.to_string()))
                                .clicked()
                            {
                                self.page = Page::Naming;
                                self.error.clear();
                            }
                        }
                        Page::Naming => {
                            if ui.add(primary("Choose banner")).clicked() {
                                self.page = Page::Banner;
                            }
                        }
                        Page::Banner => {
                            if ui.add(primary("Review setup")).clicked() {
                                self.page = Page::Confirm;
                            }
                        }
                        Page::Confirm => {
                            if ui.add(primary("Start campaign")).clicked() {
                                action = Some(SetupAction::Start);
                            }
                        }
                    }
                    if page != Page::Galaxy && ui.button("Cancel setup").clicked() {
                        self.page = Page::Galaxy;
                        self.founding.custom = None;
                        self.error.clear();
                        if can_resume {
                            action = Some(SetupAction::Resume);
                        }
                    }
                });
                if page != Page::Galaxy && !ctx.wants_keyboard_input() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    self.back();
                }
            });
        action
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
fn pick_button(
    ui: &mut Ui,
    c: &ContentRegistry,
    d: &mut RaceDraft,
    slot: usize,
    error: &mut String,
) {
    let (label, effect) = if slot < 27 {
        (VALUES[slot / 3][slot % 3], pick_label(slot))
    } else {
        (ABILITIES[slot - 27].0, ABILITIES[slot - 27].1.to_owned())
    };
    let cost = c.pick_cost(slot).unwrap();
    if ui
        .add(Button::new(format!("{label} ({cost:+})")).selected(d.selected(slot)))
        .on_hover_text(format!("{effect}. Pick cost {cost:+}."))
        .clicked()
    {
        *error = d
            .edit(c, slot)
            .err()
            .map_or(String::new(), |e| e.to_string());
    }
}
