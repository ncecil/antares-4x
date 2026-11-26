//! Ordered content overlays. A catalog row replaces the entire earlier row with that ID.
use crate::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackId {
    pub id: String,
    pub version: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSet {
    pub schema: u32,
    pub order: Vec<PackId>,
    pub fingerprint: String,
}
impl std::fmt::Display for PackSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, p) in self.order.iter().enumerate() {
            if i > 0 {
                write!(f, " / ")?;
            }
            write!(f, "{}@{}", p.id, p.version)?;
        }
        write!(f, " [{}]", self.fingerprint)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    id: String,
    version: String,
    #[serde(default)]
    portraits: BTreeMap<String, PathBuf>,
}

const FILES: [&str; 13] = [
    "galaxy",
    "buildings",
    "civilization",
    "encounters",
    "equipment",
    "events",
    "fields",
    "hulls",
    "officers",
    "projects",
    "races",
    "techs",
    "worlds",
];
type Documents = BTreeMap<String, toml::Value>;
type Sources = BTreeMap<(String, String), String>;
fn invalid(s: impl Into<String>) -> ContentError {
    ContentError::Invalid(s.into())
}
fn document(path: &Path) -> Result<toml::Value, ContentError> {
    let source = fs::read_to_string(path).map_err(|source| ContentError::Read {
        file: path.display().to_string(),
        source,
    })?;
    toml::from_str(&source).map_err(|source| ContentError::Toml {
        file: path.display().to_string(),
        source,
    })
}
fn with_source(error: ContentError, sources: &Sources) -> ContentError {
    let msg = error.to_string();
    // Match a complete identifier; building and application IDs can be identical.
    let tokens = msg
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .collect::<Vec<_>>();
    let row = sources
        .iter()
        .filter(|((_, key), _)| tokens.contains(&key.as_str()))
        .max_by_key(|((file, key), _)| (msg.contains(file), msg.find(key).map(|n| usize::MAX - n)));
    if let Some(((_, id), src)) = row {
        invalid(format!("{src} record {id}: {msg}"))
    } else {
        error
    }
}
fn merge_rows(
    base: &mut Vec<toml::Value>,
    rows: &[toml::Value],
    file: &str,
    key: &str,
    src: &str,
    sources: &mut Sources,
) -> Result<(), ContentError> {
    let mut seen = BTreeSet::new();
    for row in rows {
        let id = row
            .get("id")
            .and_then(toml::Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| invalid(format!("{src}: {key} record needs a string id")))?;
        if !seen.insert(id) {
            return Err(invalid(format!("{src}: duplicate {key} record {id}")));
        }
        let old = base.iter_mut().find(|r| r.get("id") == row.get("id"));
        let index = match key {
            "fields" => Some("original"),
            "techs" => Some("application"),
            "buildings" => Some("original_product"),
            "races" => Some("original_index"),
            _ => None,
        };
        if let Some(k) = index
            && row.get(k).is_some()
            && row.get(k) != old.as_ref().and_then(|r| r.get(k))
        {
            return Err(invalid(format!(
                "{src} record {id}: {k} belongs to the installed vanilla ID; omit it for new content"
            )));
        }
        // Attribute structural errors to the row before deserializing the merged catalog.
        macro_rules! check {
            ($ty:ty) => {
                row.clone().try_into::<$ty>().map(|_| ())
            };
        }
        let parsed = match key {
            "races" => check!(Race),
            "fields" => check!(ResearchField),
            "techs" => check!(Tech),
            "sizes" => check!(GalaxyPreset),
            "hulls" => check!(Hull),
            "buildings" => check!(Building),
            "projects" => check!(Project),
            _ => Ok(()),
        };
        parsed.map_err(|e| invalid(format!("{src} record {id}: {e}")))?;
        if let Some(old) = old {
            *old = row.clone();
        } else {
            base.push(row.clone());
        }
        sources.insert((file.to_owned(), id.to_owned()), src.to_owned());
    }
    Ok(())
}

