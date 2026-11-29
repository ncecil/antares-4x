//! Recover a missing or unreadable installation before constructing the desktop client.
use super::*;

pub struct Locate {
    feedback: feedback::Feedback,
    recovery_feedback: bool,
    catalog: Option<packs::Catalog>,
    cli: Cli,
    directory: String,
    error: String,
    client: Option<Client>,
}

impl Locate {
    pub fn start(ctx: &Context, cli: Cli, catalog: packs::Catalog) -> Self {
        crate::lettering::install(ctx);
        crate::chrome::keys::install(ctx);
        let stored = std::fs::read(audio::profile_dir().join("installation.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PathBuf>(&bytes).ok());
        let path = cli
            .data_dir
            .clone()
            .or_else(|| std::env::var_os("ANTARES_DATA_DIR").map(PathBuf::from))
            .or(stored);
        let mut app = Self {
            feedback: Default::default(),
            recovery_feedback: preferences::Preferences::read()
                .unwrap_or_default()
                .feedback_capture,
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
                    "Antares 4X: {}. Choose the installation in the window, or use --data-dir.",
                    self.error
                );
            }
            Ok((atlas, names)) => {
                eprintln!("Antares 4X assets: {}", atlas.data_dir().display());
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
        let enabled = self
            .client
            .as_ref()
            .map_or(self.recovery_feedback, |c| c.preferences.feedback_capture);
        if !self.feedback.before(ctx, enabled, self.client.as_ref()) {
            self.game_ui(ctx, frame);
        }
        self.feedback
            .after(ctx, self.client.as_ref().map(|c| &c.art));
    }
}
impl Locate {
    fn game_ui(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        if let Some(client) = &mut self.client {
            eframe::App::update(client, ctx, frame);
            client.draw_pointer(ctx);
            return;
        }
        CentralPanel::default().frame(Frame::NONE.fill(Color32::from_rgb(12, 20, 28))).show(ctx, |ui| {
            let size = ui.available_size().min(vec2(690., 265.));
            let rect = Rect::from_center_size(ui.max_rect().center(), size);
            let mut panel = ui.new_child(UiBuilder::new().max_rect(rect));
            Frame::group(panel.style()).fill(Color32::from_rgb(25, 36, 45))
                .stroke(Stroke::new(1_f32, Color32::from_rgb(104, 117, 120)))
                .inner_margin(18).show(&mut panel, |ui| {
                ui.set_width(size.x - 40.);
                ui.style_mut().text_styles.insert(TextStyle::Body, FontId::proportional(16.));
                ui.style_mut().text_styles.insert(TextStyle::Button, FontId::proportional(16.));
                ui.heading(RichText::new("Locate Master of Orion II").color(lettering::BLUE));
                ui.add_space(6.);
                ui.label("Choose the Steam or GOG installation, or its directory containing the original LBX files.");
                ScrollArea::vertical().max_height(86.).show(ui, |ui| {
                    ui.colored_label(Color32::LIGHT_RED, &self.error);
                    if let Some(path) = &self.cli.save {
                        ui.label(format!("After repair, open {}", path.display()));
                    } else {
                        ui.label("After repair, return to the title screen.");
                    }
                });
                ui.separator();
                ui.label("Installation directory");
                let input = ui.add(TextEdit::singleline(&mut self.directory).desired_width(ui.available_width()));
                let submitted = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.horizontal(|ui| {
                    if management::button(ui,"Open installation",true).clicked() || submitted {
                        self.load(ctx, true);
                    }
                    if management::button(ui,"Quit",true).clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
        });
    }
}
