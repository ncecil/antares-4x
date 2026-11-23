//! Interactive widescreen desktop client for Antares.

mod accounts;
mod art;
mod audio;
mod battlefield;
mod campaign;
mod colonies;
mod colony;
mod construction;
mod designer;
mod diplomacy;
mod encounter;
mod endgame;
mod fleet_ops;
mod hall;
mod info;
mod inspector;
mod map;
mod officers;
mod prospects;
mod research;

use antares_assets::AssetAtlas;
use antares_sim::{Civilization, ContentRegistry, Difficulty, GalaxyConfig, GameState, ShipRules};
use art::{ACCENT, AMBER, Art};
use campaign::{Campaign, MenuAction};
use clap::Parser;
use eframe::egui::*;
use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Parser)]
#[command(
    name = "antares",
    about = "Antares — Widescreen Master of Orion II Engine"
)]
struct Cli {
    /// Explicit path to a Master of Orion II data directory (read-only).
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Load a JSON save file directly on startup.
    #[arg(long)]
    save: Option<PathBuf>,
}

const QUICK_SAVE: &str = "saves/quicksave.json";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Antares: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let mut atlas = AssetAtlas::load(cli.data_dir.as_deref()).map_err(|e| format!("{e}. Point --data-dir or ANTARES_DATA_DIR at your Master of Orion II installation or its data directory."))?;
    eprintln!("Antares assets: {}", atlas.data_dir().display());
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: ViewportBuilder::default()
            .with_inner_size([1600., 900.])
            .with_min_inner_size([820., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        "Antares",
        options,
        Box::new(move |cc| {
            let mut content = ContentRegistry::load(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"),
            )?;
            let names = &atlas.technology_names;
            content.set_technology_names(&names[..83], &names[83..295], &names[295..344]);
            content.set_system_names(
                std::mem::take(&mut atlas.home_names),
                std::mem::take(&mut atlas.system_names),
            );
            Ok(Box::new(Client::new(
                &cc.egui_ctx,
                content,
                atlas,
                cli.save.as_deref(),
            )))
        }),
    )?;
    Ok(())
}

