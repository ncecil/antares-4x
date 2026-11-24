use super::{art::*, campaign::turns, map::StarMap};
use antares_sim::*;
use eframe::egui::*;

pub fn fleet(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    map: &mut StarMap,
    cmd: &mut Option<PlayerCommand>,
    detail: &mut Option<ShipId>,
) {
    let Some(f) = map.fleet.and_then(|id| g.fleets().get(&id)) else {
        return;
    };
    let detected = g.detected_ships(c, g.player_empire(), f);
    if detected.is_empty() {
        map.fleet = None;
        map.ship = None;
        return;
    }
    let r = ui.max_rect();
    let unit = (r.height() / 600.).clamp(1., 1.55);
    let rows = detected.len().div_ceil(3).max(1);
    let visible_rows = rows.min(if r.height() / unit < 390. { 1 } else { 3 });
    let grid_height = 56. * visible_rows as f32;
    let footer = 35. + grid_height;
    let own = f.owner == g.player_empire();
    let portal_height = if own { 24. } else { 0. };
    let native = vec2(198., footer + 123. + portal_height);
    let origin = pos2(r.left() + 16., r.bottom() - 12. - native.y * unit);
    let panel = Panel::new(Rect::from_min_size(origin, native * unit), native);
    ui.interact(
        panel.rect,
        ui.id().with("fleet panel"),
        Sense::click_and_drag(),
    );
    let area = |x, y, w, h| panel.area(x, y, w, h);
    picture(
        ui,
        &a.panels[&PanelArt::FleetHeader],
        area(0., 0., 198., 35.),
    );
    a.fonts[2].paint(
        ui.painter(),
        area(7., 5., 184., 24.),
        &format!("{} Fleet {}", g.empires()[&f.owner].name, f.id.0),
        15. * unit,
        Color32::LIGHT_GREEN,
    );
    let selected_ship = map
        .ship
        .filter(|id| detected.contains(id))
        .and_then(|id| g.ships().get(&id));
    let cells = area(0., 35., 198., grid_height);
    ui.scope_builder(UiBuilder::new().max_rect(cells), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt(("fleet rows", f.id))
            .max_height(cells.height())
            .show(ui, |ui| {
                for group in detected.chunks(3) {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(cells.width(), 56. * unit), Sense::hover());
                    ui.painter().image(
                        a.panels[&PanelArt::FleetCells].id(),
                        row,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 56. / 169.)),
                        Color32::WHITE,
                    );
                    // The small fleet sheet has three 58-pixel bays beginning at x=13.
                    for (col, id) in group.iter().enumerate() {
                        let ship = &g.ships()[id];
                        let Some(hull) = c.hulls().get(&ship.hull_id) else {
                            continue;
                        };
                        let center = row.min + vec2(42. + 58. * col as f32, 28.) * unit;
                        let slot = Rect::from_center_size(center, vec2(54., 50.) * unit);
                        if selected_ship.is_none_or(|selected| selected.id == *id) {
                            let field = &a.panels[&PanelArt::FleetSelection];
                            picture(
                                ui,
                                field,
                                Rect::from_center_size(center, field.size_vec2() * unit),
                            );
                        }
                        let tex = a.ship(hull);
                        picture(
                            ui,
                            tex,
                            Rect::from_center_size(center, tex.size_vec2() * unit),
                        );
                        if map.ship == Some(*id) {
                            ui.painter().rect_stroke(
                                slot,
                                1.,
                                Stroke::new(1_f32, AMBER),
                                StrokeKind::Inside,
                            );
                        }
                        if plate(ui, slot, id, &ship.name)
                            .on_hover_text(g.ship_movement(c, *id).map_or_else(
                                |_| ship.name.clone(),
                                |(speed, range)| {
                                    format!("{} · {speed} pc/turn · {range} pc range", ship.name)
                                },
                            ))
                            .clicked()
                        {
                            map.ship = Some(*id);
                        }
                    }
                }
            });
    });
    picture(
        ui,
        &a.panels[&PanelArt::FleetStatus],
        area(0., footer, 198., 37.),
    );
    if plate(
        ui,
        area(10., footer + 3., 46., 20.),
        "all ships",
        "Show whole fleet",
    )
    .clicked()
    {
        map.ship = None;
    }
    let status = match f.location {
        FleetLocation::Orbiting(id) => format!(
            "Orbiting {}",
            g.star_name(c, g.player_empire(), id)
                .unwrap_or("unexplored system")
        ),
        FleetLocation::InTransit { .. } => g.known_route(c, g.player_empire(), f).map_or_else(
            || "Destination unknown".into(),
            |dest| {
                format!(
                    "{} · {}",
                    g.star_name(c, g.player_empire(), dest)
                        .unwrap_or("unexplored system"),
                    turns(g.observed_eta(c, g.player_empire(), f, dest))
                )
            },
        ),
    };
    panel.text(
        ui,
        area(55., footer + 2., 132., 20.),
        status,
        12.,
        Color32::LIGHT_GREEN,
    );
    ui.painter().rect_filled(
        area(2., footer + 34., 194., 58.),
        1.,
        Color32::from_rgb(17, 19, 31),
    );
    if f.owner == g.player_empire()
        && let Ok(range) = g.fleet_fuel_range_pc(c, f.id)
    {
        panel.text(
            ui,
            area(2., footer + 34., 194., 16.),
            if range.is_infinite() {
                "Unlimited fuel range".to_string()
            } else {
                format!("Fuel range   {range:.1} pc from colonies")
            },
            11.,
            ACCENT,
        );
        panel.text(
            ui,
            area(2., footer + 50., 194., 16.),
            selected_ship.map_or("Right-click a star to set course", |s| s.name.as_str()),
            11.,
            MUTED,
        );
    }
    if let Some(s) = selected_ship.filter(|_| f.owner == g.player_empire()) {
        if ui
            .put(area(4., footer + 66., 92., 24.), Button::new("Ship detail"))
            .clicked()
        {
            *detail = Some(s.id);
        }
        if f.owner == g.player_empire()
            && f.ships.len() > 1
            && matches!(f.location, FleetLocation::Orbiting(_))
            && ui
                .put(
                    area(98., footer + 66., 96., 24.),
                    Button::new("Detach ship"),
                )
                .clicked()
        {
            *cmd = Some(PlayerCommand::SplitFleet {
                fleet: f.id,
                ships: std::collections::BTreeSet::from([s.id]),
            });
        }
    } else if f.owner == g.player_empire() && !g.battle_targets(f.id).is_empty() {
        if ui
            .put(
                area(6., footer + 67., 186., 22.),
                Button::new("Choose attack target"),
            )
            .clicked()
        {
            *cmd = Some(PlayerCommand::InspectTargets { fleet: f.id });
        }
    } else if let FleetLocation::Orbiting(id) = f.location {
        let inspect = area(6., footer + 67., 186., 22.);
        if ui
            .put(
                inspect,
                Button::new(RichText::new("Inspect system").size(12. * unit)),
            )
            .clicked()
        {
            map.fleet = None;
            map.star = Some(id);
        }
    }
    if own {
        let status = g.portal_departure(f.owner, f.id);
        ui.add_enabled_ui(status.is_ok(), |ui| {
            for (x, label, include) in [(4., "To Antares", false), (99., "All to Antares", true)] {
                let b = ui
                    .put(area(x, footer + 91., 94., 23.), Button::new(label))
                    .on_hover_text(if include {
                        "Launch all local warships through the portal to Antares"
                    } else {
                        "Launch this fleet through the portal to Antares"
                    });
                if b.clicked() {
                    *cmd = Some(PlayerCommand::LaunchPortal {
                        fleet: f.id,
                        include_local_warships: include,
                    });
                }
                if let Err(e) = &status {
                    b.on_disabled_hover_text(format!("Antares expedition · {e}"));
                }
            }
        });
    }
    let close = area(1., footer + 91. + portal_height, 195., 32.);
    picture(ui, &a.panels[&PanelArt::FleetClose], close);
    if plate(ui, close, "close fleet", "Close fleet").clicked() {
        map.fleet = None;
        map.star = None;
        map.course_fleet = None;
    }
}

