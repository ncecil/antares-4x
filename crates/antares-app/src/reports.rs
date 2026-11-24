//! Automatic turn reports keep their own rows while the player visits a colony.
//! The longer-lived Info archive can also navigate to ships and foreign governments.
use crate::{
    art::*,
    management::{PointerEnter, field},
    preferences::Preferences,
};
use antares_sim::*;
use eframe::egui::*;

pub struct Row {
    text: String,
    colony: Option<ColonyId>,
    priority: Priority,
}
#[derive(PartialEq)]
enum Priority {
    Quiet,
    Ordinary,
    Serious,
}

impl Row {
    /// The caller has already resolved visibility for this player with Report::from_event.
    pub fn new(event: &TurnEvent, report: &Report, player: EmpireId) -> Option<Self> {
        use Priority::*;
        let priority = match event {
            TurnEvent::News { .. }
            | TurnEvent::TechResearched { .. }
            | TurnEvent::StarExplored { .. }
            | TurnEvent::HyperAdvanced { .. } => return None,
            TurnEvent::CrisisUpdate { .. } => Quiet,
            TurnEvent::BeastActivity { victim, .. } => {
                if victim.is_some_and(|(owner, _)| owner == player) {
                    Serious
                } else {
                    Quiet
                }
            }
            TurnEvent::Diplomatic {
                initiator: Some(actor),
                ..
            } if *actor == player => Quiet,
            TurnEvent::ColonyReport {
                report:
                    ColonyReport::Shortage { food: 1.., .. }
                    | ColonyReport::Loss(_)
                    | ColonyReport::TransitLoss(_)
                    | ColonyReport::Disposal { .. },
                ..
            } => Serious,
            TurnEvent::Occupation {
                alert: Some(OccupationAlert::Rebellion(owner) | OccupationAlert::ColonyLost(owner)),
                ..
            } if *owner == player => Serious,
            TurnEvent::Battle(b)
                if b.ships.iter().any(|s| {
                    (s.owner == player && s.fate == ShipFate::Destroyed)
                        || s.captured_from == Some(player)
                }) =>
            {
                Serious
            }
            _ => Ordinary,
        };
        let colony = match event {
            TurnEvent::ShipBuilt { colony_id, .. } => *colony_id,
            TurnEvent::ShipRefitted { colony, .. } => Some(*colony),
            TurnEvent::ColonyReport {
                report: ColonyReport::Disposal { .. },
                ..
            } => None,
            _ => match report.target {
                Destination::Colony(id) => Some(id),
                _ => None,
            },
        };
        Some(Self {
            text: report.message.replace(" · ", " - "),
            colony,
            priority,
        })
    }
}
#[derive(Default)]
pub struct Summary {
    pub rows: Vec<Row>,
    selected: usize,
    offset: f32,
}
#[derive(Clone, Copy)]
pub enum Action {
    Close,
    Visit(ColonyId),
}
impl Summary {
    pub fn qualifies(&self, prefs: &Preferences) -> bool {
        prefs.summary
            && self.rows.iter().any(|row| match row.priority {
                Priority::Ordinary => !prefs.serious,
                Priority::Serious => true,
                Priority::Quiet => false,
            })
    }

