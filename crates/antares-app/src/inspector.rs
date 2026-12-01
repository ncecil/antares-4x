use super::{
    art::*,
    map::{StarMap, WorldOrder},
};
use antares_sim::*;
use eframe::egui::*;

pub enum WorldAction {
    Enter(ColonyId),
    Inspect(String),
    Prospects(PlanetId),
    Order(PlayerCommand),
    Fleet(FleetId),
    Close,
}

pub(crate) fn mineral_label(richness: MineralRichness) -> &'static str {
    match richness {
        MineralRichness::UltraPoor => "Ultra Poor",
        MineralRichness::Poor => "Poor",
        MineralRichness::Abundant => "Abundant",
        MineralRichness::Rich => "Rich",
        MineralRichness::UltraRich => "Ultra Rich",
    }
}

fn surveyed_colony<'g>(
    g: &'g GameState,
    c: &ContentRegistry,
    survey: &Survey,
) -> Option<&'g Colony> {
    let viewer = g.player_empire();
    survey
        .planet
        .colony_id
        .and_then(|id| g.colonies().get(&id))
        .filter(|col| {
            Some(col.owner) == survey.owner
                && !col.outpost
                && (col.owner == viewer
                    || g.observes_system(viewer, survey.planet.star_id)
                    || g.lore(c, viewer))
        })
}

pub fn world_lines(g: &GameState, c: &ContentRegistry, survey: &Survey) -> Vec<String> {
    let p = &survey.planet;
    let viewer = g.player_empire();

    let owner = survey
        .owner
        .map(|o| format!(" ({})", g.combatant_name(o)))
        .unwrap_or_default();
    let mut lines = vec![format!("{}{owner}", g.planet_name(p.id, false))];
    if survey.outpost {
        lines[0].push_str(" Outpost");
    }
    if p.body != Body::Planet {
        lines.clear();
        lines.push(
            if p.body == Body::GasGiant {
                "Gas giant"
            } else {
                "Asteroid belt"
            }
            .into(),
        );
        return lines;
    }
    let colony = surveyed_colony(g, c, survey);
    let climate = colony.map_or(p.climate, |col| g.effective_climate(col));
    lines.push(format!("{:?}, {:?}", p.size, climate));
    if let Some(col) = colony {
        if let Ok(y) = g.colony_yields(c, col.id) {
            lines.push(format!("{}/{} pop", col.population(), y.max_population));
        }
    } else if survey.owner.is_none() || survey.outpost {
        let race = g.empires()[&viewer].race(c);
        let pop = p.capacity(race.aquatic, race.tolerant, race.subterranean, p.climate)
            + 5 * u32::from(
                g.empires()[&viewer]
                    .known_techs
                    .contains("advanced_city_planning"),
            );
        lines.push(format!("{pop} Max Population"));
    }
    lines.push(if p.gravity == Gravity::Normal {
        mineral_label(p.richness).into()
    } else {
        format!("{}, {:?} G", mineral_label(p.richness), p.gravity)
    });
    if let Some(col) = colony {
        for product in [41, 40, 8, 26, 27, 42, 47] {
            if let Some(building) = col
                .buildings
                .iter()
                .filter_map(|key| c.buildings().get(key))
                .find(|b| b.original_product == Some(product))
            {
                lines.push(building.name.clone());
            }
        }
    }
    if !matches!(p.special, Special::None | Special::Orion) {
        lines.push(format!("{:?}", p.special));
    }
    lines
}