struct Client {
    hall: Option<hall::Hall>,
    audio: audio::Audio,
    content: ContentRegistry,
    art: Art,
    setup: Setup,
    campaign: Option<Campaign>,
    notice: Option<(String, Instant)>,
}
impl Client {
    fn new(
        ctx: &Context,
        content: ContentRegistry,
        atlas: AssetAtlas,
        save: Option<&Path>,
    ) -> Self {
        let mut visuals = Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(15, 24, 37);
        visuals.window_fill = Color32::from_rgb(18, 29, 43);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(39, 56, 74);
        visuals.selection.bg_fill = Color32::from_rgb(37, 95, 107);
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| {
            style.spacing.item_spacing = vec2(8., 7.);
            style.spacing.button_padding = vec2(10., 5.);
        });
        let setup = Setup::new(&content);
        let mut client = Self {
            hall: None,
            audio: audio::Audio::new(atlas.data_dir()),
            content,
            setup,
            art: Art::new(ctx, &atlas),
            campaign: None,
            notice: None,
        };
        if let Some(path) = save {
            client.load(path);
        }
        client
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.notice = Some((s.into(), Instant::now()));
    }
    fn load(&mut self, path: &Path) {
        match GameState::load_from_file(path) {
            Ok(game) => {
                self.campaign = Some(Campaign::new(game, &self.content));
                self.notify(format!("Loaded {}", path.display()));
            }
            Err(e) => self.notify(e.to_string()),
        }
    }
}
impl eframe::App for Client {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F10)) {
            self.audio.settings_open = !self.audio.settings_open;
        }
        if let Some(hall) = &self.hall {
            let mut close = false;
            CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        hall.show(ui);
                        close = ui.button("Main menu").clicked();
                    });
                });
            });
            if close {
                self.hall = None;
            }
        } else if let Some(campaign) = &mut self.campaign {
            let before = campaign.game.turn();
            let action = campaign.show(ctx, &self.content, &self.art, &mut self.audio);
            if campaign.game.turn() != before {
                self.audio.cue(40);
            }
            match action {
                Some(MenuAction::Audio) => self.audio.settings_open = true,
                Some(MenuAction::Save) => match campaign.game.save_to_file(QUICK_SAVE) {
                    Ok(()) => self.notify(format!("Saved {QUICK_SAVE}")),
                    Err(e) => self.notify(e.to_string()),
                },
                Some(MenuAction::Load) => self.load(Path::new(QUICK_SAVE)),
                Some(MenuAction::Setup) => {
                    self.campaign = None;
                    self.notice = None;
                }
                Some(MenuAction::Notice(message)) => self.notify(message),
                None => {}
            }
        } else {
            match self.setup.show(ctx, &self.content, &self.art) {
                Some(SetupAction::Audio) => self.audio.settings_open = true,
                Some(SetupAction::Start) => match self.setup.generate(&self.content) {
                    Ok(game) => {
                        self.audio.cue(41);
                        self.campaign = Some(Campaign::new(game, &self.content));
                        self.notice = None;
                    }
                    Err(message) => self.notify(message),
                },
                Some(SetupAction::Hall) => {
                    match hall::Hall::open(&audio::profile_dir(), &self.content, None) {
                        Ok(h) => self.hall = Some(h),
                        Err(e) => self.notify(format!("Open Hall of Fame: {e}")),
                    }
                }
                Some(SetupAction::Load) => self.load(Path::new(QUICK_SAVE)),
                None => {}
            }
        }
        self.audio
            .update(self.campaign.as_ref().and_then(Campaign::track));
        self.audio.controls(ctx);
        if let Some((message, start)) = &self.notice {
            let lifetime = Duration::from_secs(6);
            if let Some(remaining) = lifetime.checked_sub(start.elapsed()) {
                Area::new("notice".into())
                    .order(Order::Tooltip)
                    .anchor(Align2::CENTER_BOTTOM, [0., -14.])
                    .interactable(false)
                    .show(ctx, |ui| {
                        Frame::popup(ui.style()).show(ui, |ui| {
                            ui.colored_label(AMBER, message);
                        });
                    });
                ctx.request_repaint_after(remaining);
            } else {
                self.notice = None;
            }
        }
    }
}
enum SetupAction {
    Hall,
    Audio,
    Start,
    Load,
}
struct Setup {
    options: antares_sim::CampaignOptions,
    difficulty: Difficulty,
    civilization: Civilization,
    ship_rules: ShipRules,
    size: String,
    race: String,
    empires: usize,
    seed: String,
}
impl Setup {
    fn new(content: &ContentRegistry) -> Self {
        let size = content
            .sizes()
            .get("small")
            .unwrap_or_else(|| content.sizes().first_key_value().unwrap().1);
        let race = content
            .races()
            .get("human")
            .unwrap_or_else(|| content.races().first_key_value().unwrap().1);
        Self {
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
    fn generate(&self, content: &ContentRegistry) -> Result<GameState, String> {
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
        GameState::new_campaign_with_options(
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
        )
        .map(|g| g.with_campaign_id(u128::from_le_bytes(identity)))
        .map_err(|e| e.to_string())
    }
    fn show(&mut self, ctx: &Context, content: &ContentRegistry, art: &Art) -> Option<SetupAction> {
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
            .frame(Frame::window(&ctx.style()).inner_margin(32))
            .show(ctx, |ui| {
                ui.set_width(355.);
                ui.horizontal(|ui| {
                    ui.image((art.suns[3].id(), vec2(48., 48.)));
                    ui.heading(
                        RichText::new("ANTARES")
                            .size(36.)
                            .strong()
                            .extra_letter_spacing(3.),
                    );
                });
                ui.separator();
                ui.heading("New galaxy");
                let mut sizes: Vec<_> = content.sizes().values().collect();
                sizes.sort_by_key(|s| s.star_count);
                Grid::new("galaxy options")
                    .spacing([20., 12.])
                    .show(ui, |ui| {
                        ui.label("Galaxy size");
                        ComboBox::from_id_salt("size")
                            .selected_text(title_case(&self.size))
                            .show_ui(ui, |ui| {
                                for p in sizes {
                                    if ui
                                        .selectable_value(
                                            &mut self.size,
                                            p.id.clone(),
                                            format!(
                                                "{} · {} stars",
                                                title_case(&p.id),
                                                p.star_count
                                            ),
                                        )
                                        .changed()
                                    {
                                        self.empires = p.default_empires;
                                    }
                                }
                            });
                        ui.end_row();
                        ui.label("Empires");
                        ui.add(Slider::new(
                            &mut self.empires,
                            1..=content.sizes()[&self.size].max_empires,
                        ));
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
                                    ui.selectable_value(
                                        &mut self.difficulty,
                                        level,
                                        format!("{level:?}"),
                                    );
                                }
                            });
                        ui.end_row();
                        ui.label("Ship rules");
                        ui.horizontal(|ui| {
                            ui.selectable_value(
                                &mut self.ship_rules,
                                ShipRules::Tactical,
                                "Tactical",
                            );
                            ui.selectable_value(
                                &mut self.ship_rules,
                                ShipRules::Strategic,
                                "Strategic",
                            );
                        });
                        ui.end_row();
                        ui.label("Player race");
                        ComboBox::from_id_salt("race")
                            .selected_text(&content.races()[&self.race].name)
                            .show_ui(ui, |ui| {
                                for r in content.races().values() {
                                    ui.selectable_value(&mut self.race, r.id.clone(), &r.name);
                                }
                            });
                        ui.end_row();
                        ui.checkbox(&mut self.options.random_events, "Random Events");
                        ui.checkbox(&mut self.options.antaran_attacks, "Antaran Attacks");
                        ui.end_row();
                        ui.label("Galaxy seed");
                        ui.add(
                            TextEdit::singleline(&mut self.seed)
                                .desired_width(170.)
                                .hint_text("Random"),
                        );
                        ui.end_row();
                    });
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui.add(primary("New Game")).clicked() {
                        action = Some(SetupAction::Start);
                    }
                    if ui.button("Audio").clicked() {
                        action = Some(SetupAction::Audio);
                    }
                    if ui.button("Load Save").on_hover_text(QUICK_SAVE).clicked() {
                        action = Some(SetupAction::Load);
                    }
                    if ui.button("Hall of Fame").clicked() {
                        action = Some(SetupAction::Hall);
                    }
                });
            });
        action
    }
}
fn title_case(s: &str) -> String {
    let mut letters = s.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + letters.as_str())
        .unwrap_or_default()
}
fn primary(label: &str) -> Button<'_> {
    Button::new(
        RichText::new(label)
            .strong()
            .color(Color32::from_rgb(8, 25, 32)),
    )
    .fill(ACCENT)
}

#[cfg(test)]
mod campaign_identity_tests {
    use super::*;
    #[test]
    fn same_interactive_setup_creates_distinct_lineages_with_identical_gameplay() {
        let c =
            ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
                .unwrap();
        let mut setup = Setup::new(&c);
        setup.seed = "42".into();
        let mut first = setup.generate(&c).unwrap();
        let mut second = setup.generate(&c).unwrap();
        assert_ne!(first.campaign_id(), second.campaign_id());
        let id = first.campaign_id().to_owned();
        for game in [&mut first, &mut second] {
            game.apply_command(
                &c,
                game.player_empire(),
                antares_sim::PlayerCommand::EndTurn,
            )
            .unwrap();
        }
        assert_eq!(
            GameState::load_from_json(&first.save_to_json().unwrap())
                .unwrap()
                .campaign_id(),
            id
        );
        assert_eq!(first.with_campaign_id(9), second.with_campaign_id(9));
    }
}