    pub fn show(&mut self, ctx: &Context, a: &Art, g: &GameState) -> Option<Action> {
        let modal = Modal::new("turn summary".into())
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha(35))
            .show(ctx, |ui| {
                let scale =
                    (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / 405.);
                let native = a.panels[&PanelArt::TurnSummary].size_vec2();
                let (r, _) = ui.allocate_exact_size(native * scale, Sense::hover());
                let p = Panel::new(r, native);
                picture(ui, &a.panels[&PanelArt::TurnSummary], r);
                let area = p.area(17., 49., 332., 268.);
                let mut body = ui.new_child(UiBuilder::new().max_rect(area));
                let mut visit = None;
                let scroll = ScrollArea::vertical()
                    .id_salt("message rows")
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .vertical_scroll_offset(self.offset)
                    .show(&mut body, |ui| {
                        ui.spacing_mut().item_spacing.y = 6. * scale;
                        for (i, row) in self.rows.iter().enumerate() {
                            let color = Color32::WHITE;
                            let font = FontId::proportional(15. * scale);
                            let galley = ui.painter().layout(
                                row.text.clone(),
                                font,
                                color,
                                area.width() - 16. * scale,
                            );
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(area.width(), galley.size().y),
                                Sense::hover(),
                            );
                            let hit = ui.interact(rect, ui.id().with(i), Sense::click());
                            let colony = row.colony.filter(|id| {
                                g.colonies()
                                    .get(id)
                                    .is_some_and(|c| c.owner == g.player_empire() && !c.outpost)
                            });
                            hit.widget_info(|| {
                                WidgetInfo::labeled(
                                    if colony.is_some() {
                                        WidgetType::Button
                                    } else {
                                        WidgetType::Label
                                    },
                                    true,
                                    &row.text,
                                )
                            });
                            if hit.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO)
                                || hit.has_focus()
                                || hit.clicked()
                            {
                                self.selected = i;
                            }
                            let ink = if self.selected == i {
                                Color32::from_rgb(144, 228, 108)
                            } else {
                                Color32::from_rgb(103, 169, 83)
                            };
                            let at = rect.min + vec2(6., 9.) * scale;
                            ui.painter().circle_filled(at, 2.6 * scale, ink);
                            for line in &galley.rows {
                                let bounds = Rect::from_min_size(
                                    rect.min + vec2(16. * scale, line.rect.top()),
                                    vec2(rect.width() - 16. * scale, line.rect.height()),
                                );
                                a.fonts[3].paint_aligned(
                                    ui.painter(),
                                    bounds,
                                    line.text().trim_end(),
                                    13. * scale,
                                    ink,
                                    Align::Min,
                                );
                            }
                            if let Some(id) = colony {
                                let hit = hit.on_hover_cursor(CursorIcon::PointingHand);
                                if hit.activated() {
                                    self.selected = i;
                                    visit = Some(id);
                                }
                            }
                        }
                    });
                let max = (scroll.content_size.y - scroll.inner_rect.height()).max(0.);
                self.offset = scroll.state.offset.y.clamp(0., max);
                for (i, y) in [44., 302.].into_iter().enumerate() {
                    let up = i == 0;
                    let enabled = if up {
                        self.offset > 0.5
                    } else {
                        self.offset + 0.5 < max
                    };
                    if field(
                        ui,
                        p,
                        [357., y],
                        &a.report_keys[i],
                        if up {
                            "Previous reports"
                        } else {
                            "Next reports"
                        },
                        false,
                        enabled,
                    )
                    .activated()
                        || enabled
                            && ui.input(|v| {
                                v.key_pressed(if up { Key::PageUp } else { Key::PageDown })
                            })
                    {
                        self.offset = (self.offset + area.height() * if up { -1. } else { 1. })
                            .clamp(0., max);
                    }
                }
                if field(
                    ui,
                    p,
                    [158., 323.],
                    &a.report_keys[2],
                    "Close turn summary",
                    false,
                    true,
                )
                .activated()
                {
                    Some(Action::Close)
                } else {
                    visit.map(Action::Visit)
                }
            });
        modal
            .inner
            .or_else(|| modal.should_close().then_some(Action::Close))
    }
}

/// A matching primary release or a fresh Enter activates one report. Space is the map's Turn key.
pub fn acknowledge(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, label: &str) -> bool {
    let hit = ui.interact(rect, ui.id().with(id), Sense::click());
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    hit.clicked_by(PointerButton::Primary) && ui.input(|i| i.pointer.primary_released())
        || (hit.hovered() || hit.has_focus())
            && ui.input(|i| {
                !i.pointer.any_down()
                    && i.events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Key {
                                key: Key::Enter,
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
            })
}

pub struct Discovery {
    start: f64,
    portrait: Option<antares_assets::ScienceSequence<TextureHandle>>,
    film: Option<antares_assets::ScienceSequence<TextureHandle>>,
}
impl Discovery {
    pub fn new(ctx: &Context, a: &Art, tech: &Tech, race: &Race) -> Self {
        let textures =
            |name, frames: antares_assets::ScienceSequence<antares_assets::RgbaImage>| {
                frames.map(|img| {
                    ctx.load_texture(
                        name,
                        ColorImage::from_rgba_unmultiplied(
                            [img.width as usize, img.height as usize],
                            &img.pixels,
                        ),
                        TextureOptions::NEAREST,
                    )
                })
            };
        let portrait = race
            .original_index
            .filter(|_| !a.mod_portraits.contains_key(&race.id))
            .and_then(|n| {
                antares_assets::AssetAtlas::discovery_portrait(&a.data_dir, n)
                    .inspect_err(|e| eprintln!("Discovery scientist: {e}"))
                    .ok()
            })
            .map(|frames| textures("Discovery scientist", frames));
        let film = tech
            .application
            .and_then(|n| {
                antares_assets::AssetAtlas::discovery_film(&a.data_dir, n)
                    .inspect_err(|e| eprintln!("Discovery illustration: {e}"))
                    .ok()
                    .flatten()
            })
            .map(|frames| textures("Discovery projection", frames));
        Self {
            start: ctx.input(|i| i.time),
            portrait,
            film,
        }
    }
    pub fn show(
        &self,
        ctx: &Context,
        a: &Art,
        g: &GameState,
        c: &ContentRegistry,
        tech: &Tech,
        animations: bool,
    ) -> bool {
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = Panel::scene(ui);
                ui.painter().rect_filled(ui.max_rect(), 0., Color32::BLACK);
                let race = g.empires()[&g.player_empire()].race(c);
                let tick = ((ui.input(|i| i.time) - self.start) * 12.) as usize;
                // Five entry lighting steps and one preparation frame precede the
                // opening cover. Each installed layer then follows its own restart.
                let open = tick.saturating_sub(6);
                if let Some(img) = a.mod_portraits.get(&race.id) {
                    fitted(ui, img, p.area(0., 15., 208., 410.));
                } else if let Some(frames) = &self.portrait {
                    picture(
                        ui,
                        frames.frame(if animations {
                            tick.saturating_sub(4)
                        } else {
                            18
                        }),
                        p.rect,
                    );
                } else if let Some(img) = race.original_index.and_then(|n| a.scientists.get(n)) {
                    picture(ui, img, p.rect);
                }
                picture(
                    ui,
                    a.science_machine.frame(if animations { tick } else { 0 }),
                    p.area(0., 0., 572., 372.),
                );
                if (!animations || open >= 1)
                    && let Some(film) = &self.film
                {
                    picture(
                        ui,
                        film.frame(if animations { open - 1 } else { 0 }),
                        p.rect,
                    );
                }
                if animations {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
                if !animations || tick >= 5 {
                    let cover = if animations {
                        tick.saturating_sub(5)
                    } else {
                        5
                    };
                    picture(ui, a.science_cover.frame(cover), p.area(0., 0., 407., 254.));
                }
                if !animations || open >= 4 {
                    let area = p.area(221., 45., 175., 195.);
                    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
                    ScrollArea::vertical()
                        .id_salt(&tech.id)
                        .show(&mut child, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(&tech.name)
                                        .strong()
                                        .size(16. * p.rect.height() / 480.)
                                        .color(Color32::LIGHT_GREEN),
                                );
                                let desc = tech.description.as_deref().or_else(|| {
                                    tech.application.and_then(|n| {
                                        a.help_topics.get(usize::from(n)).map(String::as_str)
                                    })
                                });
                                if let Some(desc) = desc {
                                    ui.label(
                                        RichText::new(desc)
                                            .size(13. * p.rect.height() / 480.)
                                            .color(Color32::LIGHT_GREEN),
                                    );
                                }
                            });
                        });
                }
                let title = c.research_field(&tech.id).map_or(&tech.name, |f| &f.name);
                let caption = format!("Research completed in {title}");
                a.fonts[3].paint(
                    ui.painter(),
                    p.area(110., 414., 420., 45.),
                    &caption,
                    p.rect.height() * 0.039,
                    Color32::LIGHT_GREEN,
                );
                acknowledge(ui, ui.max_rect(), &tech.id, "Acknowledge discovery")
            })
            .inner
    }
}

