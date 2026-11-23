//! All writers lock the same companion file before reading and replacing the profile.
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
#[derive(Serialize, Deserialize)]
pub struct Hall {
    version: u32,
    rows: Vec<Row>,
    submitted: BTreeSet<String>,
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
            version: 1,
            rows,
            submitted: Default::default(),
        })
    }
    pub fn open(dir: &Path, c: &ContentRegistry, entry: Option<(&str, Row)>) -> io::Result<Self> {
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
        if let Some((id, row)) = entry
            && hall.submitted.insert(id.to_owned())
        {
            dirty = true;
            if let Some(index) = hall.rows.iter().position(|old| old.score <= row.score) {
                hall.rows.insert(index, row);
                hall.rows.pop();
            }
        }
        if dirty {
            let temp = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer_pretty(temp.as_file(), &hall)?;
            temp.as_file().sync_all()?;
            temp.persist(path)?;
        }
        Ok(hall)
    }
    pub fn submit(g: &GameState, c: &ContentRegistry) -> io::Result<Self> {
        let e = &g.empires()[&g.player_empire()];
        let row = Row {
            campaign: Some(g.campaign_id().into()),
            ruler: e.name.clone(),
            race: e.race(c).name.clone(),
            difficulty: g.difficulty(),
            score: g.game_score(c, e.id).total,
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
    pub fn show(&self, ui: &mut Ui) {
        ui.heading("Hall of Fame");
        ui.separator();
        Grid::new("ranking")
            .striped(true)
            .min_col_width(56.)
            .show(ui, |ui| {
                for title in ["Rank", "Ruler", "Race", "Difficulty", "Score"] {
                    ui.strong(title);
                }
                ui.end_row();
                for (i, row) in self.rows.iter().enumerate() {
                    ui.label((i + 1).to_string());
                    ui.label(&row.ruler);
                    ui.label(&row.race);
                    ui.label(format!("{:?}", row.difficulty));
                    ui.strong(row.score.to_string());
                    ui.end_row();
                }
            });
    }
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
        let unchanged = fs::read(&path).unwrap();
        assert!(Hall::open(&path, &c, None).is_err());
        assert_eq!(unchanged, fs::read(&path).unwrap());
        fs::write(&path, b"corrupt").unwrap();
        assert!(Hall::open(dir, &c, None).is_err());
        assert_eq!(fs::read(path).unwrap(), b"corrupt");
    }
}
