use super::{art::*, campaign::turns, map::StarMap};
use antares_sim::*;
use eframe::egui::*;

pub fn fleet(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    map: &mut StarMap,
    f: &Fleet,
) {
    let r = ui.max_rect();
    let unit = (r.height() / 600.).clamp(1., 1.55);
    let width = 230. * unit;
    let origin = pos2(r.left() + 20., r.bottom() - 22. - 196. * unit);
    let panel = Panel::new(
        Rect::from_min_size(origin, vec2(width, 196. * unit)),
        vec2(230., 196.),
    );
    ui.interact(
        panel.rect,
        ui.id().with("fleet panel"),
        Sense::click_and_drag(),
    );
    let area = |x, y, w, h| panel.area(x, y, w, h);
    picture(
        ui,
        &a.panels[&PanelArt::FleetHeader],
        area(0., 0., 230., 32.),
    );
    panel.text(
        ui,
        area(7., 4., 216., 22.),
        format!("{} Fleet {}", g.empires()[&f.owner].name, f.id.0),
        15.,
        Color32::LIGHT_GREEN,
    );
    let cells = area(0., 31., 230., 74.);
    ui.painter().image(
        a.panels[&PanelArt::FleetCells].id(),
        cells,
        Rect::from_min_max(Pos2::ZERO, pos2(0.855, 0.36)),
        Color32::WHITE,
    );
    ui.scope_builder(UiBuilder::new().max_rect(cells.shrink(6.)), |ui| {
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for id in &f.ships {
                    let ship = &g.ships()[id];
                    let Some(hull) = c.hulls().get(&ship.hull_id) else {
                        continue;
                    };
                    let tex = a.ship(hull);
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(62., 51.) * unit, Sense::click());
                    ui.painter()
                        .rect_filled(rect, 2., Color32::from_rgb(12, 23, 60));
                    fitted(ui, tex, rect.shrink(6.));
                    if map.ship == Some(*id) {
                        ui.painter().rect_stroke(
                            rect,
                            2.,
                            Stroke::new(2_f32, AMBER),
                            StrokeKind::Inside,
                        );
                    }
                    if response
                        .on_hover_text(format!("{} · {} pc/turn", ship.name, hull.speed))
                        .clicked()
                    {
                        map.ship = Some(*id);
                    }
                }
            });
        });
    });
    if plate(
        ui,
        area(8., 106., 46., 22.),
        "all ships",
        "Show whole fleet",
    )
    .clicked()
    {
        map.ship = None;
    }
    let selected_ship = map
        .ship
        .filter(|id| f.ships.contains(id))
        .and_then(|id| g.ships().get(&id));
    let status = match f.location {
        FleetLocation::Orbiting(id) => format!("Orbiting {}", g.stars()[&id].name),
        FleetLocation::InTransit { destination, .. } => format!(
            "{} · {}",
            g.stars()[&destination].name,
            turns(g.fleet_eta_turns(c, f.id, destination))
        ),
    };
    let status_rect = area(0., 104., 230., 28.);
    picture(ui, &a.panels[&PanelArt::FleetStatus], status_rect);
    panel.text(
        ui,
        area(55., 105., 165., 23.),
        status,
        13.,
        Color32::LIGHT_GREEN,
    );
    let info = area(1., 131., 228., 37.);
    ui.painter()
        .rect_filled(info, 1., Color32::from_rgb(17, 19, 31));
    if f.owner == g.player_empire()
        && let Ok(range) = g.fleet_fuel_range_pc(c, f.id)
    {
        panel.text(
            ui,
            area(1., 132., 228., 16.),
            format!("Fuel range   {range:.1} pc from colonies"),
            11.,
            ACCENT,
        );
        panel.text(
            ui,
            area(1., 149., 228., 16.),
            selected_ship.map_or("Right-click a star to set course", |s| s.name.as_str()),
            11.,
            MUTED,
        );
    }
    if let FleetLocation::Orbiting(id) = f.location {
        let inspect = area(1., 166., 141., 29.);
        if ui.put(inspect, Button::new("Inspect system")).clicked() {
            map.fleet = None;
            map.star = Some(id);
        }
    }
    let close = area(145., 166., 83., 29.);
    picture(ui, &a.panels[&PanelArt::FleetClose], close);
    if plate(ui, close, "close fleet", "Close fleet").clicked() {
        map.fleet = None;
        map.star = None;
        map.course_fleet = None;
    }
}