pub fn survey(ctx: &Context, a: &Art, g: &GameState, star: StarId) -> bool {
    Modal::new("exploration report".into())
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let scale = ctx.screen_rect().height() / 480.;
            let native = vec2(347., 273.);
            let (rect, _) = ui.allocate_exact_size(native * scale, Sense::hover());
            let p = Panel::new(rect, native);
            picture(ui, &a.panels[&PanelArt::System], rect);
            a.fonts[3].paint(
                ui.painter(),
                p.area(10., 7., 327., 28.),
                &format!("Discovered {}", g.stars()[&star].name),
                17. * scale,
                Color32::LIGHT_BLUE,
            );
            crate::inspector::orbital_view(ui, a, g, star, p.area(29., 59., 288., 154.), scale);
            picture(ui, &a.system_close[0], p.area(263., 236., 67., 23.));
            acknowledge(ui, rect, star, "Acknowledge system discovery")
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serious_and_quiet_reports_gate_the_whole_list() {
        let player = EmpireId(0);
        let other = EmpireId(1);
        let report = Report {
            incursion: false,
            scene: None,
            turn: 9,
            message: "Status".into(),
            target: Destination::Colony(ColonyId(7)),
        };
        let mut prefs = Preferences::default();
        let mut summary = Summary::default();
        let beast = |victim| TurnEvent::BeastActivity {
            observer: player,
            victim,
            message: String::new(),
        };
        for event in [
            TurnEvent::CrisisUpdate {
                observer: player,
                event_id: "plague".into(),
                target: report.target,
                message: String::new(),
            },
            beast(None),
            beast(Some((other, ShipId(3)))),
            TurnEvent::Diplomatic {
                observer: player,
                other,
                initiator: Some(player),
                message: String::new(),
            },
        ] {
            summary
                .rows
                .push(Row::new(&event, &report, player).unwrap());
            assert!(!summary.qualifies(&prefs));
        }
        let diplomacy = TurnEvent::Diplomatic {
            observer: player,
            other,
            initiator: Some(other),
            message: String::new(),
        };
        summary
            .rows
            .push(Row::new(&diplomacy, &report, player).unwrap());
        assert!(summary.qualifies(&prefs));
        prefs.serious = true;
        assert!(!summary.qualifies(&prefs));
        summary
            .rows
            .push(Row::new(&beast(Some((player, ShipId(1)))), &report, player).unwrap());
        assert!(summary.qualifies(&prefs));
        assert_eq!(summary.rows.len(), 6);
        prefs.summary = false;
        assert!(!summary.qualifies(&prefs));
    }
}
