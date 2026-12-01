//! Interactive widescreen desktop client for Antares 4X.

mod score;
mod setup;
use setup::{Setup, SetupAction};
mod accounts;
mod art;
mod audio;
mod battlefield;
mod campaign;
mod chrome;
mod colonies;
mod colony;
mod console;
mod construction;
mod council;
mod designer;
mod diplomacy;
mod encounter;
mod endgame;
mod feedback;
mod fleet;
mod fleet_ops;
mod founding;
mod hall;
mod hints;
mod info;
mod info_library;
mod inspector;
mod launch;
mod lettering;
mod management;
mod map;
mod news;
mod officers;
mod orbital;
mod orbital_belts;
mod orbital_globes;
mod orbital_suns;
mod packs;
mod preferences;
mod prospects;
mod refit;
mod reports;
mod research;
mod roster;
mod slots;
mod title_pan;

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
    about = "Antares 4X — Widescreen Master of Orion II Engine"
)]
struct Cli {
    /// Explicit path to a Master of Orion II data directory (read-only).
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Ordered mod directories (repeat the flag).
    #[arg(long = "pack", global = true)]
    packs: Vec<PathBuf>,
    /// Load Pack 0 from this directory instead of the copy embedded in the binary.
    #[arg(long, global = true)]
    base_pack: Option<PathBuf>,
    #[command(subcommand)]
    action: Option<CliAction>,

    /// Load a JSON save file directly on startup.
    #[arg(long)]
    save: Option<PathBuf>,
}

#[derive(Debug, clap::Subcommand)]
enum CliAction {
    /// Validate Pack 0, ordered overrides and authored portraits without a MOO2 install.
    Validate,
}
const QUICK_SAVE: &str = "saves/quicksave.json";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Antares 4X: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let catalog = packs::Catalog::load(cli.base_pack.as_deref(), &cli.packs)?;
    if cli.action.is_some() {
        println!(
            "Valid: {} ({} species, {} ordinary and special fields, {} presets)",
            catalog.rules.packs,
            catalog.rules.races().len(),
            catalog.rules.fields().len(),
            catalog.rules.sizes().len()
        );
        return Ok(());
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: ViewportBuilder::default()
            .with_title("Antares 4X")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
                "../assets/antares-icon.png"
            ))?)
            .with_inner_size([1600., 900.])
            .with_min_inner_size([820., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        "Antares",
        options,
        Box::new(move |cc| Ok(Box::new(launch::Locate::start(&cc.egui_ctx, cli, catalog)))),
    )?;
    Ok(())
}

type ActivePacks = (
    std::sync::Arc<ContentRegistry>,
    Vec<PathBuf>,
    std::collections::BTreeMap<String, TextureHandle>,
);
struct Notice {
    message: String,
    started: Instant,
    save_success: bool,
}

struct LoadFailure {
    path: PathBuf,
    message: String,
    mismatch: bool,
}

