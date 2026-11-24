//! Session presentation preferences stay in the profile across both warm and cold loads.
use crate::{
    art::{Panel, PanelArt, picture, plate},
    management::{PointerEnter, field, metal_action},
    *,
};
use antares_sim::{ColonyReport, EmpireId, ShipFate, TurnEvent};
use serde::{Deserialize, Serialize};
use std::{fs, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub summary: bool,
    pub wait: bool,
    enemy_moves: bool,
    pub expanding: bool,
    pub select_ships: bool,
    pub animations: bool,
    pub select_colony: bool,
    pub relocation: bool,
    pub gnn: bool,
    pub delete_products: bool,
    pub autosave: bool,
    pub serious: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            summary: true,
            wait: true,
            enemy_moves: false,
            expanding: false,
            select_ships: false,
            animations: true,
            select_colony: false,
            relocation: false,
            gnn: true,
            delete_products: false,
            autosave: true,
            serious: false,
        }
    }
}
impl Preferences {
    pub fn read() -> io::Result<Self> {
        match fs::read(audio::profile_dir().join("settings.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn write(&self) -> io::Result<()> {
        let dir = audio::profile_dir();
        fs::create_dir_all(&dir)?;
        let file = tempfile::NamedTempFile::new_in(&dir)?;
        serde_json::to_writer_pretty(file.as_file(), self)?;
        file.as_file().sync_all()?;
        file.persist(dir.join("settings.json"))?;
        Ok(())
    }
    pub fn autosave_due(&self, turn: u32) -> bool {
        self.autosave && turn.saturating_sub(1).is_multiple_of(4)
    }
    pub fn qualifies(&self, events: &[TurnEvent], player: EmpireId) -> bool {
        self.summary
            && (!self.serious
                || events.iter().any(|e| match e {
                    TurnEvent::ColonyReport { owner, report, .. } => {
                        *owner == player
                            && matches!(
                                report,
                                ColonyReport::Shortage { food: 1.., .. }
                                    | ColonyReport::Loss(_)
                                    | ColonyReport::TransitLoss(_)
                                    | ColonyReport::Disposal { .. }
                            )
                    }
                    TurnEvent::Occupation {
                        previous, owner, ..
                    } => *previous == player && *owner != player,
                    TurnEvent::Battle(report) => report.ships.iter().any(|s| {
                        s.owner == player && s.fate == ShipFate::Destroyed
                            || s.captured_from == Some(player)
                    }),
                    _ => false,
                }))
    }
    pub fn screen(
        &mut self,
        ctx: &Context,
        a: &Art,
        initiative: &mut bool,
        tactical: bool,
    ) -> (bool, bool, bool) {
        let mut accept = false;
        let mut audio = false;
        let switches = [
            (
                "Turn summary",
                &mut self.summary,
                "Open the summary automatically when reports qualify.",
            ),
            (
                "Wait at end of turn",
                &mut self.wait,
                "Wait for another Turn order after a quiet turn.",
            ),
            (
                "Enemy moves",
                &mut self.enemy_moves,
                "Remember the classic setting. The original has no known movement display consumer.",
            ),
            (
                "Expanding help",
                &mut self.expanding,
                "Animate the opening fleet window.",
            ),
            (
                "Auto select ships",
                &mut self.select_ships,
                "Select available ships when opening your orbiting fleet.",
            ),
            (
                "Animations",
                &mut self.animations,
                "Animate illustrated report scenes.",
            ),
            (
                "Auto select colony",
                &mut self.select_colony,
                "Open the remembered owned colony when selecting its system.",
            ),
            (
                "Relocation lines",
                &mut self.relocation,
                "Show your colonies’ ship relocation links on the galaxy map.",
            ),
            (
                "Galactic News Network",
                &mut self.gnn,
                "Show the broadcast studio for ordinary news.",
            ),
            (
                "Auto delete products",
                &mut self.delete_products,
                "Remove blocking ongoing projects when accepting a construction queue.",
            ),
            (
                "Auto save",
                &mut self.autosave,
                "Write the Continue checkpoint before every fourth stardate increment.",
            ),
            (
                "Serious reports",
                &mut self.serious,
                "Only open Summary automatically for a serious report. Show all its rows.",
            ),
            (
                "Ship initiative",
                initiative,
                "Order ships by initiative in tactical combat.",
            ),
        ];
        let modal = Modal::new("campaign preferences".into())
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let size = vec2(279., 378.);
                let scale = (ctx.screen_rect().height() / 480.).clamp(1., 1.8);
                let (r, _) = ui.allocate_exact_size(size * scale, Sense::hover());
                let p = Panel::new(r, size);
                picture(ui, &a.panels[&PanelArt::GameSettings], r);
                for (i, (label, value, help)) in switches.into_iter().enumerate() {
                    let y = 41. + 17. * i as f32;
                    let area = p.area(26., y - 1., 226., 16.);
                    let mut row = ui.new_child(UiBuilder::new().max_rect(area));
                    if i == 12 && !tactical {
                        row.disable();
                    }
                    let hit = plate(&mut row, area, label, label).on_hover_text(help);
                    picture(
                        ui,
                        &a.session_keys[0][usize::from(*value)],
                        p.area(26., y, 22., 12.),
                    );
                    let text = p.area(51., y, 196., 14.);
                    let color = if row.is_enabled() {
                        Color32::WHITE
                    } else {
                        art::MUTED
                    };
                    a.fonts[1].paint_aligned(
                        ui.painter(),
                        text,
                        label,
                        text.height(),
                        color,
                        Align::Min,
                    );
                    if hit.activated() {
                        *value = !*value;
                    }
                }
                audio = metal_action(ui, a, p.area(71., 280., 137., 22.), "Audio output…", true)
                    .activated();
                accept = field(
                    ui,
                    p,
                    [97., 338.],
                    &a.session_keys[1],
                    "Accept settings",
                    false,
                    true,
                )
                .activated()
                    || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::A));
            });
        (accept, modal.should_close(), audio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antares_sim::ColonyId;

    #[test]
    fn serious_reports_gate_the_popup_by_owner_and_food_shortage() {
        let player = EmpireId(0);
        let event = |owner, food| TurnEvent::ColonyReport {
            turn: 9,
            owner,
            colony: ColonyId(0),
            report: ColonyReport::Shortage { food, industry: 2 },
        };
        let events = [event(player, 0), event(EmpireId(1), 1)];
        let mut prefs = Preferences::default();
        assert!(prefs.qualifies(&events, player));
        prefs.serious = true;
        assert!(!prefs.qualifies(&events, player));
        assert!(prefs.qualifies(&[event(player, 1)], player));
        prefs.summary = false;
        assert!(!prefs.qualifies(&[event(player, 1)], player));
    }

    #[test]
    fn autosave_uses_the_stardate_before_advancing() {
        let mut prefs = Preferences::default();
        let due = (1..=12)
            .filter(|turn| prefs.autosave_due(*turn))
            .collect::<Vec<_>>();
        assert_eq!(due, [1, 5, 9]);
        prefs.autosave = false;
        assert!(!prefs.autosave_due(5));
    }
}