pub enum WorldAction {
    Enter(ColonyId),
    Inspect(String),
    Prospects(PlanetId),
    Move(FleetId, StarId),
    Close,
}

fn world_lines(g: &GameState, c: &ContentRegistry, survey: &Survey) -> Vec<String> {
    let p = &survey.planet;
    let viewer = g.player_empire();
    let system = g
        .star_name(c, viewer, p.star_id)
        .unwrap_or("Unexplored system");
    let owner = survey
        .owner
        .map(|o| format!(" ({})", g.combatant_name(o)))
        .unwrap_or_default();
    let mut lines = vec![format!("{system} {}{owner}", p.orbit + 1)];
    if survey.outpost {
        lines.push("Outpost · supply base".into());
    }
    if p.body != Body::Planet {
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
            lines.push(format!("{} / {} pop", col.population(), y.max_population));
        }
    } else if survey.owner.is_none() || survey.outpost {
        let race = g.empires()[&viewer].race(c);
        let pop = p.capacity(race.aquatic, race.tolerant, race.subterranean, p.climate)
            + 5 * u32::from(
                g.empires()[&viewer]
                    .known_techs
                    .contains("advanced_city_planning"),
            );
        lines.push(format!("Capacity {pop} M"));
    }
    lines.push(format!("{:?} minerals", p.richness));
    if p.gravity != Gravity::Normal {
        lines.push(format!("{:?} gravity", p.gravity));
    }
    if p.special != Special::None {
        lines.push(format!("{:?}", p.special));
    }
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
    if survey.turn < g.turn() {
        lines.push(format!("Observed T{}", survey.turn));
    }
    lines
}

