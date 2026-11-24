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
        FleetLocation::Orbiting(id) => format!("Orbiting {}", g.stars()[&id].name),
        FleetLocation::InTransit { .. } => g.known_route(c, g.player_empire(), f).map_or_else(
            || "Destination unknown".into(),
            |dest| {
                format!(
                    "{} · {}",
                    g.stars()[&dest].name,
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

pub fn system(
    ui: &mut Ui,
    (g, c): (&GameState, &ContentRegistry),
    a: &Art,
    map: &mut StarMap,
    selected: &mut Option<PlanetId>,
    prospects: &mut Option<super::prospects::Prospects>,
    cmd: &mut Option<PlayerCommand>,
) -> Option<ColonyId> {
    let id = map.star?;
    let star = &g.stars()[&id];
    let space = ui.max_rect();
    let scale = ((space.width() - 32.) / 347.)
        .min((space.height() - 42.) / 273.)
        .clamp(0.8, 1.75);
    let rect = Rect::from_min_size(space.min + vec2(18., 18.), vec2(347., 273.) * scale);
    ui.interact(rect, ui.id().with("system panel"), Sense::click_and_drag());
    let p = Panel::new(rect, vec2(347., 273.));
    picture(ui, &a.panels[&PanelArt::System], rect);
    a.fonts[3].paint(
        ui.painter(),
        p.area(11., 5., 325., 32.),
        &format!("Star System {}", star.name),
        17. * scale,
        Color32::from_rgb(150, 190, 241),
    );
    if plate(
        ui,
        p.area(267., 239., 74., 28.),
        "close system",
        "Close system",
    )
    .clicked()
    {
        map.star = None;
        map.course_fleet = None;
    }
    let action_text = |label| RichText::new(label).size((12. * scale).max(12.));
    if let Some(fleet_id) = map.course_fleet {
        let button = p.area(8., 239., 245., 25.);
        let label = format!(
            "Move fleet {} here   ·   {}",
            fleet_id.0,
            turns(g.fleet_eta_turns(c, fleet_id, id))
        );
        if ui.put(button, Button::new(action_text(label))).clicked() {
            *cmd = Some(PlayerCommand::MoveFleet {
                fleet_id,
                destination: id,
            });
        }
    }
    let known = g.charted(g.player_empire(), id);
    if !known {
        p.text(
            ui,
            p.area(8., 77., 330., 74.),
            "Unexplored system",
            18.,
            MUTED,
        );
        return None;
    }
    if !selected.is_some_and(|pid| star.planets.contains(&pid)) {
        *selected = star.planets.first().copied();
    }
    let center = p.area(171., 125., 0., 0.).min;
    let radii = |orbit: usize| vec2(46. + 22. * orbit as f32, 23. + 9. * orbit as f32) * scale;
    for orbit in 0..star.planets.len().max(5) {
        ui.painter().add(Shape::ellipse_stroke(
            center,
            radii(orbit),
            Stroke::new(1_f32, Color32::from_rgb(79, 77, 128)),
        ));
    }
    fitted(
        ui,
        &a.suns[star.class as usize],
        Rect::from_center_size(center, Vec2::splat(38. * scale)),
    );
    for (i, pid) in star.planets.iter().enumerate() {
        let Some(survey) = g.planet_survey(g.player_empire(), *pid) else {
            continue;
        };
        let planet = &survey.planet;
        let radii = radii(i);
        let phase = 0.7 + 2.22 * i as f32 + id.0 as f32 * 0.65;
        let point = center + Vec2::angled(phase) * radii;
        let size = (13. + planet.size as u8 as f32 * 2.7) * scale;
        let area = Rect::from_center_size(point, Vec2::splat(size));
        fitted(
            ui,
            match planet.body {
                Body::Planet => &a.planets[planet.climate as usize * 5 + planet.size as usize],
                Body::GasGiant => &a.colony_planets[50],
                Body::AsteroidBelt => &a.colony_planets[51],
            },
            area,
        );
        if star.planets.len() > 1 && *selected == Some(*pid) {
            fitted(
                ui,
                &a.panels[&PanelArt::OrbitSelector],
                area.expand(3. * scale),
            );
        }
        let label = if planet.body != Body::Planet {
            format!(
                "Orbit {} · {:?} · Future Artificial Planet site",
                planet.orbit + 1,
                planet.body
            )
        } else {
            format!(
                "Orbit {} · {:?} · {:?} · {:?}",
                planet.orbit + 1,
                planet.climate,
                planet.size,
                planet.richness
            )
        };
        if plate(ui, area.expand(2.), pid, &label)
            .on_hover_text(&label)
            .clicked()
        {
            *selected = Some(*pid);
        }
    }
    let pid = (*selected)?;
    let Some(survey) = g.planet_survey(g.player_empire(), pid) else {
        p.text(
            ui,
            p.area(6., 208., 334., 22.),
            "Survey details unavailable",
            13.,
            MUTED,
        );
        return None;
    };
    let planet = &survey.planet;
    p.text(
        ui,
        p.area(4., 188., 339., 18.),
        match planet.body {
            Body::Planet => format!(
                "{} · {:?} {:?} · {:?} · {:?} G · {} M{}",
                planet.orbit + 1,
                planet.size,
                planet.climate,
                planet.richness,
                planet.gravity,
                {
                    let r = g.empires()[&g.player_empire()].race(c);
                    if survey.owner == Some(g.player_empire()) {
                        g.species_limit(c, planet, g.player_empire(), &Species::Stock(r.id.clone()))
                            .unwrap_or_default()
                    } else {
                        planet.capacity(r.aquatic, r.tolerant, r.subterranean, planet.climate)
                            + 5 * u32::from(
                                g.empires()[&g.player_empire()]
                                    .known_techs
                                    .contains("advanced_city_planning"),
                            )
                    }
                },
                if planet.special != Special::None {
                    format!(" · {:?}", planet.special)
                } else {
                    String::new()
                }
            ),
            body => format!(
                "Orbit {} · {}",
                planet.orbit + 1,
                if body == Body::GasGiant {
                    "Gas giant"
                } else {
                    "Asteroid belt"
                }
            ),
        },
        11.,
        Color32::WHITE,
    );
    let info = p.area(6., 208., 334., 22.);
    if let Some(owner) = survey.owner.filter(|_| !survey.outpost) {
        if let Some(colony) = planet
            .colony_id
            .and_then(|id| g.colonies().get(&id))
            .filter(|col| col.owner == g.player_empire())
        {
            if ui
                .put(
                    info,
                    Button::new(action_text(format!("Enter {}   ›", colony.name))),
                )
                .clicked()
            {
                return Some(colony.id);
            }
        } else {
            p.text(
                ui,
                info,
                format!(
                    "{} colony · observed T{}",
                    g.empires()[&owner].name,
                    survey.turn
                ),
                13.,
                AMBER,
            );
        }
    } else {
        let caption = survey.owner.as_ref().map_or_else(
            || "Send settlement ship".to_owned(),
            |id| format!("{} outpost · 0 population · Supply", g.empires()[id].name),
        );
        if ui.put(info, Button::new(caption)).clicked() {
            let mut list = super::prospects::Prospects::default();
            list.target = Some(pid);
            *prospects = Some(list);
        }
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
                    if ui
                        .button(action_text(format!("Fleet {}", f.id.0)))
                        .clicked()
                    {
                        map.fleet = Some(f.id);
                    }
                }
            });
        });
    });
    None
}
