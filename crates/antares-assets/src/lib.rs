//! Read-only Master of Orion II LBX asset loader.

/// Decoded RGBA8 image buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub mod audio;
pub mod cinema;
mod lbx;
mod lettering;
mod surface;
pub use lbx::{DecodeError, LbxArchive, Palette, decode_sprite, read_palette};
pub use lettering::BitmapFont;
pub use surface::{SurfaceLibrary, SurfaceSprite};

use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipIconKind {
    Scout,
    Colony,
    Frigate,
    Destroyer,
    Freighter,
}
impl ShipIconKind {
    pub const ALL: [Self; 5] = [
        Self::Scout,
        Self::Colony,
        Self::Frigate,
        Self::Destroyer,
        Self::Freighter,
    ];
}

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("Master of Orion II installation was not found")]
    InstallNotFound,
    #[error("could not read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path}: {source}")]
    Archive { path: PathBuf, source: DecodeError },
    #[error("{path}, entry {index}: {source}")]
    Entry {
        path: PathBuf,
        index: usize,
        source: DecodeError,
    },
    #[error("expected a 640×480 galaxy console in {0}, entry 0")]
    ConsoleSize(PathBuf),
}

struct Installation {
    dir: PathBuf,
    files: BTreeMap<String, PathBuf>,
}

impl Installation {
    fn packaged_data(path: &Path) -> Option<PathBuf> {
        const BOXER_DISK: &str = "Contents/Resources/Master Of Orion 2.boxer/C.harddisk";
        [
            path.join("data"),
            path.join("Master Of Orion 2.app").join(BOXER_DISK),
            path.join(BOXER_DISK),
        ]
        .into_iter()
        .find(|dir| dir.is_dir())
    }

    fn open(path: &Path) -> Result<Self, AssetError> {
        let dir = Self::packaged_data(path).unwrap_or_else(|| path.to_owned());
        let read_error = |source| AssetError::Read {
            path: dir.clone(),
            source,
        };
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(&dir).map_err(read_error)? {
            let entry = entry.map_err(read_error)?;
            files.insert(
                entry.file_name().to_string_lossy().to_ascii_uppercase(),
                entry.path(),
            );
        }
        Ok(Self { dir, files })
    }

    fn discover(explicit: Option<&Path>) -> Result<Self, AssetError> {
        let configured = env::var_os("ANTARES_DATA_DIR").map(PathBuf::from);
        if let Some(path) = explicit.or(configured.as_deref()) {
            return Self::open(path);
        }
        let home = env::var_os("HOME").ok_or(AssetError::InstallNotFound)?;
        Self::discover_steam(Path::new(&home))
    }

    fn discover_steam(home: &Path) -> Result<Self, AssetError> {
        for prefix in [
            ".local/share/Steam",
            ".steam/steam",
            "Library/Application Support/Steam",
        ] {
            let root = home.join(prefix).join("steamapps/common/Master of Orion 2");
            if let Some(dir) = Self::packaged_data(&root) {
                return Self::open(&dir);
            }
        }
        Err(AssetError::InstallNotFound)
    }

    fn archive(&self, name: &str) -> Result<InstalledArchive, AssetError> {
        let path = self
            .files
            .get(name)
            .cloned()
            .unwrap_or_else(|| self.dir.join(name));
        let bytes = fs::read(&path).map_err(|source| AssetError::Read {
            path: path.clone(),
            source,
        })?;
        // The Mac Steam depot ends during the last ambassador's optional speech
        // animation. The complete stills are also used by the diplomacy screen.
        let archive =
            LbxArchive::parse_directory(bytes, name == "DIPLOMAT.LBX").map_err(|source| {
                AssetError::Archive {
                    path: path.clone(),
                    source,
                }
            })?;
        Ok(InstalledArchive { path, archive })
    }
}

struct InstalledArchive {
    path: PathBuf,
    archive: LbxArchive,
}
impl InstalledArchive {
    fn decode<T>(
        &self,
        index: usize,
        decode: impl FnOnce(&[u8]) -> Result<T, DecodeError>,
    ) -> Result<T, AssetError> {
        self.archive
            .entry(index)
            .and_then(decode)
            .map_err(|source| AssetError::Entry {
                path: self.path.clone(),
                index,
                source,
            })
    }

