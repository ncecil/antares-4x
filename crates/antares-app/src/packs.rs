use super::*;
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
    races: Vec<String>,
    tech: Vec<String>,
    homes: Vec<String>,
    stars: Vec<String>,
}
impl InstalledNames {
    pub fn take(atlas: &mut AssetAtlas) -> Result<Self, String> {
        Ok(Self {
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
    pub fn apply(&self, c: &mut ContentRegistry) {
        c.set_race_names(&self.races);
        c.set_technology_names(&self.tech[..83], &self.tech[83..295], &self.tech[295..344]);
        c.set_system_names(self.homes.clone(), self.stars.clone());
    }
}
#[derive(Default)]
pub struct Manager {
    pub order: Vec<PathBuf>,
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
    pub fn show(&mut self, ctx: &Context, root: &Path) -> Option<bool> {
        let mut action = None;
        Modal::new("content-packs".into()).show(ctx, |ui| {
            ui.set_width(590.0_f32.min(ctx.screen_rect().width() - 64.));
            ui.heading("Content packs");
            ui.label("Vanilla loads first. Later packs replace matching records.");
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.44)
                .show(ui, |ui| {
                    let mut change = None;
                    for (i, path) in self.order.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.add_enabled(i > 0, Button::new("Up")).clicked() {
                                change = Some((i, Some(i - 1)));
                            }
                            if ui
                                .add_enabled(i + 1 < self.order.len(), Button::new("Down"))
                                .clicked()
                            {
                                change = Some((i, Some(i + 1)));
                            }
                            if ui.button("Remove").clicked() {
                                change = Some((i, None));
                            }
                            ui.label(path.display().to_string());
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
                            && ui
                                .button(format!(
                                    "Add {}",
                                    path.file_name().unwrap_or_default().to_string_lossy()
                                ))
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
                        .desired_width(370.),
                );
                if ui
                    .add_enabled(!self.entry.trim().is_empty(), Button::new("Add path"))
                    .clicked()
                {
                    self.order.push(PathBuf::from(self.entry.trim()));
                    self.entry.clear();
                }
            });
            if !self.error.is_empty() {
                ui.colored_label(AMBER, &self.error);
            }
            ui.horizontal(|ui| {
                if ui.add(primary("Apply order")).clicked() {
                    action = Some(true);
                }
                if ui.button("Vanilla only").clicked() {
                    self.order.clear();
                    action = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    action = Some(false);
                }
            });
        });
        action
    }
    pub fn failure(&mut self, error: String) {
        self.error = error;
    }
}
