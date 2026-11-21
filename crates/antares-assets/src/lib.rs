//! Read-only Master of Orion II LBX asset loader.

/// Decoded RGBA8 image buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

mod lbx;
pub use lbx::{DecodeError, LbxArchive, Palette, decode_sprite, read_palette};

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
}
impl ShipIconKind {
    pub const ALL: [Self; 4] = [Self::Scout, Self::Colony, Self::Frigate, Self::Destroyer];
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
    fn open(path: &Path) -> Result<Self, AssetError> {
        let dir = if path.join("data").is_dir() {
            path.join("data")
        } else {
            path.to_owned()
        };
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
        for prefix in [".local/share/Steam", ".steam/steam"] {
            let dir = Path::new(&home)
                .join(prefix)
                .join("steamapps/common/Master of Orion 2/data");
            if dir.is_dir() {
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
        let archive = LbxArchive::parse(bytes).map_err(|source| AssetError::Archive {
            path: path.clone(),
            source,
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

pub struct AssetAtlas {
    data_dir: PathBuf,
    stars: Vec<RgbaImage>,
    suns: Vec<RgbaImage>,
    planets: Vec<RgbaImage>,
    ships: Vec<RgbaImage>,
    orbital_planets: Vec<RgbaImage>,
    fleet_markers: Vec<RgbaImage>,
    console: RgbaImage,
    backgrounds: Vec<RgbaImage>,
    nebulae: Vec<RgbaImage>,
}
impl AssetAtlas {
    pub fn load(explicit_dir: Option<&Path>) -> Result<Self, AssetError> {
        let install = Installation::discover(explicit_dir)?;
        let palette = install.archive("FONTS.LBX")?.decode(1, read_palette)?;
        let buffer = install.archive("BUFFER0.LBX")?;
        let console = buffer.decode(0, |entry| decode_sprite(entry, &palette))?;
        if (console.width, console.height) != (640, 480) {
            return Err(AssetError::ConsoleSize(buffer.path));
        }
        let starbg = install.archive("STARBG.LBX")?;
        Ok(Self {
            console,
            // The main map uses a bank of six sizes per spectral class.
            stars: buffer.sprites(&palette, (148..184).step_by(6))?,
            orbital_planets: buffer.sprites(&palette, 92..142)?,
            fleet_markers: buffer.sprites(&palette, (208..240).step_by(4))?,
            suns: buffer.sprites(&palette, 83..89)?,
            planets: install.archive("PLANETS.LBX")?.sprites(&palette, 0..30)?,
            ships: install.archive("SHIPS.LBX")?.sprites(&palette, 0..4)?,
            backgrounds: starbg.sprites(&palette, 0..3)?,
            nebulae: starbg.sprites(&palette, 6..54)?,
            data_dir: install.dir,
        })
    }
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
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
