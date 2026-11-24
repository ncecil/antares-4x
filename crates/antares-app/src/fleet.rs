use super::{
    art::*,
    campaign::turns,
    console::face,
    map::{StarMap, WorldOrder},
};
use antares_sim::*;
use eframe::egui::*;

pub enum FleetAction {
    Cue(usize),
    Settle(ShipId),
    Detail(ShipId),
    Order(PlayerCommand),
}

#[derive(Clone, Copy, PartialEq)]
enum FleetKey {
    Outpost,
    Colonize,
    Engage,
    Transport,
    Portal,
}
impl FleetKey {
    // Small and large BUFFER0 frames use different button ordering.
    fn face(self, large: bool) -> usize {
        let (small, wide) = match self {
            Self::Outpost => (71, 65),
            Self::Colonize => (69, 62),
            Self::Engage => (68, 63),
            Self::Transport => (70, 64),
            Self::Portal => (67, 61),
        };
        if large { wide } else { small }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Outpost => "Choose a world for this outpost ship",
            Self::Colonize => "Choose a world for this colony ship",
            Self::Engage => "Choose an engagement for this fleet",
            Self::Transport => "Unload selected troop transports at an owned colony",
            Self::Portal => "Send warships from this fleet to Antares",
        }
    }
}

pub fn show(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    map: &mut StarMap,
) -> Option<FleetAction> {
    let f = g.fleets().get(&map.fleet?)?;
    let viewer = g.player_empire();
    let detected = g.detected_ships(c, viewer, f);
    if detected.is_empty() {
        map.close_fleet();
        return None;
    }
    let own = f.owner == viewer;
    let orbit = match f.location {
        FleetLocation::Orbiting(s) => Some(s),
        _ => None,
    };
    let selectable = own && g.fleet_order_permission(f).is_ok();
    let available = detected
        .iter()
        .copied()
        .filter(|id| selectable && !g.missions().contains_key(id))
        .collect::<std::collections::BTreeSet<_>>();
    if std::mem::take(&mut map.fresh_fleet) && map.prefs.select_ships {
        map.selected_ships.clone_from(&available);
    }
    map.selected_ships.retain(|id| available.contains(id));
    let mut actions = Vec::new();
    let transports = map
        .selected_ships
        .iter()
        .copied()
        .filter(|id| g.troops_aboard(c, *id) > 0)
        .collect::<std::collections::BTreeSet<_>>();
    if let Some(at) = orbit.filter(|_| own) {
        for key in [FleetKey::Outpost, FleetKey::Colonize] {
            if let Some(&ship) = available.iter().find(|id| {
                if !map.selected_ships.is_empty() && !map.selected_ships.contains(id) {
                    return false;
                }
                let h = &c.hulls()[&g.ships()[id].hull_id];
                (if key == FleetKey::Outpost {
                    h.id == "outpost_ship"
                } else {
                    h.can_colonize
                }) && g.stars()[&at]
                    .planets
                    .iter()
                    .any(|pid| g.settlement_order(c, viewer, **id, *pid).is_ok())
            }) {
                actions.push((key, Some(ship)));
            }
        }
        if !g.battle_targets(f.id).is_empty() {
            actions.push((FleetKey::Engage, None));
        }
        if available.iter().any(|id| g.troops_aboard(c, *id) > 0)
            && g.colonies()
                .values()
                .any(|col| col.owner == viewer && col.star_id == at && !col.outpost)
        {
            actions.push((FleetKey::Transport, None));
        }
        if g.galactic_events().options.antaran_attacks
            && g.colonies().values().any(|col| {
                col.owner == viewer
                    && col.star_id == at
                    && col.buildings.contains("dimensional_portal")
            })
        {
            actions.push((FleetKey::Portal, None));
        }
    }
    let portal = actions.iter().any(|(key, _)| *key == FleetKey::Portal);
    let rows = detected.len().div_ceil(3);
    let large = rows > 3;
    let width = if large { 217. } else { 198. };
    let grid = rows.min(3) as f32 * 56.;
    let footer = 35. + grid;
    let close_y = footer + 72.;
    let native = vec2(
        width,
        close_y + 32. * (1. + actions.len() as f32 + f32::from(portal)),
    );
    let space = ui.max_rect().shrink(7.);
    let unit = (space.height() / 600.)
        .clamp(1., 1.55)
        .min(space.height() / native.y)
        .min(space.width() / native.x);
    let size = native * unit;
    let maximum = space.max - size;
    let origin = map
        .fleet_window
        .unwrap_or(pos2(space.left() + 6., maximum.y))
        .clamp(space.min, maximum.max(space.min));
    if map.prefs.expanding {
        let now = ui.input(|i| i.time);
        let phase = ((now - *map.fleet_opened.get_or_insert(now)) * 55.).floor() as u32;
        if phase < 10 {
            let rect =
                Rect::from_center_size(origin + size * 0.5, size * ((phase + 1) as f32 / 11.));
            ui.painter()
                .rect_filled(rect, 1., Color32::from_black_alpha(215));
            a.bezel(ui.painter(), rect);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(18));
            return None;
        }
    }
    let mut p = Panel::new(Rect::from_min_size(origin, size), native);
    ui.interact(p.rect, ui.id().with("fleet panel"), Sense::click_and_drag());
    let title = ui
        .interact(
            p.area(6., 3., width - 12., 28.),
            ui.id().with("fleet title"),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::Grab);
    let origin = (origin + title.drag_delta()).clamp(space.min, maximum.max(space.min));
    if title.dragged() {
        map.fleet_window = Some(origin);
    }
    p.rect = Rect::from_min_size(origin, size);
    map.popup_rect = Some(p.rect);
    let area = |x, y, w, h| p.area(x, y, w, h);
    let frame = |small, wide| &a.panels[&if large { wide } else { small }];
    picture(
        ui,
        frame(PanelArt::FleetHeader, PanelArt::FleetHeaderLarge),
        area(0., 0., width, 35.),
    );
    a.fonts[2].paint(
        ui.painter(),
        area(7., 4., width - 14., 25.),
        &format!("{} Fleet {}", g.combatant_name(f.owner), f.id.0),
        15. * unit,
        Color32::LIGHT_GREEN,
    );
    ui.painter().image(
        frame(PanelArt::FleetCells, PanelArt::FleetCellsLarge).id(),
        area(0., 35., width, grid),
        Rect::from_min_max(Pos2::ZERO, pos2(1., grid / 169.)),
        Color32::WHITE,
    );
    let mut action = None;
    if large && scroll_rows(ui, a, p, rows, &mut map.fleet_row, unit) {
        action = Some(FleetAction::Cue(40));
    }
    let mut hovered = None;
    for (slot, id) in detected.iter().skip(map.fleet_row * 3).take(9).enumerate() {
        let ship = &g.ships()[id];
        let hull = &c.hulls()[&ship.hull_id];
        let cell = area(
            14. + (slot % 3) as f32 * 58.,
            38. + (slot / 3) as f32 * 56.,
            54.,
            52.,
        );
        if map.selected_ships.contains(id) {
            picture(ui, &a.panels[&PanelArt::FleetSelection], cell);
        }
        let owner = Art::livery(g.empires()[&f.owner].color_rgb);
        let builder = ship
            .builder
            .and_then(|id| g.empires().get(&id))
            .map_or(owner, |e| Art::livery(e.color_rgb));
        let portrait = g
            .encounter_picture(ship)
            .and_then(|i| a.monster_hulls.get(&i))
            .and_then(|images| images.first())
            .unwrap_or_else(|| {
                a.ship_variant(
                    hull,
                    builder,
                    owner,
                    ship.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
                )
            });
        fitted(ui, portrait, cell.shrink(3. * unit));
        let label = if own { &ship.name } else { &hull.hull_class };
        let hit = plate(ui, cell, ("fleet hull", id), label);
        if own && let Some(fit) = &ship.fitted {
            for (offset, damage, total, color) in [
                (0., ship.structure_damage, fit.quote.structure, AMBER),
                (4., ship.armor_damage, fit.quote.plating, ACCENT),
            ] {
                if damage > 0 && total > 0 {
                    let line = Rect::from_min_size(
                        cell.left_bottom() - vec2(0., (offset + 3.) * unit),
                        vec2(cell.width(), 2. * unit),
                    );
                    ui.painter().rect_filled(line, 0., Color32::DARK_RED);
                    let remaining = (1. - damage as f32 / total as f32).clamp(0., 1.);
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            line.min,
                            vec2(line.width() * remaining, line.height()),
                        ),
                        0.,
                        color,
                    );
                }
            }
        }
        if hit.hovered() {
            hovered = Some(label.as_str());
        }
        if own && hit.secondary_clicked() {
            action = Some(FleetAction::Detail(*id));
        }
        if hit.clicked() && available.contains(id) {
            if !map.selected_ships.remove(id) {
                map.selected_ships.insert(*id);
            }
            action = Some(FleetAction::Cue(41));
        }
    }
    picture(
        ui,
        frame(PanelArt::FleetStatus, PanelArt::FleetStatusLarge),
        area(0., footer, width, 37.),
    );
    if !available.is_empty() {
        let all = area(16., footer + 4., 48., 21.);
        if face(
            ui,
            all,
            all,
            &a.fleet_keys[&60],
            "Select all ships / clear selection",
        )
        .clicked()
        {
            if map.selected_ships == available {
                map.selected_ships.clear();
            } else {
                map.selected_ships = available;
            }
            action = Some(FleetAction::Cue(41));
        }
    }
    if !selectable {
        ui.painter().rect_filled(
            area(14., footer + 3., 52., 23.),
            1.,
            Color32::from_rgb(20, 22, 30),
        );
    }
    let label = if selectable {
        format!("{} / {} selected", map.selected_ships.len(), detected.len())
    } else {
        format!("{} visible ships", detected.len())
    };
    a.fonts[2].paint(
        ui.painter(),
        area(66., footer + 2., width - 77., 24.),
        &label,
        12. * unit,
        Color32::LIGHT_GREEN,
    );
    let info = area(2., footer + 33., width - 4., 39.);
    ui.painter()
        .rect_filled(info, 1., Color32::from_rgb(17, 19, 31));
    let location = orbit.map_or_else(
        || {
            g.known_route(c, viewer, f).map_or_else(
                || "Destination unknown".into(),
                |at| {
                    format!(
                        "{} · {}",
                        g.star_name(c, viewer, at).unwrap_or("Unexplored"),
                        turns(g.observed_eta(c, viewer, f, at))
                    )
                },
            )
        },
        |at| {
            format!(
                "Orbiting {}",
                g.star_name(c, viewer, at).unwrap_or("unexplored system")
            )
        },
    );
    let status = map.route_hint.as_deref().or(hovered).unwrap_or(&location);
    a.fonts[2].paint(
        ui.painter(),
        area(4., footer + 33., width - 8., 19.),
        status,
        12. * unit,
        ACCENT,
    );
    let hint = if !map.selected_ships.is_empty() {
        let range = g
            .selected_fuel_range(c, viewer, f.id, &map.selected_ships)
            .ok()?;
        if range.is_finite() {
            format!("Fuel {range:.1} pc / Click destination")
        } else {
            "Unlimited fuel / Click destination".into()
        }
    } else if selectable {
        "Select ships / Right-click to inspect".into()
    } else if own {
        if f.returning {
            "Fleet is withdrawing".into()
        } else {
            "Outside communications range".into()
        }
    } else {
        "Detected hulls".into()
    };
    a.fonts[2].paint(
        ui.painter(),
        area(4., footer + 52., width - 8., 17.),
        &hint,
        11. * unit,
        MUTED,
    );
    let button = |ui: &mut Ui, y, idx, label| {
        let rect = area(2., y, width - 3., 32.);
        face(ui, rect, rect, &a.fleet_keys[&idx], label)
    };
    if button(ui, close_y, if large { 66 } else { 72 }, "Close fleet").clicked() {
        map.close_fleet();
        return Some(FleetAction::Cue(40));
    }
    for (n, (key, ship)) in actions.into_iter().enumerate() {
        let y = close_y + (n + 1) as f32 * 32.;
        let reason = if key == FleetKey::Portal {
            g.portal_departure(viewer, f.id).err()
        } else if key == FleetKey::Transport && transports.is_empty() {
            Some(CommandError::Order("Select one or more troop transports"))
        } else {
            None
        };
        if let Some(err) = &reason
            && ui.rect_contains_pointer(area(
                2.,
                y,
                width - 3.,
                if key == FleetKey::Portal { 64. } else { 32. },
            ))
        {
            ui.painter()
                .rect_filled(info, 1., Color32::from_rgb(17, 19, 31));
            a.fonts[2].paint(ui.painter(), info, &err.to_string(), 12. * unit, AMBER);
        }
        ui.add_enabled_ui(reason.is_none(), |ui| {
            let hit = button(ui, y, key.face(large), key.label());
            if hit.clicked() {
                if let Some(ship) = ship {
                    action = Some(FleetAction::Settle(ship));
                } else if key == FleetKey::Transport {
                    map.close_fleet();
                    map.star = orbit;
                    map.world_order = Some(WorldOrder::Unload(f.id, transports.clone()));
                    action = Some(FleetAction::Cue(41));
                } else {
                    action = Some(FleetAction::Order(if key == FleetKey::Portal {
                        PlayerCommand::LaunchPortal {
                            fleet: f.id,
                            include_local_warships: false,
                        }
                    } else {
                        PlayerCommand::InspectTargets { fleet: f.id }
                    }));
                }
            }
            if let Some(e) = &reason {
                hit.on_disabled_hover_text(e.to_string());
            }
            if key == FleetKey::Portal {
                let all = ui.put(
                    area(2., y + 32., width - 3., 32.),
                    Button::new("All local warships to Antares"),
                );
                if all.clicked() {
                    action = Some(FleetAction::Order(PlayerCommand::LaunchPortal {
                        fleet: f.id,
                        include_local_warships: true,
                    }));
                }
                if let Some(e) = &reason {
                    all.on_disabled_hover_text(e.to_string());
                }
            }
        });
    }
    action
}