fn fingerprint(docs: &Documents) -> Result<String, ContentError> {
    let mut digest = Sha256::new();
    digest.update(b"antares/rules/v1\0");
    for (file, doc) in docs {
        digest.update(file.as_bytes());
        digest.update([0]);
        digest.update(serde_json::to_vec(doc).map_err(|e| invalid(e.to_string()))?);
        digest.update([0]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

impl ContentRegistry {
    pub(crate) fn accepts_pack_set(&self, saved: &PackSet) -> bool {
        saved == &self.packs
            || (saved.schema == 1
                && saved.order == self.packs.order
                && (saved.fingerprint == self.packs.fingerprint
                    || saved.fingerprint == self.legacy_review_fingerprint))
    }

    pub fn default_content() -> Result<&'static Self, ContentError> {
        static BASE: OnceLock<Result<ContentRegistry, String>> = OnceLock::new();
        BASE.get_or_init(|| Self::load_packs(None, &[]).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|e| invalid(e.clone()))
    }
    pub fn load_packs(base: Option<&Path>, dirs: &[PathBuf]) -> Result<Self, ContentError> {
        let mut docs = Documents::new();
        for name in FILES {
            let file = format!("{name}.toml");
            let data = if let Some(base) = base {
                document(&base.join(&file))?
            } else {
                toml::from_str(Self::embedded(&file)?)
                    .map_err(|e| invalid(format!("vanilla/{file}: {e}")))?
            };
            docs.insert(file, data);
        }
        let mut order = vec![PackId {
            id: "vanilla".into(),
            version: "1".into(),
        }];
        let mut sources = Sources::new();
        let mut portraits = BTreeMap::new();
        for dir in dirs {
            let path = dir.join("pack.toml");
            let manifest: Manifest = document(&path)?
                .try_into()
                .map_err(|e| invalid(format!("{}: {e}", path.display())))?;
            if order.iter().any(|p| p.id == manifest.id) {
                return Err(invalid(format!(
                    "{}: duplicate pack ID {} in this order",
                    path.display(),
                    manifest.id
                )));
            }
            if manifest.schema != 1
                || manifest.id.trim().is_empty()
                || manifest.version.trim().is_empty()
            {
                return Err(invalid(format!(
                    "{} pack {}: expected schema 1, unique ID and version (found schema {})",
                    path.display(),
                    manifest.id,
                    manifest.schema
                )));
            }
            for entry in
                fs::read_dir(dir).map_err(|e| invalid(format!("{}: {e}", dir.display())))?
            {
                let file = entry.map_err(|e| invalid(e.to_string()))?.file_name();
                let file = file.to_string_lossy();
                if file.ends_with(".toml")
                    && file != "pack.toml"
                    && !docs.contains_key(file.as_ref())
                {
                    return Err(invalid(format!(
                        "pack {} {file}: unknown catalog file",
                        manifest.id
                    )));
                }
            }
            for (file, base) in &mut docs {
                let path = dir.join(file);
                if !path
                    .try_exists()
                    .map_err(|e| invalid(format!("{}: {e}", path.display())))?
                {
                    continue;
                }
                let src = format!("pack {} {}", manifest.id, path.display());
                let overlay = document(&path)?;
                for (key, value) in overlay
                    .as_table()
                    .ok_or_else(|| invalid(format!("{src}: expected a table")))?
                {
                    let target = base
                        .get_mut(key)
                        .ok_or_else(|| invalid(format!("{src}: unknown table {key}")))?;
                    // Only stable-ID catalogs are editable. Positional rule tables use full replacement.
                    if target.as_array().is_some_and(|rows| {
                        rows.first()
                            .is_some_and(|r| r.get("id").is_some_and(|id| id.is_str()))
                    }) {
                        let rows = value
                            .as_array()
                            .ok_or_else(|| invalid(format!("{src}: expected [[{key}]] rows")))?;
                        merge_rows(
                            target.as_array_mut().unwrap(),
                            rows,
                            file,
                            key,
                            &src,
                            &mut sources,
                        )?;
                    } else {
                        *target = value.clone();
                        sources.insert((file.clone(), key.clone()), src.clone());
                    }
                }
            }
            for (id, relative) in manifest.portraits {
                let src = format!("pack {} {} portrait {id}", manifest.id, path.display());
                let path = dir
                    .join(&relative)
                    .canonicalize()
                    .map_err(|e| invalid(format!("{src}: {}: {e}", relative.display())))?;
                if relative.is_absolute()
                    || !path.starts_with(dir.canonicalize().map_err(|e| invalid(e.to_string()))?)
                {
                    return Err(invalid(format!("{src}: artwork must be inside its pack")));
                }
                portraits.insert(id, (src, path));
            }
            order.push(PackId {
                id: manifest.id,
                version: manifest.version,
            });
        }
        // Older standalone base packs inherit newly recovered generation tables.
        let stock_worlds: toml::Value =
            toml::from_str(include_str!("../../../data/vanilla/worlds.toml"))
                .map_err(|e| invalid(e.to_string()))?;
        let new_tables = [
            "satellite_count",
            "orbit_weight",
            "placement_name_widths",
            "black_hole_weights",
        ];
        for key in new_tables {
            docs.get_mut("worlds.toml")
                .unwrap()
                .as_table_mut()
                .unwrap()
                .entry(key)
                .or_insert_with(|| stock_worlds[key].clone());
        }
        let mut rules = Self::read_pack(base.unwrap_or_else(|| Path::new("vanilla")), |file| {
            toml::to_string(&docs[file]).map_err(|e| invalid(format!("{file}: {e}")))
        })
        .map_err(|e| with_source(e, &sources))?;
        for ((file, id), src) in &sources {
            if file == "galaxy.toml"
                && let Some(p) = rules.sizes.get(id)
                && p.max_empires >= p.star_count as usize
            {
                return Err(invalid(format!(
                    "{src} record {id}: leave at least one non-home system for Orion"
                )));
            }
        }
        for (id, (src, _)) in &portraits {
            if !rules.races.contains_key(id) {
                return Err(invalid(format!("{src}: unknown race")));
            }
        }
        // M11–M17 hashed the complete merged documents, including Tech Review's
        // installed artwork indices. Retain that exact digest only for v1 readers.
        // These defaults only affect new maps. Preserve established save identities,
        // while keeping every authored override significant.
        let worlds = docs.get_mut("worlds.toml").unwrap().as_table_mut().unwrap();
        for key in new_tables {
            if worlds[key] == stock_worlds[key] {
                worlds.remove(key);
            }
        }
        let stock: toml::Value = toml::from_str(include_str!("../../../data/vanilla/galaxy.toml"))
            .map_err(|e| invalid(e.to_string()))?;
        let stock_sizes = stock["sizes"].as_array().unwrap();
        let sizes = docs.get_mut("galaxy.toml").unwrap()["sizes"]
            .as_array_mut()
            .unwrap();
        sizes.retain(|s| !(s["id"].as_str() == Some("expanded") && stock_sizes.contains(s)));
        for size in sizes {
            // The stock Small setup previously offered at most six players.
            // The setup control does not change the rules used to load that save.
            if size["id"].as_str() == Some("small")
                && stock_sizes.contains(size)
                && !sources.contains_key(&("galaxy.toml".into(), "small".into()))
            {
                size["max_empires"] = toml::Value::Integer(6);
            }
            if let Some(default) = stock_sizes.iter().find(|s| s["id"] == size["id"])
                && default.get("classic_layout") == size.get("classic_layout")
            {
                size.as_table_mut().unwrap().remove("classic_layout");
            }
        }
        // Preserve campaigns made before tactical hull internals and projectile pictures
        // were represented in the pack. Custom values still identify a different pack.
        let equipment: toml::Value =
            toml::from_str(include_str!("../../../data/vanilla/equipment.toml"))
                .map_err(|e| invalid(e.to_string()))?;
        for (table, keys) in [
            ("classes", &["computer_hits", "shield_hits"][..]),
            ("weapons", &["projectile_picture", "sound_offset_hz"][..]),
        ] {
            for row in docs.get_mut("equipment.toml").unwrap()[table]
                .as_array_mut()
                .unwrap()
            {
                if let Some(stock) = equipment[table]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["id"] == row["id"])
                {
                    for &key in keys {
                        if row.get(key) == stock.get(key) {
                            row.as_table_mut().unwrap().remove(key);
                        }
                    }
                }
            }
        }
        rules.legacy_review_fingerprint = fingerprint(&docs)?;
        // M8–M10 already hashed this projection. Keep all other fields (including
        // simulation indices), pack versions, and their overlay order significant.
        for tech in docs.get_mut("techs.toml").unwrap()["techs"]
            .as_array_mut()
            .unwrap()
        {
            tech.as_table_mut().unwrap().remove("review");
        }
        rules.packs = PackSet {
            schema: 2,
            order,
            fingerprint: fingerprint(&docs)?,
        };
        rules.portraits = portraits;
        rules.authored = sources.into_keys().collect();
        Ok(rules)
    }
}
