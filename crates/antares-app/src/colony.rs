use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub enum ColonyAction {
    Return,
    Change,
    Transport,
    Accounts,
}
pub fn details<'a>(c: &'a ContentRegistry, item: &'a BuildItem) -> (&'a str, i32) {
    match item {
        BuildItem::Project(id) => c.projects().get(id).map(|p| (p.name.as_str(), p.cost)),
        BuildItem::Building(id) | BuildItem::Site(id, _) => {
            c.buildings().get(id).map(|b| (b.name.as_str(), b.cost))
        }
        BuildItem::Ship(id) => c.hulls().get(id).map(|h| (h.name.as_str(), h.cost)),
    }
    .unwrap_or(("Unknown project", 0))
}

pub fn surface(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    colony: &Colony,
    selected: &mut Option<ResidentId>,
    command: &mut Option<PlayerCommand>,
) -> Option<ColonyAction> {
    let p = Panel::scene(ui);
    let planet = &g.planets()[&colony.planet_id];
    let terrain = &a.landscapes[planet.climate as usize * 3 + usize::from(planet.variant) % 3];
    picture(ui, &a.panels[&PanelArt::ColonySky], p.rect);
    picture(ui, terrain, p.rect);
    let homes = [
        (156., 274.),
        (351., 286.),
        (234., 314.),
        (408., 338.),
        (319., 365.),
        (162., 392.),
        (464., 418.),
        (265., 437.),
    ];
    for (i, &(x, y)) in homes
        .iter()
        .take((colony.population() / 3 + 1) as usize)
        .enumerate()
    {
        let tex = &a.housing[(i + colony.planet_id.0 as usize) % a.housing.len()];
        let width = 39. + i as f32 * 3.;
        fitted(
            ui,
            tex,
            p.area(x - width / 2., y - width * 0.8, width, width * 0.8),
        );
    }
    let structures: Vec<_> = colony
        .buildings
        .iter()
        .filter_map(|id| {
            let b = c.buildings().get(id)?;
            let product = b.original_product?;
            Some((
                b,
                a.structures.get(&product)?,
                matches!(product, 3 | 8 | 14 | 40 | 41),
            ))
        })
        .collect();
    let ground_count = structures.iter().filter(|(_, _, orbit)| !*orbit).count();
    let rows = ground_count.div_ceil(5).clamp(2, 5);
    let columns = ground_count.div_ceil(rows).max(3);
    let width = (440. / columns as f32).min(94.);
    let height = (170. / rows as f32).min(73.);
    let mut ground = 0;
    let mut satellite = 0;
    for (building, tex, orbital) in structures {
        let rect = if orbital {
            satellite += 1;
            p.area(210. + satellite as f32 * 40., 154., 39., 40.)
        } else {
            let col = ground % columns;
            let row = ground / columns;
            ground += 1;
            let x = 64. + (col as f32 + 0.5) * 440. / columns as f32;
            let y = 266. + (row as f32 + 0.7) * 170. / rows as f32;
            p.area(x - width / 2., y - height, width, height)
        };
        fitted(ui, tex, rect);
        ui.interact(rect, ui.id().with(&building.id), Sense::hover())
            .on_hover_text(&building.name);
    }
    picture(ui, &a.panels[&PanelArt::Colony], p.rect);
    let y = match g.colony_yields(c, colony.id) {
        Ok(y) => y,
        Err(e) => {
            ui.colored_label(AMBER, e.to_string());
            return None;
        }
    };
    let race = &c.races()[&g.empires()[&colony.owner].race_id];
    p.text(
        ui,
        p.area(4., 0., 632., 17.),
        format!("Colony of {}     ·     {}", colony.name, race.name),
        14.,
        Color32::from_rgb(190, 183, 225),
    );
    let globe = &a.colony_planets[planet.climate as usize * 5 + planet.size as usize];
    let size = globe.size_vec2();
    fitted(
        ui,
        globe,
        p.area(23. - size.x / 2., 43. - size.y / 2., size.x, size.y),
    );
    p.text(
        ui,
        p.area(37., 28., 72., 27.),
        format!("Orbit {}", planet.orbit + 1),
        13.,
        MUTED,
    );
    p.text(
        ui,
        p.area(7., 57., 106., 23.),
        format!("{:?}", planet.climate),
        15.,
        AMBER,
    );
    p.text(
        ui,
        p.area(6., 85., 107., 19.),
        format!("{:?} · {:?}", planet.size, planet.richness),
        10.,
        MUTED,
    );
    p.text(
        ui,
        p.area(6., 115., 107., 22.),
        format!("Pop {} / {}", colony.population(), y.max_population),
        13.,
        Color32::WHITE,
    );
    p.text(
        ui,
        p.area(127., 30., 177., 25.),
        "Colony output",
        14.,
        AMBER,
    );
    for (i, (label, value)) in [
        ("Food", format!("{:+}", y.food_net)),
        (
            "PP",
            format!(
                "{} gross · {} cleanup · {} net",
                y.gross_production, y.cleanup, y.production
            ),
        ),
        ("Research", format!("{} RP", y.research)),
    ]
    .iter()
    .enumerate()
    {
        p.text(
            ui,
            p.area(128., 61. + i as f32 * 20., 175., 20.),
            format!("{label}   {value} / turn"),
            12.,
            Color32::WHITE,
        );
    }
    let growth = y.turns_to_growth.map_or_else(
        || format!("Growth {:+}k/turn", y.growth.values().sum::<i32>()),
        |t| format!("Next citizen in {t}t"),
    );
    p.text(
        ui,
        p.area(128., 124., 175., 20.),
        format!("{growth} · Morale {:+}%", y.morale),
        10.,
        MUTED,
    );
    p.text(
        ui,
        p.area(310., 29., 200., 26.),
        "Population assignments",
        13.,
        AMBER,
    );
    let picked = selected.and_then(|id| colony.residents.iter().find(|r| r.id == id));
    let species_label = |r: &Resident| match &r.species {
        Species::Stock(id) => c
            .races()
            .get(id)
            .map_or(id.as_str(), |s| s.name.as_str())
            .to_owned(),
        Species::Native => "Native".into(),
        Species::Android => "Android".into(),
    };
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let released = ui.input(|i| i.pointer.any_released());
    let mut dropped = false;
    for (i, job) in Job::ALL.into_iter().enumerate() {
        let top = 57. + i as f32 * 31.;
        let area = p.area(309., top, 201., 29.);
        let order = picked.map(|r| g.check_assignment(c, colony, r, job));
        let label = p.area(309., top, 65., 27.);
        let color = match &order {
            Some(Ok(())) => Color32::LIGHT_GREEN,
            Some(Err(_)) => MUTED,
            None => Color32::WHITE,
        };
        p.text(
            ui,
            label,
            format!("{job:?} {}", colony.jobs(job)),
            11.,
            color,
        );
        let target = ui.interact(label, ui.id().with(("job", i)), Sense::click());
        if let Some(r) = picked {
            let hot = pointer.is_some_and(|pos| area.contains(pos));
            let reason = order.as_ref().and_then(|o| o.as_ref().err());
            let text = if let Some(e) = reason {
                e.to_string()
            } else if hot {
                let mut preview = g.clone();
                preview
                    .apply_command(
                        c,
                        colony.owner,
                        PlayerCommand::AssignResident {
                            colony_id: colony.id,
                            resident_id: r.id,
                            job,
                        },
                    )
                    .and_then(|_| preview.colony_yields(c, colony.id))
                    .map(|next| {
                        format!(
                            "{} #{} as {job:?}\nFood {:+} · {} net PP · {} RP\nHead ETA {}",
                            species_label(r),
                            r.id.0,
                            next.food_net,
                            next.production,
                            next.research,
                            next.turns_to_build_front
                                .map_or("—".into(), |t| format!("{t}t"))
                        )
                    })
                    .unwrap_or_else(|e| e.to_string())
            } else {
                String::new()
            };
            let clicked = target.on_hover_text(text).clicked();
            if clicked || (hot && released && ui.ctx().drag_stopped_id().is_some()) {
                *command = Some(PlayerCommand::AssignResident {
                    colony_id: colony.id,
                    resident_id: r.id,
                    job,
                });
                if reason.is_none() {
                    *selected = None;
                }
                dropped = true;
            }
        }
        let portraits = p.area(375., top, 134., 29.);
        ui.scope_builder(UiBuilder::new().max_rect(portraits), |ui| {
            ScrollArea::horizontal()
                .id_salt((colony.id, i))
                .max_height(portraits.height())
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        for r in colony.residents.iter().filter(|r| r.job == job) {
                            let idx = match &r.species {
                                Species::Stock(id) => {
                                    c.races()[id].original_index.unwrap_or(5).min(12) * 3 + i
                                }
                                Species::Native => 40,
                                Species::Android => 39,
                            };
                            let (rect, hit) = ui.allocate_exact_size(
                                p.area(0., 0., 19., 23.).size(),
                                Sense::click_and_drag(),
                            );
                            fitted(ui, &a.citizens[idx], rect);
                            if *selected == Some(r.id) {
                                ui.painter().rect_stroke(
                                    rect,
                                    2.,
                                    Stroke::new(2_f32, AMBER),
                                    StrokeKind::Inside,
                                );
                            }
                            if hit.clicked() || hit.drag_started() {
                                *selected = Some(r.id);
                            }
                            hit.on_hover_text(format!(
                                "{} #{} · {job:?}",
                                species_label(r),
                                r.id.0
                            ));
                        }
                    });
                });
        });
    }
    if let Some(r) = picked {
        let strip = p.area(10., 151., 488., 26.);
        ui.painter()
            .rect_filled(strip, 2., Color32::from_black_alpha(220));
        p.text(
            ui,
            strip,
            format!(
                "{} #{} · {:?}     Choose a highlighted job     Esc to cancel",
                species_label(r),
                r.id.0,
                r.job
            ),
            12.,
            Color32::WHITE,
        );
        if ui
            .put(p.area(500., 151., 110., 26.), Button::new("Transport…"))
            .clicked()
        {
            return Some(ColonyAction::Transport);
        }
        if released && ui.ctx().drag_stopped_id().is_some() && !dropped {
            *selected = None;
        }
    }
    if let Some(item) = colony.build_queue.first() {
        if let Some(tex) = a.project(c, item) {
            fitted(ui, tex, p.area(538., 32., 78., 42.));
        }
        let name = item.label(c);
        let cost = g.project_cost(c, colony, item).unwrap_or(0);
        p.text(ui, p.area(524., 75., 105., 15.), name, 10., AMBER);
        let eta = y
            .turns_to_build_front
            .map_or_else(|| "Assign industry".into(), |n| format!("{n}t"));
        p.text(
            ui,
            p.area(523., 94., 107., 16.),
            format!(
                "{}/{cost} · {eta}",
                colony.production_stored + colony.paid_work
            ),
            10.,
            Color32::WHITE,
        );
    } else {
        p.text(ui, p.area(526., 43., 102., 45.), "Idle", 13., MUTED);
    }
    let change = p.area(518., 122., 65., 25.);
    if plate(ui, change, "change", "Change production")
        .on_hover_text("Change production")
        .clicked()
    {
        return Some(ColonyAction::Change);
    }
    for rect in [p.area(589., 122., 42., 25.), p.area(552., 425., 86., 25.)] {
        ui.painter()
            .rect_filled(rect, 2., Color32::from_black_alpha(150));
    }
    if ui
        .put(p.area(586., 122., 48., 25.), Button::new("Buy…"))
        .clicked()
        || ui
            .put(
                p.area(508., 424., 123., 25.),
                Button::new(if colony.auto_build {
                    "Auto Build · Sell…"
                } else {
                    "Manual · Sell…"
                }),
            )
            .clicked()
    {
        return Some(ColonyAction::Accounts);
    }
    if plate(
        ui,
        p.area(550., 455., 89., 25.),
        "return",
        "Return to galaxy",
    )
    .clicked()
    {
        return Some(ColonyAction::Return);
    }
    None
}