pub fn survey_card(ui: &Ui, bounds: Rect, body: Rect, lines: &[String], scale: f32) {
    let p = ui
        .painter()
        .with_clip_rect(bounds.intersect(ui.clip_rect()));
    let pad = 4. * scale;
    let line_height = (13.8 * scale).min((bounds.height() - 2. * pad) / lines.len().max(1) as f32);
    let mut rows = Vec::with_capacity(lines.len());
    for (i, text) in lines.iter().enumerate() {
        use crate::lettering::{EMPHASIS, Face, READOUT};
        let (face, size, ink) = if i == 0 {
            (Face::Emphasis, 1.12, EMPHASIS)
        } else {
            (Face::Body, 1.10, READOUT)
        };
        let layout = |h| p.layout_no_wrap(text.clone(), face.font(h * size), ink);
        let mut row = layout(line_height * 0.86);
        let max_width = bounds.width() - 2. * pad;
        if row.size().x > max_width {
            row = layout(line_height * 0.86 * max_width / row.size().x);
        }
        rows.push(row);
    }
    let width = rows.iter().map(|r| r.size().x).fold(0_f32, f32::max) + 2. * pad;
    let size = vec2(width, line_height * rows.len() as f32 + 2. * pad);
    let mut card = Rect::from_min_size(bounds.min, size);
    if card.intersects(body) {
        card = Rect::from_min_size(bounds.right_top() - vec2(width, 0.), size);
    }
    p.rect_filled(card, 2., Color32::from_rgba_unmultiplied(7, 14, 22, 242));
    p.rect_stroke(
        card,
        2.,
        Stroke::new(scale, Color32::from_rgb(84, 110, 134)),
        StrokeKind::Inside,
    );
    for (i, row) in rows.into_iter().enumerate() {
        let pos = card.min
            + vec2(
                pad,
                pad + (i as f32 + 0.5) * line_height - row.size().y * 0.5,
            );
        p.galley(pos, row, Color32::WHITE);
    }
}