pub fn system(
    ui: &mut Ui,
    g: &GameState,
    a: &Art,
    map: &mut StarMap,
    selected: &mut Option<PlanetId>,
    cmd: &mut Option<PlayerCommand>,
    c: &ContentRegistry,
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
    p.text(
        ui,
        p.area(11., 5., 325., 32.),
        format!("Star System {}", star.name),
        17.,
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
    if let Some(fleet_id) = map.course_fleet {
        let button = p.area(8., 239., 245., 25.);
        let label = format!(
            "Move fleet {} here   ·   {}",
            fleet_id.0,
            turns(g.fleet_eta_turns(c, fleet_id, id))
        );
        if ui.put(button, Button::new(label)).clicked() {
            *cmd = Some(PlayerCommand::MoveFleet {
                fleet_id,
                destination: id,
            });
        }
    }
    let known = g.empires()[&g.player_empire()].explored_stars.contains(&id);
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
    fitted(
        ui,
        &a.suns[star.class as usize],
        Rect::from_center_size(center, Vec2::splat(38. * scale)),
    );
    let radii = |orbit: usize| vec2(30. + 25. * orbit as f32, 16. + 11. * orbit as f32) * scale;
    for orbit in 0..star.planets.len().max(5) {
        ui.painter().add(Shape::ellipse_stroke(
            center,
            radii(orbit),
            Stroke::new(1_f32, Color32::from_rgb(79, 77, 128)),
        ));
    }
    for (i, pid) in star.planets.iter().enumerate() {
        let planet = &g.planets()[pid];
        let radii = radii(i);
        let phase = 0.7 + 2.22 * i as f32 + id.0 as f32 * 0.65;
        let point = center + Vec2::angled(phase) * radii;
        let size = (13. + planet.size as u8 as f32 * 2.7) * scale;
        let area = Rect::from_center_size(point, Vec2::splat(size));
        fitted(
            ui,
            &a.planets[planet.climate as usize * 5 + planet.size as usize],
            area,
        );
        if *selected == Some(*pid) {
            ui.painter()
                .circle_stroke(point, size * 0.55, Stroke::new(1_f32, AMBER));
        }
        let label = format!(
            "Orbit {} · {:?} · {:?} · {:?}",
            planet.orbit + 1,
            planet.climate,
            planet.size,
            planet.richness
        );
        if plate(ui, area.expand(2.), pid, &label)
            .on_hover_text(&label)
            .clicked()
        {
            *selected = Some(*pid);
        }
    }
    let pid = (*selected)?;
    let planet = &g.planets()[&pid];
    p.text(
        ui,
        p.area(4., 188., 339., 18.),
        format!(
            "Orbit {}   ·   {:?}   ·   {:?}   ·   {:?}",
            planet.orbit + 1,
            planet.climate,
            planet.size,
            planet.richness
        ),
        12.,
        Color32::WHITE,
    );
    let info = p.area(6., 208., 334., 22.);
    if let Some(colony) = planet.colony_id.map(|id| &g.colonies()[&id]) {
        if colony.owner == g.player_empire() {
            if ui
                .put(info, Button::new(format!("Enter {}   ›", colony.name)))
                .clicked()
            {
                return Some(colony.id);
            }
        } else {
            p.text(
                ui,
                info,
                format!("{} colony", g.empires()[&colony.owner].name),
                13.,
                AMBER,
            );
        }
    } else if let Some(f) = g.fleets().values().find(|f| {
        f.owner == g.player_empire()
            && f.location == FleetLocation::Orbiting(id)
            && f.ships.iter().any(|s| {
                c.hulls()
                    .get(&g.ships()[s].hull_id)
                    .is_some_and(|h| h.can_colonize)
            })
    }) {
        if ui.put(info, Button::new("Colonize planet")).clicked() {
            *cmd = Some(PlayerCommand::ColonizePlanet {
                fleet_id: f.id,
                planet_id: pid,
            });
        }
    } else {
        p.text(
            ui,
            info,
            format!("Base capacity {} population", planet.base_max_population()),
            11.,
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
                for f in g
                    .fleets()
                    .values()
                    .filter(|f| f.location == FleetLocation::Orbiting(id))
                {
                    if ui.small_button(format!("Fleet {}", f.id.0)).clicked() {
                        map.fleet = Some(f.id);
                    }
                }
            });
        });
    });
    None
}
