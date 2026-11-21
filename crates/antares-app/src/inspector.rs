use super::{art::*, campaign::turns, map::StarMap, primary};
use antares_sim::*;
use eframe::egui::*;

pub fn show(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    map: &mut StarMap,
    cmd: &mut Option<PlayerCommand>,
) {
    let human = &g.empires()[&g.player_empire()];
    if let Some(id) = map.fleet
        && let Some(f) = g.fleets().get(&id)
    {
        ui.horizontal(|ui| {
            ui.heading(format!("Fleet {}", id.0));
            ui.colored_label(MUTED, &g.empires()[&f.owner].name);
            if ui.small_button("Deselect").clicked() {
                map.fleet = None;
            }
        });
        ui.label(ship_names(g, f));
        if f.owner == human.id
            && let Ok(range) = g.fleet_fuel_range_pc(c, id)
        {
            ui.colored_label(
                ACCENT,
                format!("Fuel reach   {range:.1} pc from your colonies"),
            );
        }
        match f.location {
            FleetLocation::Orbiting(at) => {
                ui.small(format!("Orbiting {}", g.stars()[&at].name));
                if f.owner == human.id {
                    if let Some(dest) = map.star
                        && at != dest
                    {
                        let eta = turns(g.fleet_eta_turns(c, id, dest));
                        if ui
                            .add(primary(&format!(
                                "Move to {}  ·  {eta}",
                                g.stars()[&dest].name
                            )))
                            .clicked()
                        {
                            *cmd = Some(PlayerCommand::MoveFleet {
                                fleet_id: id,
                                destination: dest,
                            });
                        }
                    } else {
                        ui.colored_label(MUTED, "Right-click a star to set course.");
                    }
                }
            }
            FleetLocation::InTransit { destination, .. } => {
                ui.colored_label(
                    ACCENT,
                    format!(
                        "To {}  ·  {} remaining",
                        g.stars()[&destination].name,
                        turns(g.fleet_eta_turns(c, id, destination))
                    ),
                );
            }
        }
        ui.separator();
    }
    let Some(id) = map.star else { return };
    let s = &g.stars()[&id];
    let known = human.explored_stars.contains(&id);
    ui.horizontal(|ui| {
        ui.image((a.suns[s.class as usize].id(), vec2(44., 44.)));
        ui.vertical(|ui| {
            ui.heading(&s.name);
            ui.colored_label(
                MUTED,
                format!(
                    "{:?} star  ·  {}",
                    s.class,
                    if known { "Explored" } else { "Unexplored" }
                ),
            );
        });
    });
    if !known {
        ui.label("Send a fleet to survey this system.");
        return;
    }
    let mut colony_fleet = None;
    for f in g
        .fleets()
        .values()
        .filter(|f| f.location == FleetLocation::Orbiting(id))
    {
        if f.owner == human.id
            && f.ships.iter().any(|s| {
                c.hulls()
                    .get(&g.ships()[s].hull_id)
                    .is_some_and(|h| h.can_colonize)
            })
        {
            colony_fleet = Some(f.id);
        }
        if ui
            .selectable_label(
                map.fleet == Some(f.id),
                format!("Fleet {}   ·   {}", f.id.0, ship_names(g, f)),
            )
            .clicked()
        {
            map.fleet = Some(f.id);
        }
    }
    for pid in &s.planets {
        let planet = &g.planets()[pid];
        ui.push_id(pid, |ui| {
            ui.separator();
            ui.horizontal(|ui| {
                let t = &a.planets[planet.climate as usize * 5 + planet.size as usize];
                ui.image((t.id(), vec2(55. * t.aspect_ratio(), 55.)));
                ui.vertical(|ui| {
                    ui.strong(format!(
                        "Orbit {}   ·   {:?}",
                        planet.orbit + 1,
                        planet.climate
                    ));
                    ui.label(format!("{:?}  ·  {:?}", planet.size, planet.richness));
                    ui.small(format!(
                        "Base capacity {} population",
                        planet.base_max_population()
                    ));
                });
            });
            if let Some(colony) = planet.colony_id.map(|id| &g.colonies()[&id]) {
                if colony.owner == human.id {
                    colony_controls(ui, g, c, colony, cmd);
                } else {
                    ui.colored_label(MUTED, format!("{} colony", g.empires()[&colony.owner].name));
                }
            } else if let Some(fleet_id) = colony_fleet
                && ui.add(primary("Colonize")).clicked()
            {
                *cmd = Some(PlayerCommand::ColonizePlanet {
                    fleet_id,
                    planet_id: *pid,
                });
            }
        });
    }
}
fn ship_names(g: &GameState, f: &Fleet) -> String {
    f.ships
        .iter()
        .map(|id| g.ships()[id].name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
fn colony_controls(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    colony: &Colony,
    cmd: &mut Option<PlayerCommand>,
) {
    let yields = match g.colony_yields(c, colony.id) {
        Ok(y) => y,
        Err(e) => {
            ui.colored_label(AMBER, e.to_string());
            return;
        }
    };
    ui.strong(&colony.name);
    ui.label(format!(
        "{} / {} population",
        colony.population, yields.max_population
    ));
    let growth_eta = yields
        .turns_to_growth
        .map(|t| format!("   ·   next citizen in {t}t"))
        .unwrap_or_default();
    ui.add(
        ProgressBar::new(colony.growth_progress as f32 / 1000.).text(format!(
            "Growth  {}%{growth_eta}",
            colony.growth_progress / 10
        )),
    );
    let counts = [colony.farmers, colony.workers, colony.scientists];
    let roles = ["Farmers", "Workers", "Scientists"];
    Grid::new("jobs").show(ui, |ui| {
        for (i, label) in roles.iter().enumerate() {
            ui.label(*label);
            ui.monospace(counts[i].to_string());
            for add in [false, true] {
                let partner = match i {
                    0 => [1, 2],
                    1 => [2, 0],
                    _ => [1, 0],
                }
                .into_iter()
                .find(|&j| !add || counts[j] > 0);
                let transfer = partner.and_then(|j| {
                    if add {
                        Some((j, i))
                    } else {
                        (counts[i] > 0).then_some((i, j))
                    }
                });
                let button =
                    ui.add_enabled(transfer.is_some(), Button::new(if add { "+" } else { "−" }));
                if let Some((from, to)) = transfer
                    && button
                        .on_hover_text(format!("{} → {}", roles[from], roles[to]))
                        .clicked()
                {
                    let mut jobs = counts;
                    jobs[from] -= 1;
                    jobs[to] += 1;
                    *cmd = Some(PlayerCommand::SetPopulationJobs {
                        colony_id: colony.id,
                        farmers: jobs[0],
                        workers: jobs[1],
                        scientists: jobs[2],
                    });
                }
            }
            ui.end_row();
        }
    });
    ui.colored_label(
        ACCENT,
        format!(
            "Food {:+}   ·   Production {}   ·   Research {}",
            yields.food_net, yields.production, yields.research
        ),
    );
    ui.small(format!("Maintenance {} BC/turn", yields.maintenance));
    let built: Vec<_> = colony
        .buildings
        .iter()
        .map(|id| {
            c.buildings()
                .get(id)
                .map_or(id.as_str(), |b| b.name.as_str())
        })
        .collect();
    ui.label(format!(
        "Buildings   {}",
        if built.is_empty() {
            "None".into()
        } else {
            built.join(", ")
        }
    ));
    ui.separator();
    ui.strong("Build queue");
    let mut pending_cost = 0i64;
    for (i, item) in colony.build_queue.iter().enumerate() {
        let (name, cost) = match item {
            BuildItem::Building(id) => c.buildings().get(id).map(|b| (b.name.as_str(), b.cost)),
            BuildItem::Ship(id) => c.hulls().get(id).map(|h| (h.name.as_str(), h.cost)),
        }
        .unwrap_or(("Unknown item", 0));
        pending_cost += i64::from(cost);
        ui.horizontal(|ui| {
            ui.label(format!("{}. {name}", i + 1));
            if ui.small_button("Remove").clicked() {
                let mut queue = colony.build_queue.clone();
                queue.remove(i);
                *cmd = Some(PlayerCommand::SetBuildQueue {
                    colony_id: colony.id,
                    queue,
                });
            }
        });
        if i == 0 {
            ui.add(
                ProgressBar::new(colony.production_stored as f32 / cost.max(1) as f32).text(
                    format!(
                        "{} / {cost}   ·   {}",
                        colony.production_stored,
                        yields
                            .turns_to_build_front
                            .map_or_else(|| "0 PP/turn".into(), |n| format!("{n}t"))
                    ),
                ),
            );
        }
    }
    if yields.turns_to_build_front.is_none()
        && !colony.build_queue.is_empty()
        && colony.workers == 0
    {
        if let Some(t) = yields.turns_to_growth
            && yields.food_net > 0
        {
            ui.colored_label(
                AMBER,
                format!("Next worker in {t}t. Use Workers + to start building now."),
            );
        } else {
            ui.colored_label(AMBER, "Use Workers + to assign someone to industry.");
        }
    }
    if colony.build_queue.is_empty() {
        ui.small(format!(
            "Empty · {} production stored",
            colony.production_stored
        ));
    }
    let known = &g.empires()[&colony.owner].known_techs;
    let unlocked = |tech: &Option<String>| tech.as_ref().is_none_or(|id| known.contains(id));
    ComboBox::from_id_salt("queue")
        .selected_text("Add to queue…")
        .show_ui(ui, |ui| {
            let mut option = |item: BuildItem, name: &str, cost: i32| {
                let remaining = (pending_cost + i64::from(cost)
                    - i64::from(colony.production_stored))
                .max(0) as u64;
                let eta = if remaining == 0 {
                    "1t".into()
                } else if yields.production > 0 {
                    format!("{}t", remaining.div_ceil(yields.production as u64))
                } else {
                    "0 PP/turn".into()
                };
                if ui
                    .selectable_label(false, format!("{name}   ·   {cost} PP   ·   {eta}"))
                    .clicked()
                {
                    let mut queue = colony.build_queue.clone();
                    queue.push(item);
                    *cmd = Some(PlayerCommand::SetBuildQueue {
                        colony_id: colony.id,
                        queue,
                    });
                }
            };
            for b in c.buildings().values() {
                let item = BuildItem::Building(b.id.clone());
                if unlocked(&b.requires_tech)
                    && !colony.buildings.contains(&b.id)
                    && !colony.build_queue.contains(&item)
                {
                    option(item, &b.name, b.cost);
                }
            }
            for h in c.hulls().values() {
                if unlocked(&h.requires_tech) {
                    option(BuildItem::Ship(h.id.clone()), &h.name, h.cost);
                }
            }
        });
}