pub fn system(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    map: &mut StarMap,
) -> Option<WorldAction> {
    let id = map.star?;
    let viewer = g.player_empire();
    let viewport = ui.max_rect();
    let unit = (viewport.height() / 420.).min(viewport.width() / 537.);
    let space = Rect::from_min_max(
        viewport.min + vec2(10., 22.) * unit,
        viewport.max - vec2(10., 4.) * unit,
    );
    let scale = unit.min(space.width() / 347.).min(space.height() / 273.);
    let size = vec2(347., 273.) * scale;
    let maximum = (space.max - size).max(space.min);
    let default = pos2(
        if map.star_screen.x < space.center().x {
            maximum.x
        } else {
            space.left()
        },
        if map.star_screen.y < space.center().y {
            maximum.y
        } else {
            space.top()
        },
    );
    let origin = map
        .system_window
        .filter(|(s, _)| *s == id)
        .map_or(default, |(_, pos)| pos)
        .clamp(space.min, maximum);
    let mut p = Panel::new(Rect::from_min_size(origin, size), vec2(347., 273.));
    ui.interact(
        p.rect,
        ui.id().with("system panel"),
        Sense::click_and_drag(),
    );
    let title = ui.interact(
        p.area(9., 5., 329., 32.),
        ui.id().with("system title"),
        Sense::drag(),
    );
    let origin = (origin + title.drag_delta()).clamp(space.min, maximum);
    map.system_window = Some((id, origin));
    p.rect = Rect::from_min_size(origin, size);
    map.popup_rect = Some(p.rect);
    let title = g.star_name(c, viewer, id).map_or_else(
        || a.system_labels[363].clone(),
        |s| a.system_labels[362].replace("%s", s),
    );
    a.chrome.orbital_window(ui, &p, &title);
    if a.chrome.orbital_key(ui, &p, "CLOSE", "Close system") {
        map.star = None;
        map.world_order = None;
        return Some(WorldAction::Close);
    }
    if let Some(order) = &map.world_order {
        crate::chrome::orbital::legend(
            ui,
            p.area(9., 235., 245., 26.),
            match order {
                WorldOrder::Unload(..) => "Select a colony for these marines",
            },
            13. * scale,
            AMBER,
        );
    }
    let ring = p.area(29., 59., 288., 154.);
    if g.charted(viewer, id) {
        let view = orbital_view(ui, a, g, c, id, ring, map.remembered.get(&id).copied());
        let mut hover = None;
        let mut action = None;
        for (area, survey) in &view.bodies {
            let planet = &survey.planet;
            let resp = ui.interact(*area, ui.id().with(world_key(planet.id)), Sense::click());
            let hovering = resp.hovered()
                && resp.hover_pos().is_some_and(|pos| {
                    ((pos - area.center()) / (area.size() * 0.5)).length_sq() <= 1.
                });
            if hovering {
                crate::feedback::hover(&resp, &format!("Planet {}", planet.id.0));
            }
            if view.focus == Some(planet.id) {
                crate::chrome::orbital::reticle(ui, *area, scale);
                if hovering || resp.has_focus() {
                    let mut lines = world_lines(g, c, survey);
                    if map.world_order.is_some() {
                        lines.push("Click to order unloading here".into());
                    } else if survey.owner == Some(viewer) && !survey.outpost {
                        lines.push("Click to manage colony".into());
                    }
                    lines.push("Right-click for details".into());
                    hover = Some((*area, lines));
                }
            }
            if (hovering || resp.has_focus() && resp.interact_pointer_pos().is_none())
                && (resp.clicked() || resp.secondary_clicked())
            {
                let lines = world_lines(g, c, survey);
                map.remembered.insert(id, planet.id);
                action = Some(if resp.secondary_clicked() {
                    WorldAction::Inspect(lines.join("\n"))
                } else if let Some(order) = &map.world_order {
                    WorldAction::Order(match order {
                        WorldOrder::Unload(fleet, ships) => PlayerCommand::UnloadTransports {
                            fleet: *fleet,
                            ships: ships.clone(),
                            target: planet.id,
                        },
                    })
                } else if let Some(col) = planet
                    .colony_id
                    .filter(|_| survey.owner == Some(viewer) && !survey.outpost)
                {
                    WorldAction::Enter(col)
                } else if (survey.owner.is_none() || survey.outpost && survey.owner == Some(viewer))
                    && g.ships().values().any(|s| {
                        s.owner == viewer
                            && survey.eligible(viewer, s.hull_id == "outpost_ship")
                            && (s.hull_id == "outpost_ship" || c.hulls()[&s.hull_id].can_colonize)
                    })
                {
                    WorldAction::Prospects(planet.id)
                } else {
                    WorldAction::Inspect(lines.join("\n"))
                });
            }
        }
        if let Some((area, lines)) = hover {
            survey_card(ui, p.area(13., 47., 321., 181.), area, &lines, scale);
        }
        if action.is_some() {
            return action;
        }
    } else {
        let desc = &a.system_labels[15 + g.stars()[&id].class as usize];
        let h = 14. * scale;
        let painter = ui.painter().with_clip_rect(ring.intersect(ui.clip_rect()));
        let mut job = eframe::egui::text::LayoutJob::simple(
            desc.clone(),
            FontId::proportional(h),
            Color32::LIGHT_BLUE,
            ring.width(),
        );
        job.halign = Align::Center;
        let lines = ui.fonts(|f| f.layout_job(job));
        painter.galley(
            ring.center() - vec2(0., lines.size().y * 0.5),
            lines,
            Color32::LIGHT_BLUE,
        );
        return None;
    }
    if map.world_order.is_some() {
        return None;
    }
    let mut opened = None;
    let mut dock_label = None;
    let dock = p.area(9., 238., 251., 27.);
    ui.scope_builder(UiBuilder::new().max_rect(dock), |ui| {
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for f in g.fleets().values().filter(|f| {
                    f.location == FleetLocation::Orbiting(id)
                        && !g.detected_ships(c, g.player_empire(), f).is_empty()
                }) {
                    let (rect, hit) =
                        ui.allocate_exact_size(vec2(29., 22.) * scale, Sense::click());
                    fitted(
                        ui,
                        a.fleet_marker(g.empires()[&f.owner].color_rgb, 3),
                        rect.shrink(2. * scale),
                    );
                    if hit.hovered() {
                        let mut counts = std::collections::BTreeMap::new();
                        for ship in g.detected_ships(c, viewer, f) {
                            *counts
                                .entry(&c.hulls()[&g.ships()[&ship].hull_id].hull_class)
                                .or_insert(0) += 1;
                        }
                        let mut lines = vec![format!("{} Fleet", g.combatant_name(f.owner))];
                        lines.extend(counts.into_iter().map(|(class, n)| format!("{n} {class}")));
                        dock_label = Some((rect, lines));
                    }
                    if hit.clicked() {
                        opened = Some(WorldAction::Fleet(f.id));
                    }
                }
            });
        });
    });
    if let Some((at, lines)) = dock_label {
        survey_card(ui, p.area(13., 47., 321., 181.), at, &lines, scale);
    }
    opened
}

