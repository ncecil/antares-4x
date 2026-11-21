//! Read-only Master of Orion II LBX asset loader with clean procedural fallbacks.

/// Decoded RGBA8 image buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    #[must_use]
    pub fn filled(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&rgba);
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

mod lbx;
mod procedural;
pub use lbx::{DecodeError, LbxArchive, Palette, decode_sprite, read_palette};

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetSource {
    Lbx(PathBuf),
    ProceduralFallback,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipIconKind {
    Scout,
    Colony,
    Frigate,
    Destroyer,
}
impl ShipIconKind {
    pub const ALL: [Self; 4] = [Self::Scout, Self::Colony, Self::Frigate, Self::Destroyer];
}

struct Installation {
    dir: PathBuf,
    files: BTreeMap<String, PathBuf>,
    palette: Palette,
}
impl Installation {
    fn open(dir: &Path) -> Option<Self> {
        let files: BTreeMap<_, _> = fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|f| {
                (
                    f.file_name().to_string_lossy().to_ascii_uppercase(),
                    f.path(),
                )
            })
            .collect();
        let fonts = LbxArchive::parse(fs::read(files.get("FONTS.LBX")?).ok()?).ok()?;
        let palette = read_palette(fonts.entry(1).ok()?).ok()?;
        Some(Self {
            dir: dir.to_owned(),
            files,
            palette,
        })
    }
    fn discover(explicit: Option<&Path>) -> Option<Self> {
        let home = env::var_os("HOME").map(PathBuf::from);
        explicit
            .map(Path::to_owned)
            .into_iter()
            .chain(env::var_os("ANTARES_DATA_DIR").map(PathBuf::from))
            .chain(home.iter().flat_map(|h| {
                [".local/share/Steam", ".steam/steam"].map(|prefix| {
                    h.join(prefix)
                        .join("steamapps/common/Master of Orion 2/data")
                })
            }))
            .find_map(|dir| Self::open(&dir).or_else(|| Self::open(&dir.join("data"))))
    }
    fn archive(&self, name: &str) -> Option<LbxArchive> {
        LbxArchive::parse(fs::read(self.files.get(name)?).ok()?).ok()
    }
}

pub struct AssetAtlas {
    source: AssetSource,
    stars: Vec<RgbaImage>,
    suns: Vec<RgbaImage>,
    planets: Vec<RgbaImage>,
    ships: Vec<RgbaImage>,
    orbital_planets: Vec<RgbaImage>,
    fleet_markers: Vec<Option<RgbaImage>>,
    console: Option<RgbaImage>,
    backgrounds: Vec<RgbaImage>,
    nebulae: Vec<RgbaImage>,
}
impl AssetAtlas {
    pub fn load(explicit_dir: Option<&Path>, procedural_only: bool) -> Self {
        let install = if procedural_only {
            None
        } else {
            Installation::discover(explicit_dir)
        };
        Self::from_install(install)
    }
    fn from_install(install: Option<Installation>) -> Self {
        let load_group =
            |name: &str, first: usize, count: usize, fallback: &dyn Fn(usize) -> RgbaImage| {
                let archive = install.as_ref().and_then(|i| i.archive(name));
                (0..count)
                    .map(|i| {
                        archive
                            .as_ref()
                            .zip(install.as_ref())
                            .and_then(|(a, inst)| {
                                decode_sprite(a.entry(first + i).ok()?, &inst.palette).ok()
                            })
                            .unwrap_or_else(|| fallback(i))
                    })
                    .collect()
            };
        let buffer = install.as_ref().and_then(|i| i.archive("BUFFER0.LBX"));
        let strategic_sprite = |index| {
            let (archive, inst) = buffer.as_ref().zip(install.as_ref())?;
            decode_sprite(archive.entry(index).ok()?, &inst.palette).ok()
        };
        Self {
            // The main map uses a bank of six sizes per spectral class.
            stars: (0..6)
                .map(|class| {
                    strategic_sprite(148 + 6 * class).unwrap_or_else(|| procedural::star(class, 32))
                })
                .collect(),
            orbital_planets: (0..50)
                .map(|i| {
                    strategic_sprite(92 + i).unwrap_or_else(|| procedural::planet(i / 5, i % 5))
                })
                .collect(),
            fleet_markers: (0..8)
                .map(|color| strategic_sprite(208 + 4 * color))
                .collect(),
            console: strategic_sprite(0).filter(|i| (i.width, i.height) == (640, 480)),
            suns: load_group("BUFFER0.LBX", 83, 6, &|i| procedural::star(i, 64)),
            planets: load_group("PLANETS.LBX", 0, 30, &|i| procedural::planet(i / 3, i % 3)),
            ships: load_group("SHIPS.LBX", 0, 4, &|i| {
                procedural::ship(ShipIconKind::ALL[i])
            }),
            backgrounds: load_group("STARBG.LBX", 0, 3, &procedural::backdrop),
            nebulae: load_group("STARBG.LBX", 6, 48, &procedural::nebula),
            source: install.map_or(AssetSource::ProceduralFallback, |i| AssetSource::Lbx(i.dir)),
        }
    }
    pub fn source(&self) -> &AssetSource {
        &self.source
    }
    pub fn galaxy_star(&self, class_idx: usize) -> &RgbaImage {
        &self.stars[class_idx % 6]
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
    pub fn fleet_marker(&self, color: usize) -> Option<&RgbaImage> {
        self.fleet_markers.get(color)?.as_ref()
    }
    pub fn galaxy_console(&self) -> Option<&RgbaImage> {
        self.console.as_ref()
    }
    pub fn ship_icon(&self, kind: ShipIconKind) -> &RgbaImage {
        &self.ships[kind as usize]
    }
    pub fn starfield_backdrop(&self) -> Option<&RgbaImage> {
        self.backgrounds.first()
    }
    pub fn starfield_layer(&self, layer: usize) -> Option<&RgbaImage> {
        self.backgrounds.get(layer)
    }
    pub fn nebula(&self, kind: usize, zoom: usize) -> &RgbaImage {
        &self.nebulae[(kind % 12) * 4 + zoom % 4]
    }
}
#[cfg(test)]
mod tests;
