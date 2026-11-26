//! All writers lock the same companion file before reading and replacing the profile.
use crate::{
    art::{Art, PanelArt, picture, plate},
    endgame::{fresh_key, rail_text, stage},
    management::{PointerEnter, frame_dialog, metal_action},
};
use antares_sim::{ContentRegistry, Difficulty, GameState};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io,
    path::Path,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Row {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    campaign: Option<String>,
    pub ruler: String,
    pub race: String,
    pub difficulty: Difficulty,
    pub score: i64,
}
impl Row {
    fn display_ruler<'a>(
        &'a self,
        c: &ContentRegistry,
        names: &'a [String],
        row: usize,
    ) -> &'a str {
        if self.campaign.is_some() || self.ruler != format!("{} sovereign", self.race) {
            return &self.ruler;
        }
        c.races()
            .values()
            .find(|race| race.name == self.race)
            .and_then(|race| race.original_index)
            .and_then(|index| names.get(index * 8 + row % 8))
            .filter(|name| !name.trim().is_empty())
            .map_or(self.race.as_str(), String::as_str)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Hall {
    #[serde(skip)]
    admission: Option<usize>,
    #[serde(skip)]
    error: Option<String>,
    version: u32,
    rows: Vec<Row>,
    submitted: BTreeSet<String>,
}
enum Change {
    Read,
    Submit(String, Row),
    Reset,
}
impl Hall {
    fn defaults(c: &ContentRegistry) -> io::Result<Self> {
        let mut random = [0; 40];
        getrandom::fill(&mut random).map_err(io::Error::other)?;
        let races: Vec<_> = c.races().values().collect();
        let mut rows = Vec::new();
        for (i, draws) in random.as_chunks::<4>().0.iter().enumerate() {
            let race = races[usize::from(draws[0]) % races.len()];
            rows.push(Row {
                campaign: None,
                ruler: format!("{} sovereign", race.name),
                race: race.name.clone(),
                difficulty: [
                    Difficulty::Tutor,
                    Difficulty::Easy,
                    Difficulty::Average,
                    Difficulty::Hard,
                    Difficulty::Impossible,
                ][i % 5],
                score: (1500 - 125 * i
                    + 15 * (usize::from(draws[1]) % (11 - i))
                    + 10 * (1 + usize::from(draws[2]) % 5)) as i64,
            });
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        Ok(Self {
            admission: None,
            error: None,
            version: 1,
            rows,
            submitted: Default::default(),
        })
    }
    pub fn open(dir: &Path, c: &ContentRegistry, entry: Option<(&str, Row)>) -> io::Result<Self> {
        Self::update(
            dir,
            c,
            entry.map_or(Change::Read, |(id, row)| Change::Submit(id.to_owned(), row)),
        )
    }
    fn update(dir: &Path, c: &ContentRegistry, change: Change) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("hall.lock"))?;
        lock.lock()?;
        let path = dir.join("hall.json");
        let (mut hall, mut dirty) = match fs::read(&path) {
            Ok(bytes) => (serde_json::from_slice::<Self>(&bytes)?, false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Self::defaults(c)?, true),
            Err(e) => return Err(e),
        };
        if hall.version != 1
            || hall.rows.len() != 10
            || !hall.rows.windows(2).all(|w| w[0].score >= w[1].score)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unsupported or invalid Hall of Fame",
            ));
        }
        match change {
            Change::Submit(id, row) if hall.submitted.insert(id.clone()) => {
                dirty = true;
                if let Some(index) = hall.rows.iter().position(|old| old.score <= row.score) {
                    hall.rows.insert(index, row);
                    hall.rows.pop();
                    hall.admission = Some(index + 1);
                }
            }
            Change::Reset => {
                hall.rows = Self::defaults(c)?.rows;
                dirty = true;
            }
            _ => {}
        }
        if dirty {
            let temp = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer_pretty(temp.as_file(), &hall)?;
            temp.as_file().sync_all()?;
            temp.persist(path)?;
        }
        Ok(hall)
    }
    pub fn submit(g: &GameState, c: &ContentRegistry, score: i64) -> io::Result<Self> {
        let e = &g.empires()[&g.player_empire()];
        let row = Row {
            campaign: Some(g.campaign_id().into()),
            ruler: e.ruler().to_owned(),
            race: e.race(c).name.clone(),
            difficulty: g.difficulty(),
            score,
        };
        Self::open(
            &super::audio::profile_dir(),
            c,
            Some((g.campaign_id(), row)),
        )
    }
    pub fn placement(&self, id: &str) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row.campaign.as_deref() == Some(id))
            .map(|i| i + 1)
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        a: &Art,
        c: &ContentRegistry,
        campaign: Option<&str>,
        animations: bool,
    ) -> bool {
        let placement = campaign.and_then(|id| self.placement(id));
        let modal = self.admission.is_some() || self.error.is_some();
        let mut close = false;
        let mut reset = false;
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let (page, rail) = stage(ui, a);
                picture(ui, &a.panels[&PanelArt::Hall], page.rect);
                let hit = ui.interact(page.rect, ui.id().with("leave ranking"), Sense::click());
                hit.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, "Return to main menu")
                });
                let mut detail = None;
                let mut on_rank = false;
                let pointer = ui.input(|i| i.pointer.hover_pos());
                for (i, row) in self.rows.iter().enumerate() {
                    let y = 131. + i as f32 * 29.;
                    let rank = page.area(139., y, 17., 23.);
                    let ruler = row.display_ruler(c, &a.ruler_names, i);
                    let description = format!(
                        "{}. {} / {} / {:?} / {}",
                        i + 1,
                        ruler,
                        row.race,
                        row.difficulty,
                        row.score
                    );
                    let rank_hit = plate(ui, rank, ("rank", i), &description);
                    on_rank |= pointer.is_some_and(|p| rank.contains(p));
                    if rank_hit.has_focus()
                        || pointer.is_some_and(|p| page.area(139., y, 363., 23.).contains(p))
                    {
                        detail = Some(description);
                    }
                    let mut color = Color32::from_rgb(235, 153, 49);
                    if placement == Some(i + 1) {
                        let pulse = if animations {
                            ctx.request_repaint_after(std::time::Duration::from_millis(100));
                            ((ui.input(|i| i.time) * 3.).sin() * 30. + 30.) as u8
                        } else {
                            40
                        };
                        color = Color32::from_rgb(255, 193 + pulse, 115 + pulse);
                    }
                    for (x, w, field, align) in [
                        (164., 118., ruler.to_owned(), Align::Min),
                        (292., 64., row.race.clone(), Align::Min),
                        (364., 84., format!("{:?}", row.difficulty), Align::Min),
                        (455., 46., row.score.to_string(), Align::Max),
                    ] {
                        let rect = page.area(x, y + 1., w, 21.);
                        let height = 15. * page.rect.height() / 480.;
                        let text = if x == 164. || x == 292. {
                            abbreviated(ui, a, &field, height * 0.76, rect.width())
                        } else {
                            field
                        };
                        a.fonts[3].paint_aligned(ui.painter(), rect, &text, height, color, align);
                    }
                }
                let hint = detail.unwrap_or_else(|| match (campaign, placement) {
                    (Some(_), Some(n)) => format!("Your campaign ranks {n} of 10"),
                    (Some(_), None) => "Your score is outside the top ten".into(),
                    _ => String::new(),
                });
                rail_text(ui, a, rail, 9., 512., &hint);
                let menu = metal_action(ui, a, rail.area(533., 4., 98., 24.), "Main menu", true);
                if !modal {
                    reset = ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::C));
                    close = fresh_key(ui, Key::Escape)
                        || !on_rank
                            && (fresh_key(ui, Key::Enter)
                                || hit.clicked_by(PointerButton::Primary)
                                    && ui.input(|i| i.pointer.primary_released()))
                        || menu.clicked();
                }
            });
        if let Some(error) = &self.error {
            if hall_notice(ctx, a, "Hall of Fame", error) {
                self.error = None;
            }
        } else if let Some(rank) = self.admission {
            let row = &self.rows[rank - 1];
            let heading = if rank == 1 {
                "New high score"
            } else {
                "Hall of Fame entry"
            };
            if hall_notice(
                ctx,
                a,
                heading,
                &format!("{} ranks {} with {} points.", row.ruler, rank, row.score),
            ) {
                self.admission = None;
            }
        } else if reset {
            let dir = super::audio::profile_dir();
            match Self::update(&dir, c, Change::Reset) {
                Ok(h) => *self = h,
                Err(e) => {
                    self.error = Some(format!("Reset {}: {e}", dir.join("hall.json").display()))
                }
            }
        }
        close
    }
}