fn scroll_rows(ui: &mut Ui, a: &Art, p: Panel, rows: usize, first: &mut usize, unit: f32) -> bool {
    let max = rows - 3;
    let area = |x, y, w, h| p.area(x, y, w, h);
    let mut clicked = false;
    *first = (*first).min(max);
    if ui.rect_contains_pointer(area(0., 35., 217., 168.)) {
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel != 0. {
            *first = first
                .saturating_add_signed(if wheel > 0. { -1 } else { 1 })
                .min(max);
        }
    }
    for (index, y, offset, label) in [
        (58, 42., -1, "Previous fleet row"),
        (59, 174., 1, "Next fleet row"),
    ] {
        let frames = &a.fleet_keys[&index];
        let sz = frames[0].size_vec2();
        let rect = area(191., y, sz.x, sz.y);
        if face(ui, rect, rect, frames, label).clicked() {
            *first = first.saturating_add_signed(offset).min(max);
            clicked = true;
        }
    }
    let track = area(191., 66., 15., 106.);
    picture(ui, &a.panels[&PanelArt::FleetScroll], track);
    let response = ui.interact(track, ui.id().with("fleet scroll"), Sense::click_and_drag());
    if response.is_pointer_button_down_on()
        && let Some(pos) = response.interact_pointer_pos()
    {
        *first =
            (((pos.y - track.top()) / track.height()).clamp(0., 1.) * max as f32).round() as usize;
    }
    let y = track.top() + (track.height() - 8. * unit) * *first as f32 / max as f32;
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(track.left() + unit, y),
            vec2(track.width() - 2. * unit, 8. * unit),
        ),
        2.,
        MUTED,
    );
    clicked
}
