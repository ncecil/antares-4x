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
    let colony = p
        .colony_id
        .and_then(|id| g.colonies().get(&id))
        .filter(|col| {
            Some(col.owner) == survey.owner
                && !col.outpost
                && (col.owner == viewer
                    || g.observes_system(viewer, p.star_id)
                    || g.lore(c, viewer))
        });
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

pub fn survey_card(ui: &Ui, a: &Art, bounds: Rect, body: Rect, lines: &[String], scale: f32) {
    let line_height = 12. * scale;
    let width = lines
        .iter()
        .map(|s| {
            a.fonts[0]
                .width(s, line_height)
                .unwrap_or(s.chars().count() as f32 * line_height * 0.6)
        })
        .fold(0_f32, f32::max)
        + 10. * scale;
    let size = vec2(
        width.min(bounds.width()),
        line_height * lines.len() as f32 + 8. * scale,
    );
    let origin = if Rect::from_min_size(bounds.min, size).intersects(body) {
        bounds.right_top() - vec2(size.x, 0.)
    } else {
        bounds.min
    };
    let card = Rect::from_min_size(origin, size);
    ui.painter()
        .rect_filled(card, 0., Color32::from_black_alpha(225));
    ui.painter().rect_stroke(
        card,
        0.,
        Stroke::new(scale, Color32::from_rgb(75, 97, 143)),
        StrokeKind::Inside,
    );
    for (row, line) in lines.iter().enumerate() {
        let area = Rect::from_min_size(
            origin + vec2(4. * scale, 4. * scale + line_height * row as f32),
            vec2(size.x - 8. * scale, line_height),
        );
        a.fonts[0].paint_aligned(
            ui.painter(),
            area,
            line,
            line_height,
            if row == 0 {
                Color32::WHITE
            } else {
                Color32::from_rgb(167, 198, 237)
            },
            Align::Min,
        );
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
    let space = ui.max_rect().shrink(14.);
    let scale = (ui.max_rect().height() / 420.).min(space.width() / 347.);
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
    picture(ui, &a.panels[&PanelArt::System], p.rect);
    let title = g.star_name(c, viewer, id).map_or_else(
        || a.system_labels[363].clone(),
        |s| a.system_labels[362].replace("%s", s),
    );
    a.fonts[3].paint(
        ui.painter(),
        p.area(12., 16., 323., 22.),
        &title,
        19. * scale,
        Color32::from_rgb(158, 185, 225),
    );
    let close = p.area(263., 236., 67., 23.);
    if super::console::face(ui, close, close, &a.system_close, "Close system").clicked() {
        map.star = None;
        map.world_order = None;
        return Some(WorldAction::Close);
    }
    if let Some(order) = &map.world_order {
        a.fonts[2].paint(
            ui.painter(),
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
        let bodies = orbital_view(ui, a, g, id, ring, scale);
        let mut hover = None;
        let mut action = None;
        for (area, survey) in &bodies {
            let planet = &survey.planet;
            let resp = ui.interact(*area, ui.id().with(("world", planet.id)), Sense::click());
            let hovering = resp.hovered()
                && resp.hover_pos().is_some_and(|pos| {
                    ((pos - area.center()) / (area.size() * 0.5)).length_sq() <= 1.
                });
            if hovering {
                crate::feedback::hover(&resp, &format!("Planet {}", planet.id.0));
            }
            if hovering || map.remembered.get(&id) == Some(&planet.id) {
                fitted(
                    ui,
                    &a.panels[&PanelArt::OrbitSelector],
                    area.expand(4. * scale),
                );
            }
            if hovering || resp.has_focus() {
                hover = Some((*area, world_lines(g, c, survey)));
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
            survey_card(ui, a, p.area(13., 47., 321., 181.), area, &lines, scale);
        }
        if action.is_some() {
            return action;
        }
    } else {
        let desc = &a.system_labels[15 + g.stars()[&id].class as usize];
        let h = 14. * scale;
        if let Some(lines) = a.fonts[2].wrap(desc, h, ring.width()) {
            let top = ring.center().y - h * lines.len() as f32 / 2.;
            for (i, line) in lines.iter().enumerate() {
                let row = Rect::from_min_size(
                    pos2(ring.left(), top + h * i as f32),
                    vec2(ring.width(), h),
                );
                a.fonts[2].paint(ui.painter(), row, line, h, Color32::LIGHT_BLUE);
            }
        }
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
        survey_card(ui, a, p.area(13., 47., 321., 181.), at, &lines, scale);
    }
    opened
}

/// Draw surveyed bodies and return their hit areas in painting order.
pub fn orbital_view(
    ui: &Ui,
    a: &Art,
    g: &GameState,
    id: StarId,
    ring: Rect,
    scale: f32,
) -> Vec<(Rect, Survey)> {
    let viewer = g.player_empire();
    let star = &g.stars()[&id];
    for planet in star
        .planets
        .iter()
        .filter_map(|id| g.planet_survey(viewer, *id))
    {
        if planet.planet.body != Body::AsteroidBelt
            && let Some(image) = a.rings.get(planet.planet.orbit as usize)
        {
            picture(ui, image, ring);
        }
    }
    let center = ring.center();
    let sun = a
        .suns
        .get(star.class as usize)
        .unwrap_or_else(|| &a.stars[star.class as usize][0]);
    fitted(
        ui,
        sun,
        Rect::from_center_size(center, sun.size_vec2() * scale),
    );
    let radii = [
        (46.4, 24.2),
        (70.4, 37.2),
        (94.9, 50.2),
        (119.9, 63.2),
        (142.3, 75.1),
    ];
    let mut bodies = Vec::new();
    for pid in &star.planets {
        let Some(survey) = g.planet_survey(viewer, *pid) else {
            continue;
        };
        let planet = &survey.planet;
        let slot = usize::from(planet.orbit);
        if planet.body == Body::AsteroidBelt
            && let Some(belt) = a.belts.get(slot)
        {
            picture(ui, belt, ring);
            continue;
        }
        let (rx, ry) = radii.get(slot).copied().unwrap_or((142.3, 75.1));
        let phase = (u64::from(g.turn()) + 34999 + u64::from(id.0) * 7) * 5311;
        let angle = ((phase / (150 + 100 * slot as u64 + u64::from(id.0))) % 360) as f32;
        let point = center
            + vec2(
                rx * angle.to_radians().cos(),
                -ry * angle.to_radians().sin(),
            ) * scale;
        let tex = match planet.body {
            Body::Planet => &a.planets[planet.climate as usize * 5 + planet.size as usize],
            Body::GasGiant => &a.gas_giant,
            Body::AsteroidBelt => &a.colony_planets[51],
        };
        let area = Rect::from_center_size(point, tex.size_vec2() * scale);
        bodies.push((area, tex, survey));
    }
    bodies.sort_by(|l, r| l.0.top().total_cmp(&r.0.top()));
    bodies
        .into_iter()
        .map(|(rect, tex, survey)| {
            let area = &rect;
            picture(ui, tex, *area);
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
        .collect()
}