#[derive(Default)]
pub struct OrbitalView {
    pub bodies: Vec<(Rect, Survey)>,
    pub focus: Option<PlanetId>,
}

pub fn world_key(id: PlanetId) -> (&'static str, PlanetId) {
    ("world", id)
}

/// Hover takes precedence over keyboard focus, then the selected world.
/// Bodies are in paint order, so the front globe wins an overlap.
fn focused_world<'a>(
    ui: &Ui,
    bodies: &'a [(Rect, Survey)],
    selected: Option<PlanetId>,
) -> Option<&'a Survey> {
    if !ui.is_enabled() {
        return None;
    }
    let pointer = ui.ctx().pointer_hover_pos();
    let keyboard = ui.memory(|m| m.focused());
    let hover = bodies.iter().rev().find(|(area, _)| {
        ui.rect_contains_pointer(*area)
            && pointer
                .is_some_and(|pos| ((pos - area.center()) / (area.size() * 0.5)).length_sq() <= 1.)
    });
    hover
        .or_else(|| {
            bodies
                .iter()
                .find(|(_, s)| Some(ui.id().with(world_key(s.planet.id))) == keyboard)
        })
        .or_else(|| bodies.iter().find(|(_, s)| Some(s.planet.id) == selected))
        .map(|(_, survey)| survey)
}

/// Draw surveyed bodies and return their hit areas in painting order.
pub fn orbital_view(
    ui: &Ui,
    a: &Art,
    g: &GameState,
    c: &ContentRegistry,
    id: StarId,
    ring: Rect,
    selected: Option<PlanetId>,
) -> OrbitalView {
    let scale = (ring.width() / 288.).min(ring.height() / 154.);
    let viewer = g.player_empire();
    let star = &g.stars()[&id];
    // Resolve focus after laying out the bodies, but paint the guide underneath them.
    let guide = ui.painter().add(Shape::Noop);
    let center = ring.center();
    crate::orbital_suns::paint(ui, a, star, center, scale);
    let mut bodies = Vec::new();
    for pid in &star.planets {
        let Some(survey) = g.planet_survey(viewer, *pid) else {
            continue;
        };
        let planet = &survey.planet;
        let slot = usize::from(planet.orbit);
        if planet.body == Body::AsteroidBelt {
            crate::orbital_belts::paint(ui, a, planet, center, scale);
            continue;
        }
        let phase = (u64::from(g.turn()) + 34999 + u64::from(id.0) * 7) * 5311;
        let angle = ((phase / (150 + 100 * slot as u64 + u64::from(id.0))) % 360) as f32;
        let point = center
            + crate::orbital::radii(planet.orbit)
                * scale
                * vec2(angle.to_radians().cos(), -angle.to_radians().sin());
        let climate =
            surveyed_colony(g, c, &survey).map_or(planet.climate, |col| g.effective_climate(col));
        let logical_size = if planet.body == Body::GasGiant {
            a.gas_giant_size
        } else {
            a.planets[climate as usize * 5 + planet.size as usize].size_vec2()
        };
        let area = Rect::from_center_size(point, logical_size * scale);
        bodies.push((area, climate, survey));
    }
    bodies.sort_by(|l, r| l.0.top().total_cmp(&r.0.top()));
    let bodies: Vec<_> = bodies
        .into_iter()
        .map(|(rect, climate, survey)| {
            let area = &rect;
            a.globes.paint(
                ui,
                &survey.planet,
                climate,
                rect,
                center,
                a.orbital_clock.sample(ui),
            );
            if let Some(owner) = survey.owner {
                let flag = &a.system_flags
                    [Art::livery(g.empires()[&owner].color_rgb) + 8 * usize::from(survey.outpost)];
                picture(
                    ui,
                    flag,
                    Rect::from_min_size(
                        area.min - vec2(flag.size_vec2().x - 2., 0.) * scale,
                        flag.size_vec2() * scale,
                    ),
                );
            }
            (rect, survey)
        })
        .collect();
    let focus = focused_world(ui, &bodies, selected).map(|survey| {
        ui.painter().set(
            guide,
            crate::orbital::focus_guide(center, survey.planet.orbit, scale),
        );
        survey.planet.id
    });
    OrbitalView { bodies, focus }
}
