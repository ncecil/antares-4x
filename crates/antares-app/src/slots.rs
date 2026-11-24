//! Manual rows and the reserved Continue checkpoint use fixed paths in the active profile.
use crate::{
    art::{Panel, PanelArt, picture, plate},
    management::{PointerEnter, field, metal_action},
    *,
};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io};

pub fn checkpoint() -> PathBuf {
    audio::profile_dir().join("continue.json")
}
fn path(dir: &Path, index: usize) -> PathBuf {
    if index == 9 {
        dir.join("continue.json")
    } else {
        dir.join("saves").join(format!("slot-{}.json", index + 1))
    }
}
pub fn can_load() -> bool {
    let dir = audio::profile_dir();
    Path::new(QUICK_SAVE).is_file() || (0..10).any(|i| path(&dir, i).is_file())
}
#[derive(Deserialize)]
struct Header {
    description: Option<String>,
    state: Brief,
}
#[derive(Deserialize)]
struct Brief {
    turn: u32,
    player_empire: antares_sim::EmpireId,
    empires: BTreeMap<antares_sim::EmpireId, Name>,
}
#[derive(Deserialize)]
struct Name {
    name: String,
}
struct Row {
    label: String,
    detail: String,
    occupied: bool,
    stamp: Option<(SystemTime, u64)>,
}
fn stamp(file: &Path) -> io::Result<Option<(SystemTime, u64)>> {
    match fs::metadata(file) {
        Ok(m) => Ok(Some((m.modified()?, m.len()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
impl Row {
    fn read(file: &Path) -> Self {
        let stamp = stamp(file);
        let meta = stamp.as_ref().ok().copied().flatten();
        if matches!(stamp, Ok(None)) {
            return Self {
                label: "Empty".into(),
                detail: String::new(),
                occupied: false,
                stamp: None,
            };
        }
        match fs::File::open(file)
            .and_then(|f| serde_json::from_reader::<_, Header>(f).map_err(io::Error::other))
        {
            Ok(h) => {
                let name = h
                    .state
                    .empires
                    .get(&h.state.player_empire)
                    .map_or("Unknown ruler", |e| e.name.as_str());
                Self {
                    label: h.description.unwrap_or_else(|| name.to_owned()),
                    detail: format!(
                        "{name} · {:.1}",
                        3500. + h.state.turn.saturating_sub(1) as f32 / 10.
                    ),
                    occupied: true,
                    stamp: meta,
                }
            }
            Err(e) => Self {
                label: "Unreadable save".into(),
                detail: e.to_string(),
                occupied: true,
                stamp: meta,
            },
        }
    }
}
pub enum Action {
    Close,
    Load(PathBuf),
    Packs(PathBuf),
    Save,
}
pub struct Slots {
    dir: PathBuf,
    save: bool,
    rows: Vec<Row>,
    selected: Option<usize>,
    draft: String,
    overwrite: bool,
    quick: bool,
    pub mismatch: bool,
    pub error: Option<String>,
}
impl Slots {
    pub fn new(save: bool) -> Self {
        Self::in_dir(save, audio::profile_dir())
    }
    fn in_dir(save: bool, dir: PathBuf) -> Self {
        let rows: Vec<_> = (0..10).map(|i| Row::read(&path(&dir, i))).collect();
        let selected = fs::read_to_string(dir.join("last-slot"))
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|i| *i < 9 && rows[*i].occupied);
        let draft = selected.map_or_else(String::new, |i| rows[i].label.clone());
        Self {
            dir,
            save,
            rows,
            selected,
            draft,
            overwrite: false,
            quick: false,
            mismatch: false,
            error: None,
        }
    }
    fn destination(&self) -> Option<PathBuf> {
        if self.quick {
            Some(QUICK_SAVE.into())
        } else {
            self.selected.map(|i| path(&self.dir, i))
        }
    }
    pub fn write(&mut self, game: &GameState) -> Result<PathBuf, String> {
        let dest = self.destination().ok_or("Choose a save slot")?;
        if self.quick {
            game.save_to_file(&dest).map_err(|e| e.to_string())?;
        } else {
            let i = self.selected.ok_or("Choose a save slot")?;
            let dir = dest.parent().ok_or("Missing slot directory")?;
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let lock = fs::File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join("slots.lock"))
                .map_err(|e| e.to_string())?;
            lock.lock().map_err(|e| e.to_string())?;
            if stamp(&dest).map_err(|e| e.to_string())? != self.rows[i].stamp {
                self.rows[i] = Row::read(&dest);
                self.draft.clone_from(&self.rows[i].label);
                return Err("This slot changed. Review its current campaign before saving.".into());
            }
            game.save_named_to_file(&dest, Some(self.draft.trim()))
                .map_err(|e| e.to_string())?;
        }
        Ok(dest)
    }
    pub fn show(&mut self, ctx: &Context, a: &Art, game: Option<&GameState>) -> Option<Action> {
        let mut submit = false;
        if self.overwrite {
            let label = if self.quick {
                QUICK_SAVE.to_string()
            } else {
                let i = self.selected?;
                format!("Slot {} · {}", i + 1, self.rows[i].label)
            };
            let answer =
                crate::management::session_question(ctx, a, "Replace this saved campaign?", &label);
            if answer.is_some() {
                self.overwrite = false;
            }
            submit = answer == Some(true);
        } else {
            let mut action = None;
            let modal = Modal::new("campaign slots".into())
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    let scale = ((ctx.screen_rect().height() - 35.) / 400.)
                        .clamp(0.9, 1.9)
                        .min((ctx.screen_rect().width() - 24.) / 470.);
                    let (r, _) = ui.allocate_exact_size(vec2(470., 378.) * scale, Sense::hover());
                    let p = Panel::new(r, vec2(470., 378.));
                    picture(
                        ui,
                        &a.panels[&if self.save {
                            PanelArt::SaveSlots
                        } else {
                            PanelArt::LoadSlots
                        }],
                        p.area(0., 0., 279., 378.),
                    );
                    for (i, row) in self.rows.iter().enumerate() {
                        let y = 23. + 31. * i as f32;
                        let area = p.area(26., y, 226., 29.);
                        let chosen = self.selected == Some(i) && !self.quick;
                        if chosen {
                            ui.painter()
                                .rect_filled(area, 1., Color32::from_rgb(42, 56, 60));
                        }
                        let enabled = if self.save { i < 9 } else { row.occupied };
                        let mut row_ui = ui.new_child(UiBuilder::new().max_rect(area));
                        if !enabled {
                            row_ui.disable();
                        }
                        let hit = plate(
                            &mut row_ui,
                            area,
                            ("slot", i),
                            &format!("Slot {} {}", i + 1, row.label),
                        );
                        let color = if !enabled {
                            art::MUTED
                        } else if chosen {
                            AMBER
                        } else {
                            Color32::WHITE
                        };
                        let head = if i == 9 {
                            "10  Continue".to_owned()
                        } else {
                            format!("{}  {}", i + 1, row.label)
                        };
                        for (text, dy, h) in
                            [(head.as_str(), 0., 14.), (row.detail.as_str(), 14., 12.)]
                        {
                            let r = p.area(34., y + dy, 210., h);
                            a.fonts[1].paint_aligned(
                                ui.painter(),
                                r,
                                text,
                                r.height(),
                                color,
                                Align::Min,
                            );
                        }
                        if enabled && hit.activated() {
                            self.selected = Some(i);
                            self.quick = false;
                            self.error = None;
                            self.draft = if row.occupied {
                                row.label.clone()
                            } else {
                                game.map_or_else(String::new, |g| {
                                    g.empires()[&g.player_empire()].name.clone()
                                })
                            };
                        }
                    }
                    let side = p.area(281., 7., 187., 364.);
                    ui.painter()
                        .rect_filled(side, 5., Color32::from_rgb(18, 27, 36));
                    let mut pane = ui.new_child(UiBuilder::new().max_rect(side.shrink(9.)));
                    let theme = pane.style_mut();
                    for (style, size) in [
                        (TextStyle::Body, 12.),
                        (TextStyle::Button, 12.),
                        (TextStyle::Heading, 18.),
                    ] {
                        theme
                            .text_styles
                            .insert(style, FontId::proportional(size * scale));
                    }
                    theme.visuals.override_text_color = Some(Color32::from_gray(231));
                    pane.heading(if self.save { "Save game" } else { "Load game" });
                    if let Some(g) = game {
                        pane.label(format!(
                            "Current campaign\n{} · {:.1}",
                            g.empires()[&g.player_empire()].name,
                            g.stardate()
                        ));
                    }
                    pane.separator();
                    if let Some(i) = self.selected.filter(|_| !self.quick) {
                        pane.strong(if i == 9 {
                            "Continue checkpoint".into()
                        } else {
                            format!("Slot {}", i + 1)
                        });
                        pane.label(&self.rows[i].label);
                        if self.save {
                            pane.label("Save name");
                            pane.add(
                                TextEdit::singleline(&mut self.draft)
                                    .desired_width(pane.available_width()),
                            );
                        }
                    }
                    if self.quick {
                        pane.strong("Quicksave");
                        pane.label(QUICK_SAVE);
                    }
                    if let Some(error) = &self.error {
                        ScrollArea::vertical()
                            .max_height(side.height() * 0.32)
                            .show(&mut pane, |ui| ui.colored_label(AMBER, error));
                        if !self.save
                            && self.mismatch
                            && crate::management::action_key(&mut pane, a, "Change packs", true)
                                .clicked()
                            && let Some(path) = self.destination()
                        {
                            action = Some(Action::Packs(path));
                        }
                    }
                    if metal_action(
                        ui,
                        a,
                        p.area(290., 334., 167., 24.),
                        "Quicksave",
                        self.save || Path::new(QUICK_SAVE).is_file(),
                    )
                    .on_hover_text(QUICK_SAVE)
                    .activated()
                    {
                        self.quick = true;
                        self.error = None;
                    }
                    let ready = self.quick
                        || self.selected.is_some() && (!self.save || !self.draft.trim().is_empty());
                    if field(
                        ui,
                        p,
                        [37., 338.],
                        &a.session_keys[if self.save { 4 } else { 2 }],
                        if self.save { "Save" } else { "Load" },
                        false,
                        ready,
                    )
                    .activated()
                    {
                        if self.save {
                            if (self.quick && Path::new(QUICK_SAVE).exists())
                                || (!self.quick
                                    && self.selected.is_some_and(|i| self.rows[i].occupied))
                            {
                                self.overwrite = true;
                            } else {
                                submit = true;
                            }
                        } else if let Some(path) = self.destination() {
                            action = Some(Action::Load(path));
                        }
                    }
                    if field(
                        ui,
                        p,
                        [171., 338.],
                        &a.session_keys[3],
                        "Cancel",
                        false,
                        true,
                    )
                    .activated()
                    {
                        action = Some(Action::Close);
                    }
                });
            if modal.should_close() {
                return Some(Action::Close);
            }
            if action.is_some() {
                return action;
            }
        }
        submit.then_some(Action::Save)
    }
}

pub fn remember(file: &Path) -> io::Result<()> {
    use std::io::Write;
    let dir = audio::profile_dir();
    if let Some(index) = (0..9).find(|i| path(&dir, *i) == file) {
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        write!(tmp, "{index}")?;
        tmp.persist(dir.join("last-slot"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_slot_creation_keeps_the_first_campaign_and_its_description() {
        let profile = tempfile::tempdir().unwrap();
        let dir = profile.path().to_owned();
        let content = ContentRegistry::default_content().unwrap();
        let config = GalaxyConfig {
            seed: 42,
            size_id: "small".into(),
            empire_count: 1,
            player_race_id: "human".into(),
        };
        let game = GameState::new_game(content, config).unwrap();
        let mut first = Slots::in_dir(true, dir.clone());
        let mut second = Slots::in_dir(true, dir.clone());
        first.selected = Some(0);
        second.selected = Some(0);
        first.draft = "../outside".into();
        second.draft = "Another campaign".into();
        let saved = first.write(&game).unwrap();
        assert_eq!(saved, path(&dir, 0));
        let bytes = fs::read(&saved).unwrap();
        assert_eq!(GameState::load_from_file(&saved).unwrap(), game);
        assert!(second.write(&game).is_err());
        assert_eq!(second.rows[0].label, "../outside");
        assert_eq!(fs::read(saved).unwrap(), bytes);
        assert!(!path(&dir, 1).exists());
        assert!(!path(&dir, 9).exists());
    }
}
