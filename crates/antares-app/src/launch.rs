//! Recover a missing or unreadable installation before constructing the desktop client.
use super::*;

pub struct Locate {
    catalog: Option<packs::Catalog>,
    cli: Cli,
    directory: String,
    error: String,
    client: Option<Client>,
}

impl Locate {
    pub fn start(ctx: &Context, cli: Cli, catalog: packs::Catalog) -> Self {
        let stored = std::fs::read(audio::profile_dir().join("installation.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PathBuf>(&bytes).ok());
        let path = cli
            .data_dir
            .clone()
            .or_else(|| std::env::var_os("ANTARES_DATA_DIR").map(PathBuf::from))
            .or(stored);
        let mut app = Self {
            catalog: Some(catalog),
            directory: path
                .as_deref()
                .map_or_else(String::new, |p| p.display().to_string()),
            cli,
            error: String::new(),
            client: None,
        };
        app.load(ctx, false);
        app
    }
    fn load(&mut self, ctx: &Context, remember: bool) {
        let path = (!self.directory.trim().is_empty()).then(|| Path::new(self.directory.trim()));
        let loaded = AssetAtlas::load(path)
            .map_err(|e| e.to_string())
            .and_then(|mut atlas| {
                let names = packs::InstalledNames::take(&mut atlas)?;
                Ok((atlas, names))
            });
        match loaded {
            Err(error) => {
                self.error = error;
                eprintln!(
                    "Antares: {}. Choose the installation in the window, or use --data-dir.",
                    self.error
                );
            }
            Ok((atlas, names)) => {
                eprintln!("Antares assets: {}", atlas.data_dir().display());
                let dir = atlas.data_dir().to_owned();
                let Some(catalog) = self.catalog.take() else {
                    return;
                };
                let mut client = Client::new(
                    ctx,
                    catalog,
                    names,
                    self.cli.base_pack.take(),
                    atlas,
                    self.cli.save.as_deref(),
                );
                if remember {
                    let save = || -> std::io::Result<()> {
                        let profile = audio::profile_dir();
                        std::fs::create_dir_all(&profile)?;
                        let temp = tempfile::NamedTempFile::new_in(&profile)?;
                        serde_json::to_writer(temp.as_file(), &dir.canonicalize()?)?;
                        temp.persist(profile.join("installation.json"))?;
                        Ok(())
                    };
                    if let Err(e) = save() {
                        client.notify(format!(
                            "Opened installation. Could not remember its path: {e}"
                        ));
                    }
                }
                self.client = Some(client);
            }
        }
    }
}
impl eframe::App for Locate {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        if let Some(client) = &mut self.client {
            client.update(ctx, frame);
            return;
        }
        CentralPanel::default().show(ctx, |ui| {
            ui.set_max_width(700.);
            ui.add_space(22.);
            ui.heading("Locate Master of Orion II");
            if let Some(path) = &self.cli.save {
                ui.label(format!("After repair, open {}", path.display()));
            } else {
                ui.label("After repair, continue to the title screen.");
            }
            ui.separator();
            ui.label("Enter the Steam or GOG installation directory, or the data directory containing the original LBX files.");
            ui.colored_label(AMBER, &self.error);
            ui.label("Installation directory");
            let width = ui.available_width().min(660.);
            let input = ui.add(TextEdit::singleline(&mut self.directory).desired_width(width));
            let submitted = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.button("Open installation").clicked() || submitted {
                self.load(ctx, true);
            }
        });
    }
}
