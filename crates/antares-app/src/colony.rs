use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub enum ColonyAction {
    Sister(ColonyId),
    Return,
    Change,
    Transport,
    Accounts,
    Sale(String),
    Help(String),
    Leaders(Option<LeaderId>),
}
pub fn surface(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    colony: &Colony,
    selected: &mut Vec<ResidentId>,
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
            let product = b.original_product;
            Some((
                b,
                product.and_then(|id| a.structures.get(&id)),
                matches!(product, Some(3 | 8 | 14 | 40 | 41)),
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
        if let Some(tex) = tex {
            fitted(ui, tex, rect);
        } else {
            ui.painter()
                .rect_filled(rect, 2., Color32::from_black_alpha(180));
            p.text(ui, rect, &building.name, 11., AMBER);
        }
        if !colony.occupation.vacant && selected.is_empty() {
            let hit = plate(ui, rect, &building.id, &building.name).on_hover_text(&building.name);
            if hit.hovered() {
                ui.painter()
                    .rect_stroke(rect, 2., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
            }
            if hit.secondary_clicked() {
                if let Some(body) = building
                    .original_product
                    .and(building.requires_tech.as_ref())
                    .and_then(|id| c.techs().get(id))
                    .and_then(|t| t.application)
                    .and_then(|index| a.help_topics.get(index as usize))
                    .filter(|s| !s.is_empty())
                {
                    return Some(ColonyAction::Help(format!("{}\n{body}", building.name)));
                }
                return Some(ColonyAction::Help(format!(
                    "{}\nConstruction {} PP · upkeep {} BC before climate adjustments\nCommand capacity {:+}",
                    building.name,
                    building.cost,
                    building.maintenance,
                    building.effects.command_points
                )));
            }
            if hit.clicked() {
                return Some(ColonyAction::Sale(building.id.clone()));
            }
        }
    }
    picture(ui, &a.panels[&PanelArt::Colony], p.rect);
    if colony.occupation.vacant {
        p.text(
            ui,
            p.area(4., 0., 632., 24.),
            format!(
                "{} · no residents · {} remaining facilities",
                colony.name,
                colony.buildings.len()
            ),
            14.,
            Color32::WHITE,
        );
        return ui
            .put(p.area(550., 455., 89., 25.), Button::new("Return"))
            .clicked()
            .then_some(ColonyAction::Return);
    }
    let y = match g.colony_yields(c, colony.id) {
        Ok(y) => y,
        Err(e) => {
            ui.colored_label(AMBER, e.to_string());
            return None;
        }
    };
    let race = g.empires()[&colony.owner].race(c);
    p.text(
        ui,
        p.area(4., 0., 632., 17.),
        if g.monsters().orion == Some(colony.star_id) {
            format!(
                "Colony of {}  ·  {}  ·  Guardian victory {} pts",
                colony.name,
                race.name,
                g.orion_score(colony.owner)
            )
        } else {
            format!(
                "Colony of {}     ·     {}     ·     Pop {} / {}",
                colony.name,
                race.name,
                colony.population(),
                y.max_population
            )
        },
        14.,
        Color32::from_rgb(190, 183, 225),
    );
    let conquered = colony.residents.iter().filter(|r| r.conquered).count();
    if conquered > 0
        || colony.occupation.eradicate
        || colony
            .residents
            .iter()
            .any(|r| r.species == Species::Native)
    {
        let rect = p.area(6., 382., 396., 55.);
        ui.painter()
            .rect_filled(rect, 3., Color32::from_black_alpha(225));
        p.text(
            ui,
            p.area(12., 385., 380., 22.),
            format!(
                "{} occupied · assimilation {} / 240 · {} garrison",
                conquered, colony.occupation.assimilation, colony.occupation.marines
            ),
            12.,
            Color32::WHITE,
        );
        if g.empires()[&colony.owner].race(c).government != Government::Democracy
            && ui
                .put(
                    p.area(13., 409., 174., 24.),
                    Button::new(if colony.occupation.eradicate {
                        "Resume assimilation"
                    } else {
                        "Order eradication"
                    }),
                )
                .clicked()
        {
            *command = Some(PlayerCommand::Eradication {
                colony: colony.id,
                enabled: !colony.occupation.eradicate,
            });
        }
    }
    let strip = p.area(7., 24., 105., 122.);
    let star = &g.stars()[&colony.star_id];
    let next = ui
        .scope_builder(UiBuilder::new().max_rect(strip), |ui| {
            ScrollArea::vertical()
                .id_salt(("colony system", star.id))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    for id in &star.planets {
                        let world = &g.planets()[id];
                        let owned = world
                            .colony_id
                            .and_then(|id| g.colonies().get(&id))
                            .filter(|col| col.owner == colony.owner && !col.outpost);
                        let name = owned.map_or_else(
                            || format!("{} {}", star.name, world.orbit + 1),
                            |col| col.name.clone(),
                        );
                        let settled = world.colony_id.and_then(|id| g.colonies().get(&id));
                        let climate = settled.map_or(world.climate, |col| g.effective_climate(col));
                        let details = match world.body {
                            Body::Planet => format!(
                                "{:?} · {:?} · {:?} minerals · {:?} gravity",
                                world.size, climate, world.richness, world.gravity
                            ),
                            Body::GasGiant => "Gas giant".into(),
                            Body::AsteroidBelt => "Asteroid belt".into(),
                        };
                        let (first, second) = if let Some(col) = settled.filter(|col| !col.outpost)
                        {
                            let species = &g.empires()[&col.owner];
                            let capacity = col
                                .residents
                                .iter()
                                .map(|r| &r.species)
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .filter_map(|s| g.species_limit(c, world, col.owner, s).ok())
                                .max()
                                .unwrap_or(0);
                            (
                                name.clone(),
                                format!(
                                    "{} {}/{}",
                                    species.race(c).name,
                                    col.population(),
                                    capacity
                                ),
                            )
                        } else if world.body == Body::Planet {
                            (
                                format!("{:?} {:?}", world.size, climate),
                                format!("{:?} / {:?} G", world.richness, world.gravity),
                            )
                        } else {
                            (name.clone(), details.clone())
                        };
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(strip.width() - 3., strip.height() / 5.),
                            Sense::click(),
                        );
                        let image = match world.body {
                            Body::Planet => &a.planets[climate as usize * 5 + world.size as usize],
                            Body::GasGiant => &a.gas_giant,
                            Body::AsteroidBelt => &a.belts[0],
                        };
                        fitted(
                            ui,
                            image,
                            Rect::from_min_size(rect.min, Vec2::splat(rect.height())),
                        );
                        let label =
                            Rect::from_min_max(rect.min + vec2(rect.height() + 2., 0.), rect.max);
                        let mut top = label;
                        top.max.y = label.center().y;
                        for (line, area, color) in [
                            (
                                &first,
                                top,
                                if *id == colony.planet_id {
                                    AMBER
                                } else {
                                    Color32::WHITE
                                },
                            ),
                            (&second, top.translate(vec2(0., top.height())), MUTED),
                        ] {
                            a.fonts[1].paint_aligned(
                                ui.painter(),
                                area,
                                line,
                                area.height(),
                                color,
                                Align::Min,
                            );
                        }
                        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
                        if resp.on_hover_text(format!("{name} · {details}")).clicked() {
                            return Some(match owned {
                                Some(col) if col.id != colony.id => ColonyAction::Sister(col.id),
                                _ => ColonyAction::Help(format!("{name}\n{details}")),
                            });
                        }
                    }
                    None
                })
                .inner
        })
        .inner;
    if next.is_some() {
        return next;
    }
    let resources = [
        (
            "Cash",
            3,
            y.gross_income - y.maintenance,
            format!(
                "Gross income {} BC (including {} BC industry tax)\nUpkeep {} BC\nNet {:+} BC / turn",
                y.gross_income,
                y.tax,
                y.maintenance,
                y.gross_income - y.maintenance
            ),
        ),
        (
            "Food",
            0,
            y.food_net,
            format!(
                "Produced {} · demand {}\nLocal balance {:+} · imported {} · exported {}\nAfter deliveries {:+} food / turn",
                y.food_produced, y.food_demand, y.local_net, y.imports, y.exports, y.food_net
            ),
        ),
        (
            "Industry",
            1,
            y.production,
            format!(
                "Gross {} PP · cleanup {} PP\nResidents {} PP · replication {} PP · tax {} PP\nAvailable {} PP / turn",
                y.gross_production,
                y.cleanup,
                y.industry_demand,
                2 * y.replicated,
                y.tax,
                y.production
            ),
        ),
        (
            "Research",
            2,
            y.research,
            format!(
                "Scientists {} RP · facilities {} RP\nTotal {} RP / turn",
                y.scientist_research,
                y.research - y.scientist_research,
                y.research
            ),
        ),
    ];
    for (i, (label, icon, total, detail)) in resources.into_iter().enumerate() {
        let top = 32. + 30. * i as f32;
        let rect = p.area(128., top, 174., 26.);
        let magnitude = total.unsigned_abs();
        let count = magnitude / 10 + magnitude % 10;
        // A modded output too dense for individual icons still has its exact numeric label.
        let visible = count.min(32);
        let step = (61. / visible.saturating_sub(1).max(1) as f32).min(16.);
        for index in 0..visible {
            let entry = icon + if index < magnitude / 10 { 4 } else { 0 };
            fitted(
                ui,
                &a.colony_icons[entry],
                p.area(128. + index as f32 * step, top, 16., 23.),
            );
        }
        a.fonts[1].paint(
            ui.painter(),
            p.area(207., top, 95., 25.),
            &format!("{label} {total:+}"),
            rect.height() * 0.62,
            if total < 0 { Color32::LIGHT_RED } else { AMBER },
        );
        if plate(ui, rect, label, label)
            .on_hover_text(format!("{label} breakdown"))
            .clicked()
            && selected.is_empty()
        {
            return Some(ColonyAction::Help(format!(
                "{} · {label}\n{detail}",
                colony.name
            )));
        }
    }
    let mood = p.area(310., 32., 200., 23.);
    let gov = match race.government {
        Government::Feudal => 0,
        Government::Dictatorship => 1,
        Government::Democracy => 2,
        Government::Unification => 3,
    };
    fitted(ui, &a.colony_icons[19 + gov], p.area(310., 32., 23., 23.));
    a.fonts[1].paint(
        ui.painter(),
        p.area(338., 32., 168., 23.),
        &format!("Morale {:+}%", y.morale),
        mood.height() * 0.7,
        AMBER,
    );
    if plate(ui, mood, "morale", "Colony morale").clicked() {
        return Some(ColonyAction::Help(format!(
            "{} · {:?}\nMorale {:+}% · growth {:+}k per turn",
            colony.name,
            race.government,
            y.morale,
            y.growth.values().sum::<i32>()
        )));
    }
    let held = selected.clone();
    let picked = held
        .first()
        .and_then(|id| colony.residents.iter().find(|r| r.id == *id));
    if picked.is_some() && ui.input(|i| i.pointer.secondary_clicked()) {
        selected.clear();
        return None;
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let released = ui.input(|i| i.pointer.any_released());
    let mut dropped = false;
    for (i, job) in Job::ALL.into_iter().enumerate() {
        let (label, portraits) = workforce_row(p, job);
        let order = picked.map(|_| {
            colony
                .residents
                .iter()
                .filter(|r| held.contains(&r.id))
                .try_for_each(|r| g.check_assignment(c, colony, r, job))
        });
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
        let target = ui.interact(
            if picked.is_some() {
                label.union(portraits)
            } else {
                label
            },
            ui.id().with(("job", i)),
            Sense::click(),
        );
        if let Some(r) = picked {
            let hot = pointer.is_some_and(|pos| label.union(portraits).contains(pos));
            let reason = order.as_ref().and_then(|o| o.as_ref().err());
            let text = if let Some(e) = reason {
                e.to_string()
            } else if hot {
                let mut preview = g.clone();
                preview
                    .apply_command(
                        c,
                        colony.owner,
                        PlayerCommand::AssignResidents {
                            colony_id: colony.id,
                            residents: held.clone(),
                            job,
                        },
                    )
                    .and_then(|_| preview.colony_yields(c, colony.id))
                    .map(|next| {
                        format!(
                            "{} #{} as {job:?}\nFood {:+} · {} net PP · {} RP\nHead ETA {}",
                            species_label(g, c, colony.owner, r),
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
                *command = Some(PlayerCommand::AssignResidents {
                    colony_id: colony.id,
                    residents: held.clone(),
                    job,
                });
                if reason.is_none() {
                    selected.clear();
                }
                dropped = true;
            }
        }
        resident_portraits(
            ui,
            portraits,
            job,
            colony,
            (g, c),
            (&a.citizens, &a.mod_portraits),
            selected,
        );
    }
    if let Some(r) = picked {
        let strip = p.area(10., 151., 488., 26.);
        ui.painter()
            .rect_filled(strip, 2., Color32::from_black_alpha(220));
        p.text(
            ui,
            strip,
            format!(
                "{} {} · {:?}     Choose a job     Esc to cancel",
                held.len(),
                species_label(g, c, colony.owner, r),
                r.job
            ),
            12.,
            Color32::WHITE,
        );
        if let (Some(pos), Some(tex)) = (
            pointer,
            Art::citizen(&a.citizens, &a.mod_portraits, c, &r.species, r.job as usize),
        ) {
            let rect = Rect::from_min_size(pos + vec2(12., 14.), vec2(27., 30.));
            fitted(ui, tex, rect);
            ui.painter().text(
                rect.right_bottom(),
                Align2::LEFT_BOTTOM,
                held.len().to_string(),
                FontId::proportional(14.),
                Color32::WHITE,
            );
        }
        if held.len() == 1
            && ui
                .put(p.area(500., 151., 110., 26.), Button::new("Transport…"))
                .clicked()
        {
            return Some(ColonyAction::Transport);
        }
        if released && ui.ctx().drag_stopped_id().is_some() && !dropped {
            selected.clear();
        }
    }
    let policy = p.area(525., 24., 105., 15.);
    a.fonts[1].paint(
        ui.painter(),
        policy,
        if colony.auto_build {
            "Auto Build"
        } else {
            "Manual"
        },
        policy.height(),
        AMBER,
    );
    if plate(ui, policy, "surface policy", "Toggle automatic production")
        .on_hover_text("Toggle Auto Build")
        .clicked()
    {
        *command = Some(PlayerCommand::Policy {
            colony_id: colony.id,
            auto_build: !colony.auto_build,
            repeat: colony.repeat,
        });
    }
    if let Some(item) = colony.build_queue.first() {
        if let Some(tex) = a.project(c, item, g.empires()[&colony.owner].race(c).original_index) {
            fitted(ui, tex, p.area(538., 41., 78., 34.));
        }
        let name = item.label(c);
        let cost = g.project_cost(c, colony, item).unwrap_or(0);
        let title = if colony.paid_work > 0 {
            format!("Paid · {name}")
        } else {
            name.to_owned()
        };
        p.text(ui, p.area(524., 75., 105., 15.), title, 10., AMBER);
        let eta = if matches!(item,BuildItem::Project(k) if matches!(c.projects()[k].kind,ProjectKind::Housing|ProjectKind::TradeGoods))
        {
            "Ongoing".into()
        } else {
            y.turns_to_build_front
                .map_or_else(|| "Assign industry".into(), |n| format!("{n}t"))
        };
        p.text(
            ui,
            p.area(523., 94., 107., 16.),
            if cost == 0 {
                eta
            } else {
                format!(
                    "{}/{cost} · {eta}",
                    colony.production_stored + colony.paid_work
                )
            },
            10.,
            Color32::WHITE,
        );
    } else {
        p.text(ui, p.area(526., 43., 102., 45.), "Idle", 13., MUTED);
    }
    let owner = &g.empires()[&colony.owner];
    let mut troop_x = 4.;
    for (label, count, variant) in [
        (
            "Marines",
            colony.occupation.marines,
            usize::from(owner.known_techs.contains("powered_armor")),
        ),
        (
            "Armor",
            colony.occupation.armor,
            2 + usize::from(owner.known_techs.contains("battleoids")),
        ),
    ] {
        if count == 0 {
            continue;
        }
        let compact = colony
            .occupation
            .marines
            .saturating_add(colony.occupation.armor)
            > 8;
        let visible = if compact { 1 } else { count };
        let width = 28. * (visible as f32 + f32::from(compact));
        if let Some(tex) = race
            .original_index
            .and_then(|i| a.garrison_icons.get(i * 4 + variant))
            .or_else(|| a.portrait(&race))
        {
            for i in 0..visible {
                fitted(ui, tex, p.area(troop_x + 28. * i as f32, 440., 28., 39.));
            }
        }
        let area = p.area(troop_x, 440., width, 39.);
        if compact {
            a.fonts[1].paint(
                ui.painter(),
                p.area(troop_x + width - 28., 450., 28., 25.),
                &count.to_string(),
                area.height() * 0.45,
                AMBER,
            );
        }
        if plate(ui, area, label, label)
            .on_hover_text(format!("{count} {label}"))
            .clicked()
        {
            return Some(ColonyAction::Help(format!(
                "{} garrison\n{} defending marines · {} armor",
                colony.name, colony.occupation.marines, colony.occupation.armor
            )));
        }
        troop_x += width + 4.;
    }
    let governor = g.officers().values().find_map(|officer| {
        if officer.owner == Some(colony.owner)
            && let Service::Posted {
                post: OfficerPost::System(star),
                eta,
            } = officer.service
            && star == colony.star_id
        {
            Some((officer.id, eta))
        } else {
            None
        }
    });
    if let Some((id, eta)) = governor {
        let rect = p.area(544., 351., 87., 101.);
        picture(ui, &a.panels[&PanelArt::Governor], rect);
        if let Some(image) = c
            .officers
            .template(id)
            .and_then(|t| a.colony_officers.get(t.portrait))
        {
            picture(ui, image, p.area(550., 357., 73., 88.));
        }
        let name = a
            .officer_names
            .get(id.0 as usize)
            .map_or("Administrator", |n| &n.0);
        let label = if eta > 0 {
            format!("ETA {eta}")
        } else {
            name.to_owned()
        };
        let caption = p.area(550., 433., 73., 11.);
        ui.painter()
            .rect_filled(caption, 0., Color32::from_black_alpha(165));
        a.fonts[1].paint(ui.painter(), caption, &label, caption.height(), AMBER);
        if plate(ui, rect, "governor", name)
            .on_hover_text(name)
            .clicked()
        {
            return Some(ColonyAction::Leaders(Some(id)));
        }
    }
    for (i, (x, y, w, h, label, action)) in [
        (
            519.,
            123.,
            62.,
            22.,
            "Change production",
            ColonyAction::Change,
        ),
        (
            590.,
            123.,
            38.,
            22.,
            "Buy production",
            ColonyAction::Accounts,
        ),
        (556., 459., 73., 20., "Return", ColonyAction::Return),
        (556., 427., 73., 20., "Leaders", ColonyAction::Leaders(None)),
    ]
    .into_iter()
    .enumerate()
    {
        if matches!(action, ColonyAction::Leaders(_)) && governor.is_some() {
            continue;
        }
        let rect = p.area(x, y, w, h);
        if super::console::face(ui, rect, rect, &a.surface_keys[i], label).clicked() {
            return Some(action);
        }
    }
    None
}

fn species_label(g: &GameState, c: &ContentRegistry, owner: EmpireId, r: &Resident) -> String {
    match &r.species {
        Species::Stock(id) => g
            .resident_race(c, owner, &r.species)
            .ok()
            .flatten()
            .map_or_else(|| id.clone(), |race| race.name.clone()),
        Species::Native => "Native".into(),
        Species::Android => "Android".into(),
    }
}

// Interior of each assignment row in COLPUPS.LBX, entry 5.
fn workforce_row(p: Panel, job: Job) -> (Rect, Rect) {
    let top = 62. + 30. * job as usize as f32;
    (p.area(310., top, 65., 23.), p.area(375., top, 135., 23.))
}

fn resident_portraits(
    ui: &mut Ui,
    portraits: Rect,
    job: Job,
    colony: &Colony,
    catalogs: (&GameState, &ContentRegistry),
    art: (
        &[TextureHandle],
        &std::collections::BTreeMap<String, TextureHandle>,
    ),
    selected: &mut Vec<ResidentId>,
) {
    let (g, c) = catalogs;
    let residents = colony.residents.iter().filter(|r| r.job == job);
    let count = residents.clone().count();
    if count == 0 {
        return;
    }
    let height = portraits.height();
    // Pack a busy row more closely, then scroll once individual targets get too narrow.
    let cell_width = (portraits.width() / count as f32).clamp(height * 0.65, height);
    let strip_width = cell_width * count as f32;
    ui.scope_builder(UiBuilder::new().max_rect(portraits), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(portraits));
        ScrollArea::horizontal()
            .id_salt((colony.id, job as usize))
            .max_width(portraits.width())
            .max_height(height)
            .show(ui, |ui| {
                let (strip, _) = ui.allocate_exact_size(vec2(strip_width, height), Sense::hover());
                for (index, r) in residents.enumerate() {
                    let cell = Rect::from_min_size(
                        pos2(strip.left() + index as f32 * cell_width, portraits.top()),
                        vec2(cell_width, height),
                    );
                    let hit = ui.interact(
                        cell,
                        ui.id().with(r.id),
                        if selected.is_empty() {
                            Sense::click_and_drag()
                        } else {
                            Sense::hover()
                        },
                    );
                    if let Some(tex) = Art::citizen(art.0, art.1, c, &r.species, job as usize) {
                        fitted(ui, tex, cell.shrink(height / 23.));
                    } else {
                        ui.painter().circle_filled(
                            cell.center(),
                            cell.width().min(cell.height()) * 0.3,
                            ACCENT,
                        );
                    }
                    if selected.contains(&r.id) {
                        ui.painter().rect_stroke(
                            cell,
                            2.,
                            Stroke::new(2_f32, AMBER),
                            StrokeKind::Inside,
                        );
                    }
                    if hit.clicked() || hit.drag_started() {
                        *selected = if ui.input(|i| i.modifiers.shift) {
                            vec![r.id]
                        } else {
                            colony
                                .residents
                                .iter()
                                .skip_while(|next| next.id != r.id)
                                .filter(|next| {
                                    next.job == r.job
                                        && next.species == r.species
                                        && next.conquered == r.conquered
                                        && next.specialty == r.specialty
                                })
                                .map(|next| next.id)
                                .collect()
                        };
                    }
                    hit.on_hover_text(format!(
                        "{} #{} · {job:?} · Shift for one",
                        species_label(g, c, colony.owner, r),
                        r.id.0
                    ));
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_population_fits_the_illustrated_job_rows() {
        let catalog =
            ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
                .unwrap();
        let game = GameState::new_game(
            &catalog,
            GalaxyConfig {
                seed: 24,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "psilon".into(),
            },
        )
        .unwrap();
        let mut colony = game.colonies()[&ColonyId(0)].clone();
        let template = colony.residents[0].clone();
        colony.residents = (0..18)
            .map(|n| Resident {
                id: ResidentId(n),
                job: match n {
                    0..8 => Job::Farmer,
                    8..16 => Job::Worker,
                    _ => Job::Scientist,
                },
                ..template.clone()
            })
            .collect();
        for (width, height, scale) in [
            (1050., 700., 1.),
            (1600., 900., 1.),
            (3840., 2160., 1.),
            (3840., 2160., 2.),
        ] {
            let ctx = Context::default();
            let texture = ctx.load_texture(
                "opaque resident",
                ColorImage::new([19, 23], Color32::WHITE),
                TextureOptions::NEAREST,
            );
            let citizens = vec![texture.clone(); 41];
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height) / scale);
            let mut input = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let p = Panel::scene(ui);
                    for job in Job::ALL {
                        let (_, portraits) = workforce_row(p, job);
                        resident_portraits(
                            ui,
                            portraits,
                            job,
                            &colony,
                            (&game, &catalog),
                            (&citizens, &Default::default()),
                            &mut Vec::new(),
                        );
                    }
                });
            });
            let mut icons = Vec::new();
            for shape in ctx.tessellate(output.shapes, output.pixels_per_point) {
                if let epaint::Primitive::Mesh(mesh) = shape.primitive
                    && mesh.texture_id == texture.id()
                {
                    for quad in mesh.vertices.as_chunks::<4>().0 {
                        let rect = Rect::from_points(&quad.map(|v| v.pos));
                        icons.push((rect, shape.clip_rect));
                    }
                }
            }
            assert_eq!(icons.len(), 18);
            let mut right_edge = [f32::NEG_INFINITY; 3];
            for ((icon, clip), resident) in icons.into_iter().zip(&colony.residents) {
                // COLPUPS.LBX panel 5 has three open bands between metal dividers.
                let row = resident.job as usize;
                let top = [61., 91., 121.][row];
                let scale = screen.size() / vec2(640., 480.);
                let band = Rect::from_min_size(
                    (vec2(375., top) * scale).to_pos2(),
                    vec2(135., 25.) * scale,
                );
                assert!(
                    band.contains_rect(icon) && clip.contains_rect(icon),
                    "{width}×{height}: {:?} icon {icon:?} outside {band:?} or {clip:?}",
                    resident.job
                );
                assert!(
                    icon.left() >= right_edge[row],
                    "overlapping portraits at {width}×{height}"
                );
                right_edge[row] = icon.right();
                assert!(
                    (icon.center().y - band.center().y).abs() <= 1.0,
                    "{:?} icon off centre at {width}×{height}",
                    resident.job
                );
            }
        }
    }
}
