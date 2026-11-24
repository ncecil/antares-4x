use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub enum ColonyAction {
    Sister(ColonyId),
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
        BuildItem::Design(o) => Some((o.name.as_str(), o.price)),
        BuildItem::Reserved(r) => Some((r.name.as_str(), r.price)),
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
            format!("Colony of {}     ·     {}", colony.name, race.name)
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
    // An occupied orbit in the system strip opens that sister colony directly.
    let strip = p.area(5., 22., 106., 62.);
    let pending = ui
        .scope_builder(UiBuilder::new().max_rect(strip), |ui| {
            ScrollArea::horizontal()
                .id_salt(("sister worlds", colony.star_id))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut target = None;
                        for id in &g.stars()[&colony.star_id].planets {
                            let world = &g.planets()[id];
                            let Some(col) = world
                                .colony_id
                                .and_then(|id| g.colonies().get(&id))
                                .filter(|col| col.owner == colony.owner && !col.outpost)
                            else {
                                continue;
                            };
                            let (area, resp) = ui.allocate_exact_size(
                                vec2(30., 44.) * (p.rect.height() / 480.),
                                Sense::click(),
                            );
                            let tex = &a.planets[world.climate as usize * 5 + world.size as usize];
                            fitted(
                                ui,
                                tex,
                                Rect::from_min_size(area.min, vec2(area.width(), area.width())),
                            );
                            let label = Rect::from_min_max(
                                pos2(area.left(), area.top() + area.width()),
                                area.max,
                            );
                            a.fonts[1].paint(
                                ui.painter(),
                                label,
                                &format!("{}", world.orbit + 1),
                                label.height(),
                                if col.id == colony.id { AMBER } else { MUTED },
                            );
                            if resp.on_hover_text(&col.name).clicked() && col.id != colony.id {
                                target = Some(ColonyAction::Sister(col.id));
                            }
                        }
                        target
                    })
                    .inner
                })
                .inner
        })
        .inner;
    if pending.is_some() {
        return pending;
    }
    p.text(
        ui,
        p.area(5., 85., 107., 19.),
        format!("{:?} · {:?}", planet.climate, planet.richness),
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
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let released = ui.input(|i| i.pointer.any_released());
    let mut dropped = false;
    for (i, job) in Job::ALL.into_iter().enumerate() {
        let (label, portraits) = workforce_row(p, job);
        let order = picked.map(|r| g.check_assignment(c, colony, r, job));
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
                "{} #{} · {:?}     Choose a highlighted job     Esc to cancel",
                species_label(g, c, colony.owner, r),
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
        if let Some(tex) = a.project(c, item, g.empires()[&colony.owner].race(c).original_index) {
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
    selected: &mut Option<ResidentId>,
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
                    let hit = ui.interact(cell, ui.id().with(r.id), Sense::click_and_drag());
                    if let Some(tex) = Art::citizen(art.0, art.1, c, &r.species, job as usize) {
                        fitted(ui, tex, cell.shrink(height / 23.));
                    } else {
                        ui.painter().circle_filled(
                            cell.center(),
                            cell.width().min(cell.height()) * 0.3,
                            ACCENT,
                        );
                    }
                    if *selected == Some(r.id) {
                        ui.painter().rect_stroke(
                            cell,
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
                            &mut None,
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