fn survey_card(ui: &Ui, a: &Art, bounds: Rect, body: Rect, lines: &[String], scale: f32) {
    let line_height = 12. * scale;
    let width = lines.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f32 * 6.3 * scale
        + 10. * scale;
    let size = vec2(
        width.min(bounds.width()),
        line_height * lines.len() as f32 + 8. * scale,
    );
    let x = if body.center().x < bounds.center().x {
        body.right() + 4. * scale
    } else {
        body.left() - size.x - 4. * scale
    };
    let origin =
        pos2(x, body.top() - size.y * 0.5).clamp(bounds.min, (bounds.max - size).max(bounds.min));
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
        a.fonts[1].paint(
            ui.painter(),
            area,
            line,
            line_height,
            Color32::from_rgb(163, 192, 232),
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
    let star = &g.stars()[&id];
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
    picture(ui, &a.panels[&PanelArt::System], p.rect);
    let title = g.star_name(c, viewer, id).map_or_else(
        || "Unexplored system".into(),
        |s| format!("Star System {s}"),
    );
    a.fonts[3].paint(
        ui.painter(),
        p.area(12., 8., 323., 25.),
        &title,
        17. * scale,
        Color32::from_rgb(158, 185, 225),
    );
    let close = p.area(263., 236., 67., 23.);
    if super::console::face(ui, close, close, &a.system_close, "Close system").clicked() {
        map.star = None;
        map.course_fleet = None;
        return Some(WorldAction::Close);
    }
    if let Some(fleet) = map.course_fleet {
        let eta = turns(g.fleet_eta_turns(c, fleet, id));
        if ui
            .put(
                p.area(9., 238., 240., 23.),
                Button::new(format!("Move fleet here · {eta}")),
            )
            .clicked()
        {
            return Some(WorldAction::Move(fleet, id));
        }
    }
    let ring = p.area(29., 59., 288., 154.);
    if g.charted(viewer, id) {
        for image in &a.rings {
            picture(ui, image, ring);
        }
        let center = ring.center();
        fitted(
            ui,
            &a.suns[star.class as usize],
            Rect::from_center_size(center, a.suns[star.class as usize].size_vec2() * scale),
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
        let mut hover = None;
        let mut action = None;
        for (area, tex, survey) in &bodies {
            let planet = &survey.planet;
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
            let resp = ui.interact(*area, ui.id().with(("world", planet.id)), Sense::click());
            let hovering = resp.hovered()
                && resp.hover_pos().is_some_and(|pos| {
                    ((pos - area.center()) / (area.size() * 0.5)).length_sq() <= 1.
                });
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
        a.fonts[2].paint(
            ui.painter(),
            ring,
            "No planetary survey",
            17. * scale,
            MUTED,
        );
    }
    if map.course_fleet.is_some() {
        return None;
    }
    let dock = p.area(9., 238., 251., 27.);
    ui.scope_builder(UiBuilder::new().max_rect(dock), |ui| {
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for f in g.fleets().values().filter(|f| {
                    f.location == FleetLocation::Orbiting(id)
                        && !g.detected_ships(c, g.player_empire(), f).is_empty()
                }) {
                    if ui.button(format!("Fleet {}", f.id.0)).clicked() {
                        map.fleet = Some(f.id);
                    }
                }
            });
        });
    });
    None
}