fn hall_notice(ctx: &Context, a: &Art, title: &str, text: &str) -> bool {
    let notice = frame_dialog(ctx, a, "Hall notice", vec2(445., 275.), |ui, p| {
        super::endgame::dialog_text(ui, p, a, title, text);
        metal_action(ui, a, p.area(70., 183., 174., 27.), "Continue", true).activated()
            || fresh_key(ui, Key::Enter)
    });
    notice.inner || notice.should_close()
}

// Keep names readable in the narrow engraved cells. Hover or focus reveals the full row on the rail.
fn abbreviated(ui: &Ui, a: &Art, field: &str, height: f32, width: f32) -> String {
    let measure = |s: &str| {
        a.fonts[3].width(s, height).unwrap_or_else(|| {
            ui.painter()
                .layout_no_wrap(s.to_owned(), FontId::proportional(height), Color32::WHITE)
                .size()
                .x
        })
    };
    if measure(field) <= width {
        return field.to_owned();
    }
    let mut short = String::new();
    for ch in field.chars() {
        short.push(ch);
        if measure(&short) + measure("...") > width {
            short.pop();
            break;
        }
    }
    short.push_str("...");
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scores_tie_at_cutoff_then_reopen_without_replacing_an_unrelated_ruler() {
        let c =
            ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
                .unwrap();
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let initial = Hall::open(dir, &c, None).unwrap();
        let score = initial.rows[7].score;
        let slot = initial.rows.iter().position(|r| r.score <= score).unwrap();
        let row = |who: &str, total| Row {
            campaign: None,
            ruler: who.into(),
            race: "Human".into(),
            difficulty: Difficulty::Average,
            score: total,
        };
        Hall::open(dir, &c, Some(("first", row("First player", score)))).unwrap();
        let hall = Hall::open(dir, &c, Some(("second", row("Second player", score)))).unwrap();
        assert_eq!(
            (&*hall.rows[slot].ruler, &*hall.rows[slot + 1].ruler),
            ("Second player", "First player")
        );
        assert_eq!(hall.rows[0].score, initial.rows[0].score);
        let path = dir.join("hall.json");
        let before = fs::read(&path).unwrap();
        Hall::open(dir, &c, Some(("first", row("First player", score)))).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before);
        let cutoff = hall.rows[9].score;
        let hall = Hall::open(dir, &c, Some(("low", row("Low", cutoff - 1)))).unwrap();
        assert!(hall.rows.iter().all(|r| r.ruler != "Low"));
        let hall = Hall::open(dir, &c, Some(("tie", row("At cutoff", cutoff)))).unwrap();
        assert!(hall.rows.iter().any(|r| r.ruler == "At cutoff"));
        assert_eq!(
            hall.admission,
            hall.rows
                .iter()
                .position(|r| r.ruler == "At cutoff")
                .map(|i| i + 1)
        );
        let reset = Hall::update(dir, &c, Change::Reset).unwrap();
        assert_eq!(reset.submitted, hall.submitted);
        assert!(reset.rows.iter().all(|r| r.ruler != "At cutoff"));
        let unchanged = fs::read(&path).unwrap();
        assert!(Hall::open(&path, &c, None).is_err());
        assert_eq!(unchanged, fs::read(&path).unwrap());
        fs::write(&path, b"corrupt").unwrap();
        assert!(Hall::open(dir, &c, None).is_err());
        assert_eq!(fs::read(path).unwrap(), b"corrupt");
    }
}