    fn sprites(
        &self,
        palette: &Palette,
        indices: impl Iterator<Item = usize>,
    ) -> Result<Vec<RgbaImage>, AssetError> {
        indices
            .map(|i| self.decode(i, |entry| decode_sprite(entry, palette)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelArt {
    Title,
    SetupBase,
    GalaxySetup,
    GameSettings,
    LoadSlots,
    SaveSlots,
    CustomRace,
    EvolutionTitle,
    ResearchManual,
    ResearchMandatory,
    CategoryManual,
    CategoryMandatory,
    Banner,
    PortraitFrame,
    RaceHeading,
    TemplateHeading,
    FleetHeader,
    FleetCells,
    FleetSelection,
    FleetStatus,
    FleetHeaderLarge,
    FleetCellsLarge,
    FleetStatusLarge,
    FleetClose,
    FleetScroll,
    System,
    OrbitSelector,
    Colony,
    ColonySky,
    SystemName,
    ColonySummary,
    PlanetSummary,
    FleetOperations,
    Information,
    Confirmation,
    Governor,
    Tax,
    FreighterQuantity,
    Construction,
    Designer,
    Relations,
    RaceReport,
    Personnel,
    CaptainGrid,
    AdministratorSystem,
    OfficerOffer,
    RefitBay,
    RefitTemplates,
    TurnSummary,
    RaidFrame,
    Score,
    Hall,
}

/// Installed Science Room sequence. The first pass can include an introduction
/// before the recurring frames (notably the Meklar scientist and the cover).
pub struct ScienceSequence<T> {
    frames: Vec<T>,
    restart: usize,
}
impl<T> ScienceSequence<T> {
    pub fn frame_index(&self, step: usize) -> usize {
        let count = self.frames.len();
        if step < count {
            step
        } else {
            self.restart + (step - count) % (count - self.restart)
        }
    }
    pub fn frame(&self, step: usize) -> &T {
        &self.frames[self.frame_index(step)]
    }
    pub fn map<U>(&self, f: impl FnMut(&T) -> U) -> ScienceSequence<U> {
        ScienceSequence {
            frames: self.frames.iter().map(f).collect(),
            restart: self.restart,
        }
    }
}

#[derive(Clone, Copy)]
enum ScienceLayer {
    Scientist,
    Projector,
    Application,
}

fn science_sequence(
    entry: &[u8],
    palette: &Palette,
    layer: ScienceLayer,
) -> Result<ScienceSequence<RgbaImage>, DecodeError> {
    let first = decode_sprite(entry, palette)?;
    let count = usize::from(entry[6]);
    let restart = usize::from(entry[8]);
    if restart >= count || first.pixels.len() > (96 * 1024 * 1024) / count {
        return Err(DecodeError("invalid science sequence size or restart"));
    }
    let stencil = entry[11] & 0x20 != 0;
    let restart = match layer {
        ScienceLayer::Scientist if !stencil => count - 1,
        ScienceLayer::Scientist | ScienceLayer::Application if stencil && restart == count - 1 => 0,
        ScienceLayer::Application if stencil => count - 1,
        _ => restart,
    };
    let frames = if matches!(layer, ScienceLayer::Scientist) {
        lbx::expand_frames(entry, palette, first)?
    } else {
        let mut frames = vec![first];
        for i in 1..count {
            frames.push(lbx::decode_keyframe(entry, palette, i)?);
        }
        frames
    };
    Ok(ScienceSequence { frames, restart })
}

pub struct LetteringPalettes {
    pub galaxy: Palette,
    pub research_manual: Palette,
    pub research_mandatory: Palette,
    pub news: Palette,
}

pub struct AssetAtlas {
    pub surface: std::sync::Arc<SurfaceLibrary>,
    data_dir: PathBuf,
    pub fonts: Vec<BitmapFont>,
    pub lettering_palettes: LetteringPalettes,
    pub cursor: RgbaImage,
    pub rings: Vec<RgbaImage>,
    pub belts: Vec<RgbaImage>,
    pub system_flags: Vec<RgbaImage>,
    pub fleet_keys: BTreeMap<usize, [RgbaImage; 2]>,
    pub system_close: [RgbaImage; 2],
    pub gas_giant: RgbaImage,
    pub console_keys: Vec<[RgbaImage; 2]>,
    pub race_buttons: Vec<[RgbaImage; 2]>,
    pub custom_keys: Vec<[RgbaImage; 2]>,
    pub banner_faces: Vec<RgbaImage>,
    pub trait_labels: Vec<String>,
    pub credits: Vec<(String, String)>,
    pub report_keys: Vec<[RgbaImage; 2]>,
    pub session_keys: Vec<[RgbaImage; 2]>,
    pub title_faces: Vec<RgbaImage>,
    pub setup_icons: Vec<RgbaImage>,
    pub setup_keys: Vec<[RgbaImage; 2]>,
    pub game_menu: RgbaImage,
    pub volume_bar: RgbaImage,
    pub game_keys: Vec<[RgbaImage; 2]>,
    pub race_portraits: Vec<RgbaImage>,
    pub colony_officers: Vec<RgbaImage>,
    pub officer_portraits: Vec<RgbaImage>,
    pub officer_names: Vec<(String, String)>,
    pub officer_keys: Vec<[RgbaImage; 2]>,
    pub offer_keys: Vec<[RgbaImage; 2]>,
    pub skill_icons: Vec<RgbaImage>,
    pub officer_labels: Vec<String>,
    pub relations_keys: Vec<[RgbaImage; 2]>,
    pub relations_pictures: BTreeMap<usize, RgbaImage>,
    pub ambassadors: Vec<RgbaImage>,
    pub greetings: BTreeMap<usize, (bool, Vec<String>)>,
    pub treaty_labels: Vec<String>,
    pub counteroffer_labels: [String; 4],
    pub command_labels: Vec<String>,
    pub ruler_prompt: String,
    pub ruler_names: Vec<String>,
    pub system_labels: Vec<String>,
    pub combat_labels: Vec<String>,
    pub trait_names: Vec<String>,
    pub trait_conjunction: String,
    pub relations_labels: Vec<String>,
    pub site_labels: Vec<String>,
    pub economy_labels: Vec<String>,
    pub freight_labels: Vec<String>,
    pub hull_images: Vec<RgbaImage>,
    pub fleet_hulls: BTreeMap<(usize, usize), Vec<RgbaImage>>,
    pub council_room: Vec<RgbaImage>,
    pub council_messages: Vec<String>,
    pub score_portraits: Vec<RgbaImage>,
    pub captive_icons: Vec<RgbaImage>,
    pub council_tributes: Vec<String>,
    pub council_delegates: Vec<RgbaImage>,
    pub newsroom: Vec<RgbaImage>,
    pub news_pictures: Vec<RgbaImage>,
    pub news_scripts: Vec<String>,
    pub news_title: String,
    pub antaran_threats: Vec<String>,
    pub textbox: Vec<RgbaImage>,
    pub textbox_pressed: RgbaImage,
    pub antaran_room: Vec<RgbaImage>,
    pub antares_planet: RgbaImage,
    pub monster_hulls: BTreeMap<usize, Vec<RgbaImage>>,
    pub occupation_panel: RgbaImage,
    pub occupation_keys: BTreeMap<usize, [RgbaImage; 2]>,
    pub combat_planets: Vec<RgbaImage>,
    pub ground_panel: RgbaImage,
    pub ground_troops: Vec<(RgbaImage, RgbaImage)>,
    pub bomb_effects: Vec<Vec<RgbaImage>>,
    pub battle_panel: RgbaImage,
    pub battle_space: Vec<RgbaImage>,
    pub battle_options: RgbaImage,
    pub battle_light: [RgbaImage; 2],
    pub battle_detail: RgbaImage,
    pub battle_keys: Vec<[RgbaImage; 2]>,
    pub ordnance: Vec<Vec<RgbaImage>>,
    pub combat_effects: BTreeMap<String, Vec<RgbaImage>>,
    pub fire_points: Vec<[[i16; 2]; 4]>,
    pub combat_hulls: Vec<Vec<RgbaImage>>,
    pub design_keys: BTreeMap<usize, [RgbaImage; 2]>,
    pub station_panels: BTreeMap<usize, RgbaImage>,
    pub refit_keys: Vec<[RgbaImage; 2]>,
    pub research_keys: BTreeMap<usize, [RgbaImage; 2]>,
    pub discovery_caption: String,
    pub science_machine: ScienceSequence<RgbaImage>,
    pub science_cover: ScienceSequence<RgbaImage>,
    pub scientists: Vec<RgbaImage>,
    pub technology_names: Vec<String>,
    pub home_names: Vec<String>,
    pub system_names: Vec<String>,
    pub panels: BTreeMap<PanelArt, RgbaImage>,
    pub help_titles: Vec<String>,
    pub reference_index: Vec<Vec<(String, usize)>>,
    pub info_chart: Vec<RgbaImage>,
    pub info_keys: BTreeMap<usize, [RgbaImage; 2]>,
    pub review_pictures: Vec<RgbaImage>,
    pub review_headings: Vec<String>,
    pub help_topics: Vec<String>,
    pub garrison_icons: Vec<RgbaImage>,
    pub help_frame: Vec<RgbaImage>,
    pub colony_icons: Vec<RgbaImage>,
    pub planet_keys: Vec<[RgbaImage; 2]>,
    pub roster_keys: Vec<[RgbaImage; 2]>,
    pub roster_marks: Vec<RgbaImage>,
    pub prospect_bodies: Vec<RgbaImage>,
    pub order_markers: Vec<RgbaImage>,
    pub summary_keys: Vec<[RgbaImage; 2]>,
    pub yard_keys: Vec<[RgbaImage; 2]>,
    pub name_key: [RgbaImage; 2],
    pub surface_keys: Vec<[RgbaImage; 2]>,
    pub freighter_keys: Vec<[RgbaImage; 2]>,
    pub tax_keys: Vec<[RgbaImage; 2]>,
    pub answer_keys: Vec<[RgbaImage; 2]>,
    pub workers: Vec<RgbaImage>,
    pub structures: BTreeMap<usize, RgbaImage>,
    pub housing: Vec<RgbaImage>,
    stars: Vec<RgbaImage>,
    suns: Vec<RgbaImage>,
    planets: Vec<RgbaImage>,
    ships: Vec<RgbaImage>,
    pub colony_planets: Vec<RgbaImage>,
    orbital_planets: Vec<RgbaImage>,
    fleet_markers: Vec<RgbaImage>,
    console: RgbaImage,
    backgrounds: Vec<RgbaImage>,
    pub nebula_masks: Vec<(usize, Vec<bool>)>,
    nebulae: Vec<RgbaImage>,
}
impl AssetAtlas {
    pub fn load(explicit_dir: Option<&Path>) -> Result<Self, AssetError> {
        let install = Installation::discover(explicit_dir)?;
        let fonts = install.archive("FONTS.LBX")?;
        let base = fonts.decode(1, read_palette)?;
        let colony_palette = fonts.decode(2, read_palette)?;
        let ground_palette =
            fonts.decode(0, |entry| lbx::ground_palette(entry, &colony_palette))?;
        let buffer = install.archive("BUFFER0.LBX")?;
        let palette = buffer.decode(0, |e| lbx::sprite_palette(e, &base))?;
        let console = buffer.decode(0, |entry| decode_sprite(entry, &palette))?;
        if (console.width, console.height) != (640, 480) {
            return Err(AssetError::ConsoleSize(buffer.path));
        }
        let lettering = (1..=4)
            .map(|style| fonts.decode(0, |e| lettering::decode(e, style)))
            .collect::<Result<_, _>>()?;
        let cursor = fonts.decode(1, |e| {
            let data = e
                .get(1024..1600)
                .ok_or(DecodeError("missing pointer image"))?;
            Ok(RgbaImage {
                width: 24,
                height: 24,
                pixels: data
                    .iter()
                    .flat_map(|&i| if i == 0 { [0; 4] } else { palette[i as usize] })
                    .collect(),
            })
        })?;
        let keys = |archive: &InstalledArchive,
                    entries: std::ops::RangeInclusive<usize>,
                    colors: &Palette| {
            entries
                .map(|i| {
                    archive.decode(i, |e| {
                        Ok([
                            lbx::decode_keyframe(e, colors, 0)?,
                            lbx::decode_keyframe(e, colors, 1)?,
                        ])
                    })
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let console_keys = keys(&buffer, 1..=10, &palette)?;
        let game = install.archive("GAME.LBX")?;
        let game_menu = game.decode(0, |e| decode_sprite(e, &palette))?;
        let game_keys = keys(&game, 1..=6, &palette)?;
        let starbg = install.archive("STARBG.LBX")?;
        let names = install.archive("STARNAME.LBX")?;
        let ships = install.archive("SHIPS.LBX")?;
        let ship_palette = ships.decode(249, |e| lbx::sprite_palette(e, &palette))?;
        // SHIPS stores shape banks by builder and a separate palette entry per owner.
        let mut fleet_hulls = BTreeMap::new();
        for owner in 0..8 {
            let colors = ships.decode(owner * 50 + 49, |e| lbx::sprite_palette(e, &palette))?;
            for builder in 0..8 {
                let shapes = (0..49).map(|i| builder * 50 + i);
                fleet_hulls.insert((builder, owner), ships.sprites(&colors, shapes)?);
            }
        }
        let picture = |name, index, pal: &Palette| {
            install
                .archive(name)?
                .decode(index, |e| decode_sprite(e, pal))
        };
        use PanelArt::*;
        let mut panels = BTreeMap::new();
        for (panel, i) in [(GameSettings, 29), (LoadSlots, 11), (SaveSlots, 14)] {
            panels.insert(panel, game.decode(i, |e| decode_sprite(e, &palette))?);
        }
        let session_keys = [9, 10, 12, 13, 15]
            .into_iter()
            .map(|i| {
                game.decode(i, |e| {
                    Ok([
                        lbx::decode_keyframe(e, &palette, 0)?,
                        lbx::decode_keyframe(e, &palette, 1)?,
                    ])
                })
            })
            .collect::<Result<_, _>>()?;
        let design = install.archive("DESIGN.LBX")?;
        let design_colors = design.decode(0, |e| lbx::sprite_palette(e, &palette))?;
        let mut design_keys = BTreeMap::new();
        for range in [1..=11, 13..=16, 22..=27, 38..=42, 71..=71] {
            design_keys.extend(range.clone().zip(keys(&design, range, &design_colors)?));
        }
        for i in (43..=47).chain(49..=66) {
            design_keys.insert(
                i,
                design.decode(i, |e| {
                    Ok([
                        lbx::decode_keyframe(e, &design_colors, 1)?,
                        lbx::decode_keyframe(e, &design_colors, 2)?,
                    ])
                })?,
            );
        }
        let station_panels = [28, 29, 30, 32, 33, 34, 35, 36, 37, 48, 68, 69, 70]
            .into_iter()
            .map(|i| Ok((i, design.decode(i, |e| decode_sprite(e, &design_colors))?)))
            .collect::<Result<_, AssetError>>()?;
        let refit = install.archive("REFITPUP.LBX")?;
        let refit_colors = refit.decode(0, |e| lbx::sprite_palette(e, &colony_palette))?;
        panels.insert(
            RefitBay,
            refit.decode(0, |e| decode_sprite(e, &refit_colors))?,
        );
        panels.insert(
            RefitTemplates,
            refit.decode(4, |e| decode_sprite(e, &refit_colors))?,
        );
        let refit_keys = keys(&refit, 1..=3, &refit_colors)?;
        let menu = install.archive("MAINMENU.LBX")?;
        let menu_colors = menu.decode(2, |e| lbx::sprite_palette(e, &base))?;
        panels.insert(Title, menu.decode(2, |e| decode_sprite(e, &menu_colors))?);
        let title_faces = menu.sprites(&menu_colors, 3..21)?;
        let race_options = install.archive("RACEOPT.LBX")?;
        let setup_colors = race_options.decode(0, |e| lbx::sprite_palette(e, &base))?;
        panels.insert(
            SetupBase,
            race_options.decode(0, |e| decode_sprite(e, &setup_colors))?,
        );
        let selection = install.archive("RACESEL.LBX")?;
        panels.insert(
            PortraitFrame,
            selection.decode(0, |e| decode_sprite(e, &setup_colors))?,
        );
        let banner_colors = selection.decode(32, |e| lbx::sprite_palette(e, &setup_colors))?;
        panels.insert(
            Banner,
            selection.decode(32, |e| decode_sprite(e, &banner_colors))?,
        );
        let banner_faces = selection.sprites(&banner_colors, 34..138)?;
        for (panel, entry) in [(RaceHeading, 33), (TemplateHeading, 29)] {
            panels.insert(
                panel,
                selection.decode(entry, |e| decode_sprite(e, &setup_colors))?,
            );
        }
        let race_buttons = keys(&selection, 1..=14, &setup_colors)?;
        let custom_colors = race_options.decode(4, |e| lbx::sprite_palette(e, &setup_colors))?;
        panels.insert(
            CustomRace,
            race_options.decode(4, |e| decode_sprite(e, &custom_colors))?,
        );
        panels.insert(EvolutionTitle, picture("PATCH13.LBX", 0, &custom_colors)?);
        let mut custom_keys = keys(&race_options, 1..=3, &custom_colors)?;
        custom_keys.extend(keys(&race_options, 5..=5, &custom_colors)?);
        let research = install.archive("TECHSEL.LBX")?;
        let science_colors = install
            .archive("SCIENCE.LBX")?
            .decode(0, |e| lbx::sprite_palette(e, &base))?;
        let research_colors = research.decode(0, |e| lbx::sprite_palette(e, &science_colors))?;
        let mut research_keys = BTreeMap::new();
        for (mode, category, first, colors) in [
            (ResearchMandatory, CategoryMandatory, 0, &research_colors),
            (ResearchManual, CategoryManual, 14, &palette),
        ] {
            for (panel, i) in [(mode, first), (category, first + 9)] {
                panels.insert(panel, research.decode(i, |e| decode_sprite(e, colors))?);
            }
            for range in [first + 1..=first + 8, first + 10..=first + 12] {
                research_keys.extend(range.clone().zip(keys(&research, range, colors)?));
            }
        }
        research_keys.extend((27..=27).zip(keys(&research, 27..=27, &palette)?));
        let scientists = (0..13)
            .map(|i| {
                install
                    .archive(&format!("SR_R{i:X}_SC.LBX"))?
                    .decode(0, |e| {
                        if i == 7 {
                            lbx::animation_frame(e, &research_colors, 17)
                        } else {
                            decode_sprite(e, &research_colors)
                        }
                    })
            })
            .collect::<Result<_, _>>()?;
        let setup = install.archive("NEWGAME.LBX")?;
        let mut setup_colors = setup_colors;
        for i in 1..=3 {
            setup_colors = setup.decode(i, |e| lbx::sprite_palette(e, &setup_colors))?;
        }
        panels.insert(
            GalaxySetup,
            setup.decode(28, |e| decode_sprite(e, &setup_colors))?,
        );
        let setup_icons = setup.sprites(&setup_colors, 1..23)?;
        let setup_keys = keys(&setup, 23..=27, &setup_colors)?;
        let prospects = install.archive("PLNTSUM.LBX")?;
        let planet_colors = prospects.decode(0, |e| lbx::sprite_palette(e, &base))?;
        panels.insert(
            PlanetSummary,
            prospects.decode(0, |e| decode_sprite(e, &planet_colors))?,
        );
        let info = install.archive("INFO.LBX")?;
        let info_base = info.decode(1, |e| lbx::sprite_palette(e, &base))?;
        let info_colors = info.decode(0, |e| lbx::sprite_palette(e, &info_base))?;
        panels.insert(
            Information,
            info.decode(0, |e| decode_sprite(e, &info_colors))?,
        );
        let mut info_keys = BTreeMap::new();
        for range in [2..=11, 14..=21] {
            info_keys.extend(range.clone().zip(keys(&info, range, &info_colors)?));
        }
        let help = install.archive("HELP.LBX")?;
        let help_topics = help.decode(0, |entry| {
            let topics = lbx::help_topics(entry)?;
            if topics.len() <= 250 {
                return Err(DecodeError("missing Info help topics"));
            }
            Ok(topics)
        })?;
        let mut chart_ink = info_colors;
        for (i, color) in chart_ink.iter_mut().enumerate().take(9).skip(1) {
            let shade = (68 + 22 * i) as u8;
            *color = [shade, shade, shade, 255];
        }
        let headings = install.archive("BILLTEX2.LBX")?;
        let applications = install.archive("APP_PICS.LBX")?;
        let roster = install.archive("FLEET.LBX")?;
        let roster_colors = fonts.decode(9, read_palette)?;
        panels.insert(
            FleetOperations,
            roster.decode(0, |e| decode_sprite(e, &roster_colors))?,
        );
        let summary = install.archive("COLSUM.LBX")?;
        let summary_palette = summary.decode(0, |e| lbx::sprite_palette(e, &colony_palette))?;
        panels.insert(
            ColonySummary,
            summary.decode(0, |e| decode_sprite(e, &summary_palette))?,
        );
        for (panel, index) in [
            (FleetHeader, 52),
            (FleetCells, 54),
            (FleetSelection, 11),
            (FleetStatus, 56),
            (FleetHeaderLarge, 51),
            (FleetCellsLarge, 53),
            (FleetStatusLarge, 55),
            (FleetClose, 72),
            (FleetScroll, 57),
            (System, 73),
            (OrbitSelector, 75),
        ] {
            panels.insert(panel, buffer.decode(index, |e| decode_sprite(e, &palette))?);
        }
        for (panel, name, index, pal) in [
            (Colony, "COLPUPS.LBX", 5, &colony_palette),
            (FreighterQuantity, "MAINPUPS.LBX", 52, &palette),
            (Tax, "MAINPUPS.LBX", 69, &palette),
            (Governor, "COLPUPS.LBX", 22, &colony_palette),
            (Confirmation, "CONFIRM.LBX", 0, &colony_palette),
            (SystemName, "INBOX.LBX", 0, &colony_palette),
            (ColonySky, "COLONY2.LBX", 49, &colony_palette),
            (Construction, "COLBLDG.LBX", 0, &colony_palette),
            (Designer, "DESIGN.LBX", 0, &palette),
            (TurnSummary, "TURNSUM.LBX", 0, &palette),
        ] {
            panels.insert(panel, picture(name, index, pal)?);
        }
        let confirm_colors = install
            .archive("CONFIRM.LBX")?
            .decode(0, |e| lbx::sprite_palette(e, &colony_palette))?;
        let news = install.archive("EVENTS.LBX")?;
        let news_palette = news.decode(0, |e| lbx::sprite_palette(e, &base))?;
        let newsroom = news.decode(1, |e| lbx::animation_frames(e, &news_palette))?;
        let news_pictures = news.sprites(&news_palette, 2..news.archive.entry_count())?;
        let scripts = install.archive("EVENTMSG.LBX")?;
        let news_scripts = (0..148)
            .map(|i| scripts.decode(i, lbx::news_script))
            .collect::<Result<_, _>>()?;
        let news_title = install
            .archive("JIMTEXT.LBX")?
            .decode(29 * 6, lbx::single_label)?;
        let threats = install.archive("ANTARMSG.LBX")?;
        let antaran_threats = (0..8)
            .map(|i| threats.decode(i, lbx::single_label))
            .collect::<Result<_, _>>()?;
        let textbox = install.archive("TEXTBOX.LBX")?;
        let box_palette = textbox.decode(0, |e| lbx::sprite_palette(e, &palette))?;
        let textbox_pressed = textbox.decode(3, |e| lbx::decode_keyframe(e, &box_palette, 1))?;
        let textbox = textbox.sprites(&box_palette, 0..4)?;
        panels.insert(RaidFrame, picture("MAINPUPS.LBX", 83, &palette)?);
        let mut structures = BTreeMap::new();
        let orbitals = [(3, 16), (8, 10), (14, 12), (40, 11), (41, 9)];
        for product in 1..=48 {
            if let Some((_, entry)) = orbitals.iter().find(|(id, _)| *id == product) {
                structures.insert(product, picture("COLONY.LBX", *entry, &colony_palette)?);
                continue;
            }
            let archive = format!("BLDG{}.LBX", (product - 1) / 10);
            let index = (product - 1) % 10 * 36 + 21;
            structures.insert(
                product,
                install
                    .archive(&archive)?
                    .decode(index, |e| decode_sprite(e, &ground_palette))?,
            );
        }

        let combat = install.archive("CMBTSHP.LBX")?;
        let combat_palette = fonts.decode(4, read_palette)?;
        let combat_ui = install.archive("COMBAT.LBX")?;
        let colors = combat_ui.decode(11, |e| lbx::sprite_palette(e, &combat_palette))?;
        let battle_space = [46, 47, 48, 35]
            .into_iter()
            .map(|i| combat_ui.decode(i, |e| decode_sprite(e, &colors)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut ordnance = Vec::new();
        for (file, count) in [("CMBTMISL.LBX", 112), ("CMBTFGTR.LBX", 80)] {
            let archive = install.archive(file)?;
            for n in 0..count {
                ordnance.push(archive.decode(n, |e| lbx::animation_frames(e, &colors))?);
            }
        }
        let mut combat_effects = BTreeMap::new();
        for (key, file, index) in [
            ("shield", "BEAMS.LBX", 67),
            ("reflection", "BEAMS.LBX", 89),
            ("impact", "CMBTSFX.LBX", 3),
            ("stasis_field", "CMBTSFX.LBX", 1),
            ("tractor_beam", "CMBTSFX.LBX", 2),
            ("spatial_compressor", "CMBTSFX.LBX", 6),
            ("tholian_web", "CMBTSFX.LBX", 14),
            ("black_hole_generator", "CMBTSFX.LBX", 43),
            ("blast", "SPHERSFX.LBX", 0),
        ] {
            combat_effects.insert(
                key.to_owned(),
                install
                    .archive(file)?
                    .decode(index, |e| lbx::animation_frames(e, &colors))?,
            );
        }
        for (name, index) in [
            ("bar_background", 44),
            ("bar_gray", 87),
            ("bar_frame", 43),
            ("bar_status", 45),
            ("bar_planet", 88),
            ("bar_monster", 89),
            ("cloak", 49),
        ] {
            combat_effects.insert(
                name.to_string(),
                combat_ui.decode(index, |e| lbx::animation_frames(e, &colors))?,
            );
        }
        // The current-ship cursor paints four independent pictures directly.
        for (name, index) in [("move_small", 32), ("move_medium", 33), ("move_large", 34)] {
            combat_effects.insert(
                name.into(),
                combat_ui.decode(index, |entry| {
                    (0..4)
                        .map(|frame| lbx::decode_keyframe(entry, &colors, frame))
                        .collect()
                })?,
            );
        }
        for (name, file, index) in [
            ("detonation", "SPHERSFX.LBX", 1),
            ("npc_weapon_44", "CMBTSFX.LBX", 52),
            ("hull_death", "CMBTSFX.LBX", 4),
            ("plasma_web", "CMBTSFX.LBX", 14),
            ("web_field", "CMBTSFX.LBX", 36),
            ("stasis_ball", "CMBTSFX.LBX", 53),
            ("withdraw", "CMBTSFX.LBX", 42),
            ("energy_absorber", "CMBTSFX.LBX", 48),
        ] {
            combat_effects.insert(
                name.to_string(),
                install
                    .archive(file)?
                    .decode(index, |e| lbx::animation_frames(e, &colors))?,
            );
        }
        let effects = install.archive("CMBTSFX.LBX")?;
        for (name, entry, palette_entry) in [
            ("gyro_destabilizer", 8, 68),
            ("stellar_converter", 40, 41),
            ("converter_contact", 41, 41),
        ] {
            let palette =
                effects.decode(palette_entry, |bytes| lbx::sprite_palette(bytes, &colors))?;
            combat_effects.insert(
                name.into(),
                effects.decode(entry, |bytes| lbx::animation_frames(bytes, &palette))?,
            );
        }
        for (kind, first) in [
            ("space_dragon", 69),
            ("space_amoeba", 71),
            ("space_hydra", 77),
        ] {
            for (variant, entry) in [("roaming", first), ("stationary", first + 1)] {
                combat_effects.insert(
                    format!("{kind}_{variant}_death"),
                    effects.decode(entry, |bytes| lbx::animation_frames(bytes, &colors))?,
                );
            }
        }
        let fire_points = install.archive("FIREPTS.LBX")?.decode(0, |bytes| {
            if bytes.get(..4) != Some(&[9, 0, 16, 3]) || bytes.len() != 4 + 9 * 784 {
                return Err(DecodeError("invalid combat fire point table"));
            }
            Ok(bytes[4..]
                .as_chunks::<16>()
                .0
                .iter()
                .map(|row| {
                    std::array::from_fn(|i| {
                        std::array::from_fn(|j| {
                            let k = i * 4 + j * 2;
                            i16::from_le_bytes([row[k], row[k + 1]])
                        })
                    })
                })
                .collect())
        })?;
        let battle_panel = combat_ui.decode(0, |e| decode_sprite(e, &colors))?;
        let battle_options = combat_ui.decode(9, |e| decode_sprite(e, &colors))?;
        let battle_light = combat_ui.decode(2, |e| {
            Ok([
                lbx::decode_keyframe(e, &colors, 0)?,
                lbx::decode_keyframe(e, &colors, 1)?,
            ])
        })?;
        let battle_detail = combat_ui.decode(5, |e| decode_sprite(e, &colors))?;
        let mut battle_keys = Vec::new();
        for entry in [7, 8, 50, 1, 51, 53, 52, 54, 10] {
            battle_keys.extend(keys(&combat_ui, entry..=entry, &colors)?);
        }
        let mut combat_hulls = Vec::new();
        // Each installed color group ends with the hull paint ramp.
        for group in 0..8 {
            let mut palette =
                combat.decode(45 * group + 44, |e| lbx::sprite_palette(e, &combat_palette))?;
            palette.copy_within(32..64, 96);
            for hull in 0..44 {
                let entry = group * 45 + hull;
                combat_hulls.push(combat.decode(entry, |e| lbx::combat_frames(e, &palette))?);
            }
        }
        let planets = install.archive("CMBTPLNT.LBX")?;
        let mut combat_planets = Vec::new();
        for climate in 0..10 {
            let first = 6 * climate;
            let colors = planets.decode(first + 5, |e| lbx::sprite_palette(e, &base))?;
            combat_planets.extend(planets.sprites(&colors, first..first + 5)?);
        }
        let occupation = install.archive("MAINPUPS.LBX")?;
        let occupation_panel = occupation.decode(78, |e| decode_sprite(e, &base))?;
        let mut occupation_keys = BTreeMap::new();
        for range in [53..=55, 60..=60, 79..=80, 82..=82] {
            occupation_keys.extend(range.clone().zip(keys(&occupation, range, &base)?));
        }
        let ground = install.archive("COLGCBT.LBX")?;
        let ground_panel = ground.decode(21, |e| decode_sprite(e, &colony_palette))?;
        let mut uniform = [[0; 4]; 256];
        for i in (192..200).chain(232..236) {
            let shade = ground_palette[i][..3].iter().copied().max().unwrap_or(0);
            uniform[i] = [shade, shade, shade, 255];
        }
        let ground_troops = [0, 5, 10, 15]
            .into_iter()
            .map(|i| {
                ground.decode(i, |e| {
                    Ok((
                        decode_sprite(e, &ground_palette)?,
                        decode_sprite(e, &uniform)?,
                    ))
                })
            })
            .collect::<Result<_, _>>()?;
        let glass = fonts.decode(0, |entry| lbx::ground_palette(entry, &base))?;
        let bomb_effects = [61, 73]
            .into_iter()
            .map(|i| occupation.decode(i, |e| lbx::animation_frames(e, &glass)))
            .collect::<Result<_, _>>()?;
        let planet_palette = planets.decode(62, |e| lbx::sprite_palette(e, &combat_palette))?;
        let antares_planet = planets.decode(60, |e| decode_sprite(e, &planet_palette))?;
        let council = install.archive("COUNCIL.LBX")?;
        let council_palette = council.decode(0, |e| lbx::sprite_palette(e, &base))?;
        let council_delegates = council.sprites(&council_palette, 80..184)?;
        let council_room = council.decode(1, |e| lbx::animation_frames(e, &council_palette))?;
        let council_script = install.archive("JIMTEXT.LBX")?;
        let council_messages = (15..=28)
            .map(|i| {
                council_script.decode(i * 6, |e| {
                    Ok(lbx::message_record(e)?
                        .iter()
                        .copied()
                        .map(char::from)
                        .collect())
                })
            })
            .collect::<Result<_, _>>()?;
        let tribute = install.archive("COUNCMSG.LBX")?;
        let council_tributes = (0..14)
            .map(|i| tribute.decode(i, lbx::single_label))
            .collect::<Result<_, _>>()?;
        let scores = install.archive("SCORE.LBX")?;
        let score_palette = scores.decode(0, |e| lbx::sprite_palette(e, &base))?;
        panels.insert(Score, scores.decode(0, |e| decode_sprite(e, &base))?);
        panels.insert(Hall, scores.decode(15, |e| decode_sprite(e, &base))?);
        let score_portraits = scores.sprites(&score_palette, 1..15)?;
        let captive_icons = install
            .archive("RACEICON.LBX")?
            .sprites(&colony_palette, (0..13).map(|r| r * 13 + 12))?;
        let room = install.archive("ANTAROOM.LBX")?;
        let room_palette = room.decode(0, |e| lbx::sprite_palette(e, &combat_palette))?;
        let antaran_room = room.decode(1, |e| lbx::animation_frames(e, &room_palette))?;
        let monsters = install.archive("MONSTER.LBX")?;
        let mut monster_hulls = BTreeMap::new();
        for (entry, paint) in [
            (0, 13),
            (1, 13),
            (2, 13),
            (3, 13),
            (4, 13),
            (5, 13),
            (7, 14),
            (8, 15),
            (9, 16),
            (10, 17),
            (11, 18),
            (12, 19),
            (20, 15),
            (21, 16),
            (22, 17),
            (23, 18),
            (24, 19),
        ] {
            let palette = monsters.decode(paint, |e| lbx::sprite_palette(e, &combat_palette))?;
            let frames = monsters.decode(entry, |e| lbx::combat_frames(e, &palette))?;
            monster_hulls.insert(entry, frames);
        }
        let officers = install.archive("OFFICER.LBX")?;
        let officer_palette = officers.decode(0, |e| lbx::sprite_palette(e, &palette))?;
        for (entry, panel) in [(0, Personnel), (1, CaptainGrid), (2, AdministratorSystem)] {
            panels.insert(
                panel,
                officers.decode(entry, |e| decode_sprite(e, &officer_palette))?,
            );
        }
        panels.insert(OfficerOffer, picture("MAINPUPS.LBX", 48, &palette)?);
        let races = install.archive("RACES.LBX")?;
        let colors = races.decode(0, |e| lbx::sprite_palette(e, &palette))?;
        panels.insert(Relations, races.decode(0, |e| decode_sprite(e, &colors))?);
        panels.insert(RaceReport, picture("RACERPRT.LBX", 0, &palette)?);
        let mut relations_keys = keys(&races, 6..=30, &colors)?;
        relations_keys.extend(keys(&races, 60..=60, &colors)?);
        let relations_pictures = [2, 3]
            .into_iter()
            .chain(31..59)
            .map(|i| Ok((i, races.decode(i, |e| decode_sprite(e, &colors))?)))
            .collect::<Result<_, AssetError>>()?;
        let court = install.archive("DIPLOMAT.LBX")?;
        let ambassadors = (0..13)
            .map(|race| {
                let colors = court.decode(race, |e| lbx::sprite_palette(e, &base))?;
                court.decode(13 + 2 * race, |e| lbx::animation_still(e, &colors))
            })
            .collect::<Result<_, _>>()?;
        let statements = install.archive("DIPLOMSE.LBX")?;
        let labels = install.archive("JIMTEXT.LBX")?;
        let counteroffer_labels = [69, 70, 74, 75].map(|i| labels.decode(i * 6, lbx::single_label));
        let [agree, refuse, first_prompt, second_prompt] = counteroffer_labels;
        let treaty_labels = [246, 252, 258, 264, 270, 306, 312]
            .into_iter()
            .map(|entry| {
                labels
                    .decode(entry, lbx::read_names)
                    .map(|mut names| names.remove(0))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            surface: std::sync::Arc::new(SurfaceLibrary::load(&install, &fonts, &colony_palette)?),
            banner_faces,
            race_buttons,
            custom_keys,
            trait_labels: install.archive("RACESTUF.LBX")?.decode(0, |data| {
                let labels: Vec<_> = data
                    .split(|&b| b == 0)
                    .take(64)
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect();
                if labels.len() != 64 {
                    return Err(DecodeError("incomplete race option labels"));
                }
                Ok(labels)
            })?,
            credits: install.archive("CREDITS.LBX")?.decode(0, lbx::credits)?,
            report_keys: keys(&install.archive("TURNSUM.LBX")?, 1..=3, &palette)?,
            session_keys,
            title_faces,
            setup_icons,
            setup_keys,
            race_portraits: install.archive("RACESEL.LBX")?.sprites(
                &install
                    .archive("RACEOPT.LBX")?
                    .decode(0, |e| lbx::sprite_palette(e, &base))?,
                15..28,
            )?,
            officer_keys: keys(&officers, 3..=13, &officer_palette)?,
            offer_keys: keys(&install.archive("MAINPUPS.LBX")?, 49..=50, &palette)?,
            skill_icons: officers.sprites(&officer_palette, 88..115)?,
            officer_names: install
                .archive("HERODATA.LBX")?
                .decode(0, lbx::officer_names)?,
            colony_officers: install
                .archive("OFFICER.LBX")?
                .sprites(&colony_palette, 210..277)?,
            officer_portraits: install.archive("OFFICER.LBX")?.sprites(&base, 21..88)?,
            officer_labels: install.archive("ESTRINGS.LBX")?.decode(0, |entry| {
                let bank = lbx::indexed_labels(entry)?;
                if bank.len() < 674 {
                    return Err(DecodeError("missing reference category labels"));
                }
                Ok(bank)
            })?,
            relations_keys,
            relations_pictures,
            ambassadors,
            greetings: (1..=6)
                .chain(126..=138)
                .chain([156, 158, 160, 161, 162, 163, 164, 170])
                .map(|i| Ok((i, statements.decode(i, lbx::audience_greeting)?)))
                .collect::<Result<_, AssetError>>()?,
            command_labels: install.archive("RSTRING0.LBX")?.decode(0, |entry| {
                let bank = lbx::indexed_labels(entry)?;
                Ok(bank
                    .get(42..60)
                    .ok_or(DecodeError("missing command summary labels"))?
                    .to_vec())
            })?,
            ruler_prompt: install
                .archive("KENTEXT1.LBX")?
                .decode(156, lbx::single_label)?,
            ruler_names: install
                .archive("RACENAME.LBX")?
                .decode(0, lbx::read_names)?,
            system_labels: install.archive("HESTRNGS.LBX")?.decode(0, |entry| {
                let labels = lbx::indexed_labels(entry)?;
                if labels.len() <= 363 {
                    return Err(DecodeError("missing system descriptions"));
                }
                Ok(labels)
            })?,
            economy_labels: install.archive("RSTRING0.LBX")?.decode(0, |entry| {
                let labels = lbx::indexed_labels(entry)?;
                if labels.len() <= 136 {
                    return Err(DecodeError("missing report labels"));
                }
                Ok(labels)
            })?,
            combat_labels: (108..=138)
                .step_by(6)
                .map(|i| {
                    install
                        .archive("KENTEXT1.LBX")?
                        .decode(i, lbx::single_label)
                })
                .collect::<Result<_, _>>()?,
            trait_names: install.archive("RACESTUF.LBX")?.decode(8, |e| {
                let labels = e
                    .split(|&b| b == 0)
                    .take(32)
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect::<Vec<_>>();
                if labels.len() != 32 || labels.iter().any(String::is_empty) {
                    return Err(DecodeError("missing race traits"));
                }
                Ok(labels)
            })?,
            trait_conjunction: install
                .archive("KENTEXT1.LBX")?
                .decode(144, lbx::single_label)?,
            relations_labels: (33..50)
                .map(|i| {
                    install
                        .archive("BILLTEXT.LBX")?
                        .decode(i * 6, lbx::single_label)
                })
                .collect::<Result<_, _>>()?,
            site_labels: [2, 3, 7]
                .into_iter()
                .map(|i| {
                    install
                        .archive("MAINTEXT.LBX")?
                        .decode(i, lbx::single_label)
                })
                .collect::<Result<_, _>>()?,
            freight_labels: install.archive("HESTRNGS.LBX")?.decode(0, |entry| {
                let bank = lbx::indexed_labels(entry)?;
                [223, 237, 238, 239, 240, 241]
                    .iter()
                    .map(|&i| {
                        bank.get(i)
                            .cloned()
                            .ok_or(DecodeError("missing freighter labels"))
                    })
                    .collect()
            })?,
            treaty_labels,
            counteroffer_labels: [agree?, refuse?, first_prompt?, second_prompt?],
            battle_options,
            battle_light,
            occupation_panel,
            occupation_keys,
            combat_planets,
            ground_panel,
            ground_troops,
            bomb_effects,
            battle_panel,
            battle_space,
            battle_detail,
            battle_keys,
            ordnance,
            combat_effects,
            fire_points,
            combat_hulls,
            council_room,
            council_messages,
            council_tributes,
            score_portraits,
            captive_icons,
            council_delegates,
            newsroom,
            news_scripts,
            news_title,
            antaran_threats,
            news_pictures,
            textbox,
            textbox_pressed,
            antaran_room,
            antares_planet,
            monster_hulls,
            hull_images: [0, 8, 16, 24, 32, 43, 45, 46, 47]
                .into_iter()
                .map(|i| fleet_hulls[&(4, 4)][i].clone())
                .collect(),
            fleet_hulls,
            design_keys,
            station_panels,
            refit_keys,
            research_keys,
            discovery_caption: install
                .archive("BILLTEXT.LBX")?
                .decode(6, lbx::news_script)?,
            science_machine: install.archive("SCIENCE.LBX")?.decode(2, |e| {
                science_sequence(e, &science_colors, ScienceLayer::Projector)
            })?,
            science_cover: install.archive("SCIENCE.LBX")?.decode(1, |e| {
                science_sequence(e, &science_colors, ScienceLayer::Projector)
            })?,
            scientists,
            technology_names: install
                .archive("TECHNAME.LBX")?
                .decode(0, lbx::technology_names)?,
            home_names: names.decode(0, lbx::read_names)?,
            system_names: names.decode(1, lbx::read_names)?,
            panels,
            structures,
            // These slots in the ground-building archives contain residential scenery.
            housing: [3, 14, 40, 41]
                .into_iter()
                .map(|product| {
                    let archive = format!("BLDG{}.LBX", (product - 1) / 10);
                    install
                        .archive(&archive)?
                        .decode((product - 1) % 10 * 36 + 21, |e| {
                            decode_sprite(e, &ground_palette)
                        })
                })
                .collect::<Result<_, _>>()?,
            help_titles: help.decode(0, lbx::help_titles)?,
            reference_index: (1..=15)
                .map(|i| help.decode(i, |e| lbx::reference_index(e, help_topics.len())))
                .collect::<Result<_, _>>()?,
            review_headings: (0..26)
                .map(|i| {
                    headings.decode(i * 6, |e| {
                        lbx::read_names(e)?
                            .into_iter()
                            .next()
                            .ok_or(DecodeError("empty review heading"))
                    })
                })
                .collect::<Result<_, _>>()?,
            review_pictures: applications
                .sprites(&info_colors, 0..applications.archive.entry_count())?,
            help_topics,
            info_chart: info.sprites(&chart_ink, 22..26)?,
            info_keys,
            garrison_icons: install.archive("RACEICON.LBX")?.sprites(
                &colony_palette,
                (0..13).flat_map(|race| (7..=10).map(move |i| race * 13 + i)),
            )?,
            help_frame: {
                let textbox = install.archive("TEXTBOX.LBX")?;
                let pal = textbox.decode(0, |e| lbx::sprite_palette(e, &colony_palette))?;
                textbox.sprites(&pal, 0..4)?
            },
            colony_icons: install
                .archive("COLONY2.LBX")?
                .sprites(&colony_palette, 0..27)?,
            planet_keys: keys(&prospects, 1..=14, &planet_colors)?,
            order_markers: prospects.sprites(&planet_colors, 76..84)?,
            prospect_bodies: prospects.sprites(&planet_colors, 26..76)?,
            roster_keys: keys(&roster, 2..=12, &roster_colors)?,
            roster_marks: roster.sprites(&roster_colors, 13..19)?,
            summary_keys: keys(&summary, 1..=20, &summary_palette)?,
            yard_keys: keys(&install.archive("COLBLDG.LBX")?, 1..=6, &colony_palette)?,
            name_key: keys(&install.archive("INBOX.LBX")?, 1..=1, &colony_palette)?.remove(0),
            surface_keys: [1, 2, 4, 21]
                .into_iter()
                .map(|i| {
                    install.archive("COLPUPS.LBX")?.decode(i, |e| {
                        Ok([
                            lbx::decode_keyframe(e, &colony_palette, 0)?,
                            lbx::decode_keyframe(e, &colony_palette, 1)?,
                        ])
                    })
                })
                .collect::<Result<_, AssetError>>()?,
            freighter_keys: keys(&install.archive("MAINPUPS.LBX")?, 74..=77, &palette)?,
            tax_keys: keys(&install.archive("MAINPUPS.LBX")?, 62..=68, &palette)?,
            answer_keys: keys(&install.archive("CONFIRM.LBX")?, 1..=2, &confirm_colors)?,
            workers: install.archive("RACEICON.LBX")?.sprites(
                &colony_palette,
                (0..13)
                    .flat_map(|race| [1, 3, 5].map(|job| race * 13 + job))
                    .chain([169, 170])
                    .chain((0..13).map(|race| race * 13 + 11)),
            )?,
            console,
            fonts: lettering,
            lettering_palettes: LetteringPalettes {
                galaxy: palette,
                research_manual: base,
                research_mandatory: research_colors,
                news: news_palette,
            },
            cursor,
            rings: buffer.sprites(&palette, 77..82)?,
            belts: (0..5)
                .map(|i| buffer.decode(91, |e| lbx::decode_keyframe(e, &palette, i)))
                .collect::<Result<_, _>>()?,
            system_flags: buffer.sprites(&palette, 35..51)?,
            fleet_keys: (58..=72).zip(keys(&buffer, 58..=72, &palette)?).collect(),
            system_close: [
                buffer.decode(82, |e| decode_sprite(e, &palette))?,
                buffer.decode(82, |e| lbx::decode_keyframe(e, &palette, 1))?,
            ],
            gas_giant: buffer.decode(142, |e| decode_sprite(e, &palette))?,
            console_keys,
            game_menu,
            volume_bar: game.decode(7, |e| decode_sprite(e, &palette))?,
            game_keys,
            // The main map uses a bank of six sizes per spectral class.
            stars: buffer.sprites(&palette, 148..188)?,
            colony_planets: install
                .archive("COLSYSDI.LBX")?
                .sprites(&colony_palette, (11..61).chain([62, 63]))?,
            orbital_planets: buffer.sprites(&palette, 92..142)?,
            fleet_markers: buffer.sprites(&palette, 205..265)?,
            suns: buffer.sprites(&palette, 83..89)?,
            planets: install
                .archive("PLANETS.LBX")?
                .sprites(&colony_palette, 0..30)?,
            ships: ships.sprites(&ship_palette, [200, 245, 201, 206, 248].into_iter())?,
            backgrounds: starbg.sprites(&palette, 0..3)?,
            nebula_masks: (9..54)
                .step_by(4)
                .map(|i| starbg.decode(i, lbx::nebula_mask))
                .collect::<Result<_, _>>()?,
            nebulae: starbg.sprites(&palette, 6..54)?,
            data_dir: install.dir,
        })
    }
    /// The opening title pan is a non-stencil delta animation over a retained page.
    pub fn title_pan(dir: &Path) -> Result<Vec<RgbaImage>, AssetError> {
        let install = Installation::open(dir)?;
        let base = install.archive("FONTS.LBX")?.decode(1, read_palette)?;
        let menu = install.archive("MAINMENU.LBX")?;
        let palette = menu.decode(1, |entry| lbx::sprite_palette(entry, &base))?;
        menu.decode(0, |entry| {
            let frame = lbx::decode_sprite(entry, &palette)?;
            if (frame.width, frame.height) != (640, 480) || entry[6] != 50 {
                return Err(DecodeError("invalid title pan dimensions or frame count"));
            }
            lbx::expand_frames(entry, &palette, frame)
        })
    }

    /// Landing frames are independent overlays, each with its own transparent margins.
    pub fn landing_frames(dir: &Path, terrain: usize) -> Result<Vec<(u32, RgbaImage)>, AssetError> {
        let install = Installation::open(dir)?;
        let fonts = install.archive("FONTS.LBX")?;
        let base = fonts.decode(2, read_palette)?;
        let colors = install
            .archive("PLANETS.LBX")?
            .decode(terrain, |e| lbx::sprite_palette(e, &base))?;
        let colors = fonts.decode(0, |e| lbx::ground_palette(e, &colors))?;
        install.archive("COLONY.LBX")?.decode(6, |e| {
            (0..73)
                .map(|index| {
                    let mut img = lbx::decode_keyframe(e, &colors, index)?;
                    let stride = img.width as usize * 4;
                    let visible = |row: &[u8]| row.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
                    let top = img
                        .pixels
                        .chunks_exact(stride)
                        .position(visible)
                        .unwrap_or(0);
                    let bottom = img
                        .pixels
                        .chunks_exact(stride)
                        .rposition(visible)
                        .unwrap_or(top);
                    img.pixels = img.pixels[top * stride..(bottom + 1) * stride].to_vec();
                    img.height = (bottom + 1 - top) as u32;
                    Ok((top as u32, img))
                })
                .collect()
        })
    }
    /// Expand just the current speaker. A victory speech can occupy ten full-screen frames.
    pub fn ambassador_frames(dir: &Path, race: usize) -> Result<Vec<RgbaImage>, AssetError> {
        let install = Installation::open(dir)?;
        let base = install.archive("FONTS.LBX")?.decode(1, read_palette)?;
        let court = install.archive("DIPLOMAT.LBX")?;
        let colors = court.decode(race, |e| lbx::sprite_palette(e, &base))?;
        court.decode(14 + 2 * race, |e| lbx::animation_frames(e, &colors))
    }
    pub fn council_speaker(dir: &Path, entry: usize) -> Result<Vec<RgbaImage>, AssetError> {
        let install = Installation::open(dir)?;
        let base = install.archive("FONTS.LBX")?.decode(1, read_palette)?;
        let council = install.archive("COUNCIL.LBX")?;
        let palette = council.decode(0, |e| lbx::sprite_palette(e, &base))?;
        council.decode(entry, |e| lbx::animation_frames(e, &palette))
    }
    /// Recolor the builder’s tactical silhouette for the empire flying a captured ship.
    pub fn captured_hull(
        data: &Path,
        builder: usize,
        owner: usize,
        picture: usize,
    ) -> Result<Vec<RgbaImage>, AssetError> {
        let install = Installation::open(data)?;
        let hulls = install.archive("CMBTSHP.LBX")?;
        let base = install.archive("FONTS.LBX")?.decode(4, read_palette)?;
        let mut palette = hulls.decode(owner * 45 + 44, |e| lbx::sprite_palette(e, &base))?;
        palette.copy_within(32..64, 96);
        hulls.decode(builder * 45 + picture, |e| lbx::combat_frames(e, &palette))
    }

    /// Expand only the active race or application while its discovery is on screen.
    pub fn discovery_portrait(
        dir: &Path,
        race: usize,
    ) -> Result<ScienceSequence<RgbaImage>, AssetError> {
        Self::read_discovery_sequence(
            &Installation::open(dir)?,
            &format!("SR_R{race:X}_SC.LBX"),
            ScienceLayer::Scientist,
        )
    }
    pub fn discovery_film(
        dir: &Path,
        application: u16,
    ) -> Result<Option<ScienceSequence<RgbaImage>>, AssetError> {
        let name = format!("TANM_{application:03}.LBX");
        let install = Installation::open(dir)?;
        if !install.files.contains_key(&name) {
            return Ok(None);
        }
        Self::read_discovery_sequence(&install, &name, ScienceLayer::Application).map(Some)
    }
    fn read_discovery_sequence(
        install: &Installation,
        name: &str,
        layer: ScienceLayer,
    ) -> Result<ScienceSequence<RgbaImage>, AssetError> {
        let base = install.archive("FONTS.LBX")?.decode(1, read_palette)?;
        let palette = install
            .archive("SCIENCE.LBX")?
            .decode(0, |e| lbx::sprite_palette(e, &base))?;
        install
            .archive(name)?
            .decode(0, |e| science_sequence(e, &palette, layer))
    }
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
    pub fn galaxy_star(&self, class_idx: usize) -> &RgbaImage {
        &self.galaxy_star_frames(class_idx)[0]
    }
    pub fn galaxy_star_frames(&self, class: usize) -> &[RgbaImage] {
        let start = class.min(6) * 6;
        &self.stars[start..(start + 6).min(self.stars.len())]
    }
    pub fn system_sun(&self, class_idx: usize) -> &RgbaImage {
        &self.suns[class_idx % 6]
    }
    pub fn planet_thumb(&self, climate_idx: usize, variant: usize) -> &RgbaImage {
        &self.planets[(climate_idx % 10) * 3 + variant % 3]
    }
    pub fn orbital_planet(&self, climate: usize, size: usize) -> &RgbaImage {
        &self.orbital_planets[(climate % 10) * 5 + size % 5]
    }
    pub fn fleet_markers(&self) -> &[RgbaImage] {
        &self.fleet_markers
    }
    pub fn galaxy_console(&self) -> &RgbaImage {
        &self.console
    }
    pub fn ship_icon(&self, kind: ShipIconKind) -> &RgbaImage {
        &self.ships[kind as usize]
    }
    pub fn starfield_layers(&self) -> &[RgbaImage] {
        &self.backgrounds
    }
    pub fn nebula(&self, kind: usize, zoom: usize) -> &RgbaImage {
        &self.nebulae[(kind % 12) * 4 + zoom % 4]
    }
}
#[cfg(test)]
mod tests;
