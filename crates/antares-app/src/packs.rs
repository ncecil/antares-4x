use super::*;
use crate::management::{action_key, utility_dialog};
use antares_assets::RgbaImage;
use std::collections::BTreeMap;

pub struct Catalog {
    pub rules: ContentRegistry,
    pub paths: Vec<PathBuf>,
    pub portraits: BTreeMap<String, RgbaImage>,
}

impl Catalog {
    pub fn load(base: Option<&Path>, paths: &[PathBuf]) -> Result<Self, String> {
        let rules = ContentRegistry::load_packs(base, paths).map_err(|e| e.to_string())?;
        let mut portraits = BTreeMap::new();
        for (id, (source, path)) in &rules.portraits {
            let pixels = image::ImageReader::open(path)
                .map_err(|e| format!("{source}: {e}"))?
                .with_guessed_format()
                .map_err(|e| format!("{source}: {e}"))?
                .decode()
                .map_err(|e| format!("{source} {}: {e}", path.display()))?
                .into_rgba8();
            portraits.insert(
                id.clone(),
                RgbaImage {
                    width: pixels.width(),
                    height: pixels.height(),
                    pixels: pixels.into_raw(),
                },
            );
        }
        Ok(Self {
            rules,
            paths: paths
                .iter()
                .map(|path| {
                    path.canonicalize()
                        .map_err(|e| format!("{}: {e}", path.display()))
                })
                .collect::<Result<_, _>>()?,
            portraits,
        })
    }
}

pub struct InstalledNames {
    officers: Vec<String>,
    nebula_masks: Vec<(usize, Vec<bool>)>,
    races: Vec<String>,
    tech: Vec<String>,
    homes: Vec<String>,
    stars: Vec<String>,
}
impl InstalledNames {
    pub fn take(atlas: &mut AssetAtlas) -> Result<Self, String> {
        Ok(Self {
            officers: atlas
                .officer_names
                .iter()
                .map(|(name, _)| name.clone())
                .collect(),
            nebula_masks: std::mem::take(&mut atlas.nebula_masks),
            races: atlas
                .officer_labels
                .get(0x285..0x292)
                .ok_or("ESTRINGS.LBX is missing race names")?
                .to_vec(),
            tech: std::mem::take(&mut atlas.technology_names),
            homes: std::mem::take(&mut atlas.home_names),
            stars: std::mem::take(&mut atlas.system_names),
        })
    }
    pub fn combat_weapon_names(&self) -> std::collections::BTreeMap<String, [String; 2]> {
        let singular = &self.tech[397..443];
        let plural = &self.tech[496..542];
        let Ok(vanilla) = ContentRegistry::default_content() else {
            return Default::default();
        };
        vanilla
            .equipment
            .weapons
            .iter()
            .zip(singular.iter().zip(plural))
            .map(|(w, (one, many))| (w.id.clone(), [one.clone(), many.clone()]))
            .collect()
    }
    pub fn hull_plurals(&self) -> std::collections::BTreeMap<String, String> {
        self.tech[542..548]
            .iter()
            .cloned()
            .zip(self.tech[551..557].iter().cloned())
            .collect()
    }
    pub fn apply(&self, c: &mut ContentRegistry) {
        for t in &mut c.officers.roster {
            if t.name.is_none() {
                t.name = self.officers.get(t.id.0 as usize).cloned();
            }
        }
        c.set_nebula_masks(self.nebula_masks.clone());
        c.set_race_names(&self.races);
        c.set_technology_names(&self.tech[..83], &self.tech[83..295], &self.tech[295..344]);
        c.set_system_names(self.homes.clone(), self.stars.clone());
    }
}
#[derive(Default)]
pub struct Manager {
    pub order: Vec<PathBuf>,
    pub retry: Option<PathBuf>,
    entry: String,
    error: String,
}
impl Manager {
    pub fn new(order: &[PathBuf]) -> Self {
        Self {
            order: order.to_vec(),
            ..Default::default()
        }
    }
    pub fn show(&mut self, ctx: &Context, a: &Art, root: &Path) -> Option<bool> {
        let mut action = None;
        let modal = utility_dialog(
            ctx,
            a,
            "content-packs",
            "Content packs",
            vec2(610., 390.),
            |ui| {
                crate::management::reading(
                    ui,
                    a,
                    "Vanilla loads first. Later packs replace matching records.",
                );
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(ui.available_height() * 0.51)
                    .show(ui, |ui| {
                        let mut change = None;
                        for (i, path) in self.order.iter().enumerate() {
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    if action_key(ui, a, "Up", i > 0).clicked() {
                                        change = Some((i, Some(i - 1)));
                                    }
                                    if action_key(ui, a, "Down", i + 1 < self.order.len()).clicked()
                                    {
                                        change = Some((i, Some(i + 1)));
                                    }
                                    if action_key(ui, a, "Remove", true).clicked() {
                                        change = Some((i, None));
                                    }
                                    let name =
                                        path.file_name().unwrap_or_default().to_string_lossy();
                                    let width = ui.available_width();
                                    let (rect, hit) =
                                        ui.allocate_exact_size(vec2(width, 25.), Sense::hover());
                                    hit.on_hover_text(path.display().to_string());
                                    a.text.body.paint_plain(
                                        ui.painter(),
                                        rect,
                                        &name,
                                        16.,
                                        Color32::WHITE,
                                        Align::Min,
                                    );
                                })
                            });
                        }
                        if let Some((i, to)) = change {
                            if let Some(j) = to {
                                self.order.swap(i, j);
                            } else {
                                self.order.remove(i);
                            }
                        }
                        let mut available = std::fs::read_dir(root)
                            .into_iter()
                            .flatten()
                            .flatten()
                            .filter_map(|e| e.path().canonicalize().ok())
                            .filter(|p| p.join("pack.toml").is_file())
                            .collect::<Vec<_>>();
                        available.sort();
                        for path in available {
                            if !self.order.contains(&path)
                                && action_key(
                                    ui,
                                    a,
                                    &format!(
                                        "Add {}",
                                        path.file_name().unwrap_or_default().to_string_lossy()
                                    ),
                                    true,
                                )
                                .clicked()
                            {
                                self.order.push(path);
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.entry)
                            .hint_text("Pack directory")
                            .desired_width(ui.available_width() * 0.68),
                    );
                    if action_key(ui, a, "Add path", !self.entry.trim().is_empty()).clicked() {
                        self.order.push(PathBuf::from(self.entry.trim()));
                        self.entry.clear();
                    }
                });
                if !self.error.is_empty() {
                    ScrollArea::vertical()
                        .id_salt("pack error")
                        .max_height(50.)
                        .show(ui, |ui| {
                            crate::management::read_lines(
                                ui,
                                &a.text.body,
                                &self.error,
                                15.,
                                AMBER,
                                Align::Min,
                            )
                        });
                }
                ui.horizontal(|ui| {
                    if action_key(ui, a, "Apply order", true).clicked() {
                        action = Some(true);
                    }
                    if action_key(ui, a, "Vanilla only", true).clicked() {
                        self.order.clear();
                        action = Some(true);
                    }
                    if action_key(ui, a, "Cancel", true).clicked() {
                        action = Some(false);
                    }
                });
            },
        );
        action.or_else(|| modal.should_close().then_some(false))
    }
    pub fn failure(&mut self, error: String) {
        self.error = error;
    }
}
