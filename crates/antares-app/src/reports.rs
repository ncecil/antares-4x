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
    installed: Option<(usize, Vec<String>)>,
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
    pub fn localize(
        &mut self,
        g: &GameState,
        c: &ContentRegistry,
        event: &TurnEvent,
        report: &Report,
    ) {
        self.text = report.display_message(c).replace(" · ", " - ");
        let colony = |id: &ColonyId| g.colonies().get(id).map(|col| col.name.clone());
        self.installed = (|| {
            Some(match event {
                TurnEvent::ArtifactDiscovery {
                    star_id, grants, ..
                } if !grants.is_empty() => (
                    136,
                    vec![
                        grants
                            .iter()
                            .filter_map(|id| c.techs().get(id))
                            .map(|t| t.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                        g.stars().get(star_id)?.name.clone(),
                    ],
                ),
                TurnEvent::Battle(b) if b.target.defender == g.player_empire() => (
                    68,
                    vec![
                        g.combatant_name(b.target.attacker).to_owned(),
                        g.battle_system(b.target).to_owned(),
                    ],
                ),
                TurnEvent::Battle(b) => (
                    69,
                    vec![
                        g.combatant_name(b.target.attacker).into(),
                        g.combatant_name(b.target.defender).into(),
                    ],
                ),
                TurnEvent::CrisisUpdate {
                    event_id, target, ..
                } => {
                    let place = match target {
                        Destination::System(id) => g.stars().get(id)?.name.clone(),
                        Destination::Colony(id) => colony(id)?,
                        _ => String::new(),
                    };
                    match event_id.as_str() {
                        "hyperspace_flux" => (113, vec![]),
                        "hyperspace_beast" => (114, vec![]),
                        "plague" | "comet" | "time_anomaly" | "population_boom"
                            if !place.is_empty() =>
                        {
                            (
                                match event_id.as_str() {
                                    "plague" => 102,
                                    "population_boom" => 103,
                                    "comet" => 104,
                                    _ => 128,
                                },
                                vec![place],
                            )
                        }
                        _ => return None,
                    }
                }
                TurnEvent::BuildingCompleted {
                    colony_id,
                    building_id,
                    ..
                } => (
                    82,
                    vec![
                        colony(colony_id)?,
                        c.buildings().get(building_id)?.name.clone(),
                    ],
                ),
                TurnEvent::ShipBuilt {
                    colony_id: Some(id),
                    ship_id,
                    ..
                } => (83, vec![colony(id)?, g.ships().get(ship_id)?.name.clone()]),
                TurnEvent::ShipRefitted {
                    colony: id, name, ..
                } => (84, vec![colony(id)?, name.clone()]),
                TurnEvent::ColonyReport {
                    colony: id, report, ..
                } => {
                    let name = colony(id)?;
                    match report {
                        ColonyReport::Freight(_) => (89, vec![name]),
                        ColonyReport::Arrival(_) => (97, vec!["1".into(), name]),
                        ColonyReport::Shortage { food, industry } if *food > 0 && *industry > 0 => {
                            (96, vec![name, food.to_string(), industry.to_string()])
                        }
                        ColonyReport::Shortage { food, .. } if *food > 0 => {
                            (94, vec![name, food.to_string()])
                        }
                        ColonyReport::Shortage { industry, .. } if *industry > 0 => {
                            (95, vec![name, industry.to_string()])
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            })
        })();
    }
    /// The caller has already resolved visibility for this player with Report::from_event.
    pub fn new(event: &TurnEvent, report: &Report, player: EmpireId) -> Option<Self> {
        use Priority::*;
        let priority = match event {
            TurnEvent::News { .. }
            | TurnEvent::TechResearched { .. }
            | TurnEvent::FleetArrived { .. }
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
                if b.ships
                    .iter()
                    .all(|s| s.fate == ShipFate::Holding && s.captured_from.is_none())
                    && b.lost_buildings.is_empty() =>
            {
                return None;
            }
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
            installed: None,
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
                a.panel(ui, PanelArt::TurnSummary, r);
                let area = p.area(17., 49., 332., 268.);
                let mut body = ui.new_child(UiBuilder::new().max_rect(area));
                body.set_clip_rect(body.clip_rect().intersect(area));
                let mut visit = None;
                let scroll = ScrollArea::vertical()
                    .id_salt("message rows")
                    .max_height(area.height())
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .vertical_scroll_offset(self.offset)
                    .show(&mut body, |ui| {
                        ui.spacing_mut().item_spacing.y = 6. * scale;
                        for (i, row) in self.rows.iter().enumerate() {
                            let localized = row.installed.as_ref().map(|(id, args)| {
                                let mut values = args.iter();
                                let mut chars = a.economy_labels[*id].chars().peekable();
                                let mut result = String::new();
                                while let Some(ch) = chars.next() {
                                    if ch == '%' && matches!(chars.peek(), Some('s' | 'd')) {
                                        chars.next();
                                        if let Some(v) = values.next() {
                                            result.push_str(v);
                                        }
                                    } else {
                                        result.push(ch);
                                    }
                                }
                                result
                            });
                            let text = localized.as_deref().unwrap_or(&row.text);
                            let font = &a.text.large;
                            let height = 13. * scale;
                            let step = 15. * scale;
                            let indent = 13. * scale;
                            let lines =
                                font.lines(ui.painter(), text, height, area.width() - indent);
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(area.width(), step * lines.len() as f32),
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
                                    text,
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
                            for (index, line) in lines.iter().enumerate() {
                                let bounds = Rect::from_min_size(
                                    rect.min + vec2(indent, index as f32 * step),
                                    vec2(rect.width() - indent, step),
                                );
                                if index == 0 {
                                    let marker = Rect::from_min_size(
                                        pos2(rect.left(), bounds.top()),
                                        vec2(indent, step),
                                    );
                                    font.paint_plain(
                                        ui.painter(),
                                        marker,
                                        "*",
                                        height,
                                        ink,
                                        Align::Min,
                                    );
                                }
                                font.paint_plain(
                                    ui.painter(),
                                    bounds,
                                    line,
                                    height,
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
    start: std::time::Instant,
    projection_start: f64,
    closing: Option<(f64, usize)>,
    portrait: Option<antares_assets::ScienceSequence<TextureHandle>>,
    film: Option<antares_assets::ScienceSequence<TextureHandle>>,
}
impl Discovery {
    pub fn new(ctx: &Context, a: &Art, tech: &Tech, race: &Race) -> Self {
        let portrait = race
            .original_index
            .filter(|_| !a.mod_portraits.contains_key(&race.id))
            .and_then(|n| {
                antares_assets::AssetAtlas::discovery_portrait(&a.data_dir, n)
                    .inspect_err(|e| eprintln!("Discovery scientist: {e}"))
                    .ok()
            })
            .map(|frames| Self::textures(ctx, "Discovery scientist", frames));
        let film = Self::load_film(ctx, a, tech);
        Self {
            start: std::time::Instant::now(),
            projection_start: 7. / 12.,
            closing: None,
            portrait,
            film,
        }
    }
    fn textures(
        ctx: &Context,
        name: &str,
        frames: antares_assets::ScienceSequence<antares_assets::RgbaImage>,
    ) -> antares_assets::ScienceSequence<TextureHandle> {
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
    }
    fn load_film(
        ctx: &Context,
        a: &Art,
        tech: &Tech,
    ) -> Option<antares_assets::ScienceSequence<TextureHandle>> {
        tech.application
            .and_then(|n| {
                antares_assets::AssetAtlas::discovery_film(&a.data_dir, n)
                    .inspect_err(|e| eprintln!("Discovery illustration: {e}"))
                    .ok()
                    .flatten()
            })
            .map(|frames| Self::textures(ctx, "Discovery projection", frames))
    }
    pub fn next_application(&mut self, ctx: &Context, a: &Art, tech: &Tech) {
        self.film = Self::load_film(ctx, a, tech);
        self.projection_start = self.start.elapsed().as_secs_f64() + 1. / 12.;
    }
    pub fn finish(&mut self, ctx: &Context, a: &Art, animations: bool) -> bool {
        if !animations || self.closing.is_some() {
            return true;
        }
        let now = self.start.elapsed().as_secs_f64();
        let tick = (now * 12.) as usize;
        self.closing = Some((now, a.science_cover.frame_index(tick.saturating_sub(5))));
        ctx.request_repaint();
        false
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
                let now = self.start.elapsed().as_secs_f64();
                let tick = (now * 12.) as usize;
                let closing_cover = self
                    .closing
                    .map(|(start, initial)| initial.checked_sub(((now - start) * 30.) as usize));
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
                if closing_cover == Some(None) {
                    return true;
                }
                picture(
                    ui,
                    a.science_machine.frame(if animations { tick } else { 0 }),
                    p.area(0., 0., 572., 372.),
                );
                if self.closing.is_none()
                    && (!animations || now >= self.projection_start)
                    && let Some(film) = &self.film
                {
                    picture(
                        ui,
                        film.frame(if animations {
                            ((now - self.projection_start) * 12.) as usize
                        } else {
                            0
                        }),
                        p.rect,
                    );
                }
                if animations {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
                let cover = if animations {
                    tick.saturating_sub(5)
                } else {
                    5
                };
                let (cover_image, bounds) = a
                    .science_cover
                    .frame(closing_cover.flatten().unwrap_or(cover));
                if !animations || tick >= 5 {
                    picture(ui, cover_image, p.area(0., 0., 407., 254.));
                }
                let text_ready = now >= self.projection_start && open >= 4;
                if (!animations || text_ready) && bounds.is_positive() {
                    let open_bounds = a.science_cover.frame(5).1;
                    if open_bounds.is_positive() {
                        let native = Rect::from_min_size(pos2(221., 45.), vec2(175., 195.));
                        let rect = emath::RectTransform::from_to(open_bounds, *bounds)
                            .transform_rect(native);
                        let area = p.area(rect.left(), rect.top(), rect.width(), rect.height());
                        let scale = area.height() / 195.;
                        let desc = tech.description.as_deref().or_else(|| {
                            tech.application
                                .and_then(|n| a.help_topics.get(usize::from(n)).map(String::as_str))
                        });
                        // Five settling pages precede the readable projection. Carry the room
                        // between discoveries, restarting just the new application's scan.
                        let reveal = self.projection_start.max(10. / 12.);
                        let stage = ((now - reveal) * 12.) as usize;
                        let stage = if animations && self.closing.is_none() {
                            stage.min(5)
                        } else {
                            5
                        };
                        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
                        child.set_clip_rect(area);
                        ScrollArea::vertical()
                            .id_salt(&tech.id)
                            .show(&mut child, |ui| {
                                let green = Color32::from_rgb(82, 224, 53);
                                for (message, font) in [
                                    (tech.name.as_str(), &a.text.emphasis),
                                    (desc.unwrap_or_default(), &a.text.body),
                                ] {
                                    let h = font.native_height() * scale;
                                    let lines =
                                        font.lines(ui.painter(), message, h, ui.available_width());
                                    for (i, line) in lines.iter().enumerate() {
                                        let (r, _) = ui.allocate_exact_size(
                                            vec2(ui.available_width(), h),
                                            Sense::hover(),
                                        );
                                        let shift = ((i * 7 + stage * 3) % 11) as f32 - 5.;
                                        font.paint_plain(
                                            ui.painter(),
                                            r.translate(vec2(
                                                shift * (5 - stage) as f32 * scale,
                                                0.,
                                            )),
                                            line,
                                            h,
                                            green,
                                            Align::Center,
                                        );
                                    }
                                }
                            });
                    }
                }
                if self.closing.is_some() {
                    return false;
                }
                if animations && tick < 6 {
                    let alpha = (4usize.saturating_sub(tick) * 51) as u8;
                    ui.painter()
                        .rect_filled(p.rect, 0., Color32::from_black_alpha(alpha));
                    return acknowledge(ui, ui.max_rect(), &tech.id, "Acknowledge discovery");
                }
                let title = c.research_field(&tech.id).map_or(&tech.name, |f| &f.name);
                let caption = a.discovery_caption.replace('\u{89}', title);
                let rect = p.area(145., 420., 380., 60.);
                let h = a.text.large.native_height() * p.rect.height() / 480.;
                if let Some(lines) = a.text.large.wrap(ui.painter(), &caption, h, rect.width()) {
                    for (i, line) in lines.iter().enumerate() {
                        a.text.large.paint(
                            ui.painter(),
                            Rect::from_min_size(
                                rect.min + vec2(0., i as f32 * h),
                                vec2(rect.width(), h),
                            ),
                            line,
                            h,
                            Color32::from_rgb(82, 224, 53),
                        );
                    }
                } else {
                    a.text
                        .large
                        .paint(ui.painter(), rect, &caption, h, Color32::LIGHT_GREEN);
                }
                acknowledge(ui, ui.max_rect(), &tech.id, "Acknowledge discovery")
            })
            .inner
    }
}

pub fn survey(ctx: &Context, a: &Art, g: &GameState, c: &ContentRegistry, star: StarId) -> bool {
    Modal::new("exploration report".into())
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let native = vec2(347., 273.);
            let scale =
                (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / native.x);
            let (rect, _) = ui.allocate_exact_size(native * scale, Sense::hover());
            let p = Panel::new(rect, native);
            a.chrome.orbital_window(
                ui,
                &p,
                &a.officer_labels[456].replace("%s", &g.stars()[&star].name),
            );
            let view = crate::inspector::orbital_view(
                ui,
                a,
                g,
                c,
                star,
                p.area(29., 59., 288., 154.),
                None,
            );
            for (area, survey) in &view.bodies {
                ui.interact(
                    *area,
                    ui.id().with(crate::inspector::world_key(survey.planet.id)),
                    Sense::focusable_noninteractive(),
                );
                if view.focus == Some(survey.planet.id) {
                    crate::inspector::survey_card(
                        ui,
                        p.area(13., 47., 321., 181.),
                        *area,
                        &crate::inspector::world_lines(g, c, survey),
                        scale,
                    );
                }
            }
            a.chrome.orbital_key(ui, &p, "CLOSE", "Close discovery")
                || crate::endgame::fresh_key(ui, Key::Enter)
                || crate::endgame::fresh_key(ui, Key::Escape)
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
