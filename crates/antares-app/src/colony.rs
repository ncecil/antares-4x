use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub enum ColonyAction {
    Return,
    Change,
}
pub fn details<'a>(c: &'a ContentRegistry, item: &'a BuildItem) -> (&'a str, i32) {
    match item {
        BuildItem::Building(id) => c.buildings().get(id).map(|b| (b.name.as_str(), b.cost)),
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
        .take((colony.population / 3 + 1) as usize)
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
    let slots = [
        (268., 292.),
        (448., 320.),
        (122., 354.),
        (380., 380.),
        (226., 415.),
    ];
    let mut slot = 0;
    for id in &colony.buildings {
        let Some(building) = c.buildings().get(id) else {
            continue;
        };
        let Some(product) = building.original_product else {
            continue;
        };
        let Some(tex) = a.structures.get(&product) else {
            continue;
        };
        let (x, y, width, height) = if product == 40 {
            (307., 193., 35., 35.)
        } else {
            let (x, y) = slots[slot % slots.len()];
            slot += 1;
            (x, y, 92., 72.)
        };
        let rect = p.area(x - width / 2., y - height, width, height);
        fitted(ui, tex, rect);
        ui.interact(rect, ui.id().with(id), Sense::hover())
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
        format!("Pop {} / {}", colony.population, y.max_population),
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
        ("Industry", format!("{} PP", y.production)),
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
        || format!("Growth {}%", colony.growth_progress / 10),
        |t| format!("Next citizen in {t} turns"),
    );
    p.text(ui, p.area(128., 124., 175., 20.), growth, 11., MUTED);
    p.text(
        ui,
        p.area(310., 29., 200., 26.),
        "Population assignments",
        13.,
        AMBER,
    );
    let jobs = [colony.farmers, colony.workers, colony.scientists];
    for (i, (label, count)) in ["Farmers", "Workers", "Scientists"]
        .iter()
        .zip(jobs)
        .enumerate()
    {
        let top = 60. + i as f32 * 30.;
        p.text(
            ui,
            p.area(309., top, 55., 25.),
            if i == 0 && !planet.climate.supports_farming() && count == 0 {
                "No farming".into()
            } else {
                format!("{label} {count}")
            },
            10.,
            Color32::WHITE,
        );
        let original = race.original_index.unwrap_or(5).min(12);
        let tex = &a.citizens[original * 3 + i];
        let shown = count.min(10);
        for n in 0..shown {
            let step = (99. / shown.max(1) as f32).min(17.);
            fitted(ui, tex, p.area(364. + n as f32 * step, top, 21., 25.));
        }
        for (add, x) in [(false, 470.), (true, 491.)] {
            let donor = match i {
                0 => [1, 2],
                1 => [2, 0],
                _ => [1, 0],
            }
            .into_iter()
            .find(|&j| {
                let target = if add { i } else { j };
                (target != 0 || planet.climate.supports_farming()) && (!add || jobs[j] > 0)
            });
            let transfer = donor.and_then(|other| {
                if add {
                    Some((other, i))
                } else {
                    (count > 0).then_some((i, other))
                }
            });
            let area = p.area(x, top + 2., 19., 21.);
            if ui
                .put(
                    area,
                    Button::new(if add { "+" } else { "−" }).fill(if transfer.is_some() {
                        Color32::from_rgb(53, 52, 62)
                    } else {
                        Color32::BLACK
                    }),
                )
                .on_hover_text(format!(
                    "{} a {label} assignment",
                    if add { "Add" } else { "Remove" }
                ))
                .clicked()
                && let Some((from, to)) = transfer
            {
                let mut n = jobs;
                n[from] -= 1;
                n[to] += 1;
                *command = Some(PlayerCommand::SetPopulationJobs {
                    colony_id: colony.id,
                    farmers: n[0],
                    workers: n[1],
                    scientists: n[2],
                });
            }
        }
    }
    if let Some(item) = colony.build_queue.first() {
        if let Some(tex) = a.project(c, item) {
            fitted(ui, tex, p.area(538., 32., 78., 42.));
        }
        let (name, cost) = details(c, item);
        p.text(ui, p.area(524., 75., 105., 15.), name, 10., AMBER);
        let eta = y
            .turns_to_build_front
            .map_or_else(|| "Assign industry".into(), |n| format!("{n}t"));
        p.text(
            ui,
            p.area(523., 94., 107., 16.),
            format!("{}/{cost} · {eta}", colony.production_stored),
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