struct Client {
    intro: Option<endgame::Film>,
    title_pan: Option<title_pan::Pan>,
    generating: Option<Instant>,
    hall: Option<hall::Hall>,
    audio: audio::Audio,
    content: std::sync::Arc<ContentRegistry>,
    names: packs::InstalledNames,
    base_pack: Option<PathBuf>,
    paths: Vec<PathBuf>,
    manager: Option<packs::Manager>,
    suspended: Option<ActivePacks>,
    art: Art,
    setup: Setup,
    slots: Option<slots::Slots>,
    preferences: preferences::Preferences,
    campaign: Option<Campaign>,
    in_setup: bool,
    notice: Option<Notice>,
    load_error: Option<LoadFailure>,
}
impl Client {
    fn new(
        ctx: &Context,
        mut catalog: packs::Catalog,
        names: packs::InstalledNames,
        base_pack: Option<PathBuf>,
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
            hints::configure(style);
        });
        names.apply(&mut catalog.rules);
        let setup = Setup::new(&catalog.rules);
        let mut art = Art::new(ctx, &atlas, names.hull_plurals());
        chrome::keys::register_frames(ctx, &art);
        art.weapon_names = names.combat_weapon_names();
        art.set_portraits(ctx, catalog.portraits);
        let prefs = preferences::Preferences::read();
        let mut client = Self {
            intro: None,
            title_pan: None,
            generating: None,
            hall: None,
            audio: audio::Audio::new(atlas.data_dir()),
            content: catalog.rules.into(),
            paths: catalog.paths,
            manager: None,
            suspended: None,
            names,
            base_pack,
            slots: None,
            preferences: prefs.as_ref().copied().unwrap_or_default(),
            setup,
            art,
            campaign: None,
            in_setup: true,
            notice: None,
            load_error: None,
        };
        if let Err(e) = prefs {
            client.notify(format!("Read settings: {e}"));
        }
        if let Some(path) = save {
            client.load(path);
        } else if client.preferences.animations {
            match AssetAtlas::title_pan(&client.art.data_dir) {
                Ok(frames) => client.title_pan = Some(title_pan::Pan::new(frames)),
                Err(e) => client.notify(format!("Play MAINMENU.LBX: {e}")),
            }
            if !slots::checkpoint().is_file() {
                client.open_intro();
            }
        }
        client
    }
    fn open_intro(&mut self) {
        match endgame::Film::open(&self.art.data_dir, "INTRO.LBX", &mut self.audio) {
            Ok(film) => self.intro = Some(film),
            Err(e) => self.notify(format!("Play INTRO.LBX: {e}")),
        }
    }
    fn finish_generation(&mut self) {
        match self.setup.generate(&self.content) {
            Ok(game) => {
                self.audio.cue(41);
                let checkpoint = game.save_to_file(slots::checkpoint());
                self.load_error = None;
                self.campaign = Some(Campaign::new(game, &self.content, &self.preferences));
                self.in_setup = false;
                self.suspended = None;
                self.notice = None;
                if let Err(e) = checkpoint {
                    self.notify(format!("Could not save Continue checkpoint: {e}"));
                }
                if let Err(e) = self.setup.remember() {
                    self.notify(format!("Campaign started. Could not remember race: {e}"));
                }
            }
            Err(message) => self.notify(message),
        }
    }
    fn draw_pointer(&self, ctx: &Context) {
        if self.intro.is_some()
            || self
                .campaign
                .as_ref()
                .is_some_and(|c| c.game.encounter().is_some())
            || !matches!(
                ctx.output(|o| o.cursor_icon),
                CursorIcon::Default | CursorIcon::PointingHand
            )
            || ctx.wants_keyboard_input()
        {
            return;
        }
        if let Some(pos) = ctx.pointer_hover_pos() {
            let scale = (ctx.screen_rect().height() / 480.).clamp(1., 2.);
            ctx.set_cursor_icon(CursorIcon::None);
            ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("campaign pointer")))
                .image(
                    self.art.cursor.id(),
                    Rect::from_min_size(pos, self.art.cursor.size_vec2() * scale),
                    art::UV,
                    Color32::WHITE,
                );
        }
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.notice = Some(Notice {
            message: s.into(),
            started: Instant::now(),
            save_success: false,
        });
    }
    fn slot_notice(&mut self, verb: &str, path: &Path) {
        let message = format!("Campaign {}", verb.to_ascii_lowercase());
        if let Err(e) = slots::remember(path) {
            self.notify(format!(
                "{message}. Could not remember {}: {e}",
                path.display()
            ));
            return;
        }
        self.save_feedback(message);
    }
    fn save_feedback(&mut self, message: String) {
        self.notice = Some(Notice {
            message,
            started: Instant::now(),
            save_success: true,
        });
    }
    fn finish_previous(&mut self) -> Result<(), String> {
        let previous = self
            .suspended
            .as_ref()
            .map_or(&self.content, |saved| &saved.0);
        if let Some(campaign) = &mut self.campaign {
            campaign.finish_menu(previous, &mut self.preferences)?;
        }
        Ok(())
    }
    fn open_game(&mut self, path: &Path, game: GameState) {
        self.load_error = None;
        self.campaign = Some(Campaign::new(game, &self.content, &self.preferences));
        self.in_setup = false;
        self.suspended = None;
        self.slots = None;
        self.slot_notice("Loaded", path);
    }
    fn load(&mut self, path: &Path) {
        match read_campaign(path, &self.content) {
            Ok(game) => match self.finish_previous() {
                Ok(()) => self.open_game(path, game),
                Err(e) => {
                    self.load_error = Some(LoadFailure {
                        path: path.to_owned(),
                        message: e,
                        mismatch: false,
                    })
                }
            },
            Err(e) => {
                self.load_error = Some(LoadFailure {
                    path: path.to_owned(),
                    message: e.to_string(),
                    mismatch: matches!(e, antares_sim::SaveError::PackMismatch { .. }),
                });
                if !self.in_setup {
                    self.notify(e.to_string());
                }
            }
        }
    }
}
fn read_campaign(
    path: &Path,
    content: &ContentRegistry,
) -> Result<GameState, antares_sim::SaveError> {
    GameState::load_campaign_json(&std::fs::read_to_string(path)?, Some(content))
}
impl eframe::App for Client {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.notice.as_ref().is_some_and(|n| n.save_success)
            && ctx.input(|i| {
                i.pointer.any_pressed()
                    || i.events.iter().any(|ev| {
                        matches!(
                            ev,
                            Event::Key { pressed: true, .. } | Event::MouseWheel { .. }
                        )
                    })
            })
        {
            self.notice = None;
        }
        if let Some(film) = &mut self.intro {
            let result = CentralPanel::default()
                .frame(Frame::NONE.fill(Color32::BLACK))
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(
                            (ui.available_height() - ui.available_width() / 3.).max(0.) * 0.5,
                        );
                        film.draw(ui)
                    })
                    .inner
                })
                .inner;
            if !matches!(result, Ok(false))
                || ctx.input(|i| {
                    i.pointer.any_pressed()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, Event::Key { pressed: true, .. }))
                })
            {
                self.intro = None;
                self.audio.stop_movie();
                if let Err(e) = result {
                    self.notify(format!("Play INTRO.LBX: {e}"));
                }
                ctx.request_repaint();
            }
            return;
        }
        let mut title_shortcut = None;
        if let Some(pan) = &mut self.title_pan {
            match pan.show(ctx, &mut self.audio) {
                title_pan::Progress::Playing => return,
                title_pan::Progress::Finished(shortcut) => {
                    self.title_pan = None;
                    title_shortcut = shortcut;
                }
            }
        }
        if let Some(start) = self.generating {
            let minimum = Duration::from_millis(120);
            if let Some(remaining) = minimum.checked_sub(start.elapsed()) {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    self.art.backdrop(ui.painter(), ui.max_rect(), Vec2::ZERO);
                    let p = art::Panel::scene(ui);
                    let frame = p.area(168., 196., 304., 88.);
                    ui.painter()
                        .rect_filled(frame, 0., Color32::from_rgb(12, 20, 27));
                    self.art.bezel(ui.painter(), frame);
                    let caption = p.area(189., 216., 262., 48.);
                    self.art.text.emphasis.paint_plain(
                        ui.painter(),
                        caption,
                        "Generating galaxy...",
                        caption.height() * 0.48,
                        AMBER,
                        Align::Center,
                    );
                });
                ctx.request_repaint_after(remaining);
            } else {
                self.generating = None;
                self.finish_generation();
                ctx.request_repaint();
            }
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::F10)) {
            self.audio.settings_open = !self.audio.settings_open;
        }
        if self.audio.settings_open {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                self.art.backdrop(ui.painter(), ui.max_rect(), Vec2::ZERO);
            });
            self.audio.update(
                ctx,
                self.campaign
                    .as_ref()
                    .and_then(|c| c.track(&self.art, &self.preferences)),
            );
            self.audio.controls(ctx, &self.art);
            return;
        }
        if self.manager.is_some() {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                art::picture(
                    ui,
                    &self.art.panels[&art::PanelArt::Title],
                    art::Panel::scene(ui).rect,
                );
            });
        } else if let Some(mut slots) = self.slots.take() {
            if let Some(campaign) = self.campaign.as_mut().filter(|_| !self.in_setup) {
                campaign.slot_backdrop(ctx, &self.content, &self.art);
            } else {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    art::picture(
                        ui,
                        &self.art.panels[&art::PanelArt::Title],
                        art::Panel::scene(ui).rect,
                    );
                });
            }
            match slots.show(ctx, &self.art, self.campaign.as_ref().map(|c| &c.game)) {
                Some(slots::Action::Close) => {}
                Some(slots::Action::Save) => {
                    if let Some(campaign) = &mut self.campaign {
                        match campaign.save_slot(&mut slots, &self.content) {
                            Ok(path) => {
                                let settings =
                                    campaign.finish_menu(&self.content, &mut self.preferences);
                                self.slot_notice("Saved", &path);
                                if let Err(e) = settings
                                    && let Some(notice) = &mut self.notice
                                {
                                    notice.save_success = false;
                                    notice.message.push_str(&format!(" · {e}"));
                                }
                            }
                            Err(e) => {
                                slots.error = Some(e);
                                self.slots = Some(slots);
                            }
                        }
                    }
                }
                Some(slots::Action::Load(path)) => {
                    self.load(&path);
                    if let Some(e) = &self.load_error {
                        slots.mismatch = e.mismatch;
                        slots.error = Some(e.message.clone());
                        self.notice = None;
                        self.slots = Some(slots);
                    }
                }
                Some(slots::Action::Packs(path)) => {
                    let mut manager = packs::Manager::new(&self.paths);
                    manager.retry = Some(path);
                    self.manager = Some(manager);
                    self.slots = Some(slots);
                }
                None => self.slots = Some(slots),
            }
        } else if let Some(hall) = &mut self.hall {
            if hall.show(
                ctx,
                &self.art,
                &self.content,
                None,
                self.preferences.animations,
            ) {
                self.hall = None;
                self.audio.cue(41);
            }
        } else if let Some(campaign) = &mut self.campaign
            && !self.in_setup
        {
            self.art
                .orbital_clock
                .update(ctx.input(|i| i.time), self.preferences.animations);
            let before = campaign.game.turn();
            let action = campaign.show(
                ctx,
                &self.content,
                &self.art,
                &mut self.audio,
                &mut self.preferences,
            );
            if campaign.game.turn() != before {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.message.starts_with("Turn held."))
                {
                    self.notice = None;
                }
                self.audio.cue(40);
            }
            match action {
                Some(MenuAction::Slots(save)) => {
                    self.notice = None;
                    self.slots = Some(slots::Slots::new(save));
                }
                Some(MenuAction::Quit) => match campaign.game.save_to_file(slots::checkpoint()) {
                    Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                    Err(e) => self.notify(format!("Could not save Continue checkpoint: {e}")),
                },
                Some(MenuAction::Audio) => self.audio.settings_open = true,
                Some(MenuAction::Save) => match campaign.game.save_to_file(QUICK_SAVE) {
                    Ok(())
                        if campaign.game.ending().is_some()
                            || campaign.game.council().meeting.is_some() =>
                    {
                        endgame::saved(ctx)
                    }
                    Ok(()) => self.save_feedback("Campaign saved".into()),
                    Err(e) => self.notify(e.to_string()),
                },
                Some(MenuAction::Load) => self.load(Path::new(QUICK_SAVE)),
                Some(MenuAction::Setup) => {
                    self.in_setup = true;
                    self.setup = Setup::new(&self.content);
                    if campaign.game.ending().is_some() {
                        self.campaign = None;
                    } else {
                        self.setup.enter_galaxy();
                    }
                    self.notice = None;
                }
                Some(MenuAction::Notice(message)) => self.notify(message),
                None => {}
            }
        } else {
            match self.setup.show(
                ctx,
                &self.content,
                &self.art,
                self.campaign.is_some(),
                self.load_error.as_ref(),
                title_shortcut,
            ) {
                Some(SetupAction::Intro) => self.open_intro(),
                Some(SetupAction::RetryLoad) => {
                    if let Some(error) = self.load_error.take() {
                        self.load(&error.path);
                    }
                }
                Some(SetupAction::Audio) => self.audio.settings_open = true,
                Some(SetupAction::Resume) => {
                    if let Some((c, paths, portraits)) = self.suspended.take() {
                        self.content = c;
                        self.paths = paths;
                        self.art.mod_portraits = portraits;
                    }
                    if self.campaign.is_some() {
                        self.in_setup = false;
                    } else {
                        self.load(&audio::profile_dir().join("continue.json"));
                    }
                }
                Some(SetupAction::RepairPacks) => {
                    let mut manager = packs::Manager::new(&self.paths);
                    manager.retry = self.load_error.as_ref().map(|e| e.path.clone());
                    self.manager = Some(manager);
                }
                Some(SetupAction::Packs) => self.manager = Some(packs::Manager::new(&self.paths)),
                Some(SetupAction::Start) => {
                    self.generating = Some(Instant::now());
                    ctx.request_repaint();
                }
                Some(SetupAction::Hall) => {
                    match hall::Hall::open(&audio::profile_dir(), &self.content, None) {
                        Ok(h) => self.hall = Some(h),
                        Err(e) => self.notify(format!("Open Hall of Fame: {e}")),
                    }
                }
                Some(SetupAction::Load) => self.slots = Some(slots::Slots::new(false)),
                None => {}
            }
        }
        if let Some(manager) = &mut self.manager {
            let root = std::env::var_os("ANTARES_MOD_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("mods"));
            match manager.show(ctx, &self.art, &root) {
                Some(false) => self.manager = None,
                Some(true) => match packs::Catalog::load(self.base_pack.as_deref(), &manager.order)
                {
                    Ok(mut catalog) => {
                        self.names.apply(&mut catalog.rules);
                        let retry = if let Some(path) = manager.retry.clone() {
                            match read_campaign(&path, &catalog.rules) {
                                Ok(game) => Some((path, game)),
                                Err(e) => {
                                    manager.failure(e.to_string());
                                    return;
                                }
                            }
                        } else {
                            None
                        };
                        if retry.is_some()
                            && let Err(e) = self.finish_previous()
                        {
                            self.manager.as_mut().unwrap().failure(e);
                            return;
                        }
                        if retry.is_none() && self.campaign.is_some() && self.suspended.is_none() {
                            self.suspended = Some((
                                self.content.clone(),
                                self.paths.clone(),
                                self.art.mod_portraits.clone(),
                            ));
                        }
                        self.art.set_portraits(ctx, catalog.portraits);
                        self.paths = catalog.paths;
                        self.content = catalog.rules.into();
                        self.setup = Setup::new(&self.content);
                        self.manager = None;
                        if let Some((path, game)) = retry {
                            self.open_game(&path, game);
                        }
                    }
                    Err(e) => manager.failure(e),
                },
                None => {}
            }
        }
        if self.intro.is_some() {
            return;
        }
        self.audio.update(
            ctx,
            self.campaign
                .as_ref()
                .and_then(|c| c.track(&self.art, &self.preferences)),
        );
        self.audio.controls(ctx, &self.art);
        if self.notice.as_ref().is_some_and(|n| n.save_success)
            && self.campaign.as_ref().is_some_and(Campaign::covers_map)
        {
            self.notice = None;
        }
        if self.campaign.as_ref().is_some_and(Campaign::managing)
            && let Some(Notice { message, .. }) = &self.notice
        {
            if management::notice(
                ctx,
                &self.art,
                "management message",
                "Empire notice",
                message,
            ) {
                self.notice = None;
            }
        } else if let Some(Notice {
            message,
            started: start,
            ..
        }) = &self.notice
        {
            let lifetime = Duration::from_secs(6);
            if let Some(remaining) = lifetime.checked_sub(start.elapsed()) {
                let (space, popup) = self
                    .campaign
                    .as_ref()
                    .and_then(|campaign| campaign.notice_space(ctx.screen_rect()))
                    .unwrap_or((ctx.screen_rect(), None));
                let limit = (space.width() * 0.46).clamp(160., 550.);
                let font = &self.art.text.body;
                let height = (ctx.screen_rect().height() / 44.).clamp(14., 22.);
                let width = font
                    .width(&ctx.debug_painter(), message, height)
                    .clamp(98., limit);
                let measure = ctx.debug_painter();
                let lines = font.lines(&measure, message, height, width);
                let size = vec2(width + 18., height * 1.14 * lines.len() as f32 + 18.);
                let left = space.left() + 18.;
                let top = space.top() + 38.;
                let right = (space.right() - size.x - 18.).max(left);
                let bottom = (space.bottom() - size.y - 18.).max(top);
                let pos = [
                    pos2(left, top),
                    pos2(right, top),
                    pos2(left, bottom),
                    pos2(right, bottom),
                ]
                .into_iter()
                .find(|pos| popup.is_none_or(|p| !p.intersects(Rect::from_min_size(*pos, size))))
                .unwrap_or(pos2(left, top));
                Area::new("notice".into())
                    .order(Order::Tooltip)
                    .fixed_pos(pos)
                    .interactable(false)
                    .show(ctx, |ui| {
                        Frame::NONE
                            .fill(Color32::from_rgb(14, 21, 27))
                            .stroke(Stroke::new(1_f32, Color32::from_rgb(94, 108, 115)))
                            .inner_margin(9)
                            .show(ui, |ui| {
                                ui.set_width(width);
                                management::read_lines(
                                    ui,
                                    font,
                                    message,
                                    height,
                                    AMBER,
                                    Align::Min,
                                );
                            });
                    });
                ctx.request_repaint_after(remaining);
            } else {
                self.notice = None;
            }
        }
    }
}
fn title_case(s: &str) -> String {
    let mut letters = s.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + letters.as_str())
        .unwrap_or_default()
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
