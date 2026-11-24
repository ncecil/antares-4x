use crate::{
    art::{ACCENT, AMBER, Art, Panel, PanelArt, fitted, picture, plate},
    campaign::MenuAction,
    console::face,
    management::{field, metal_action, page, page_modal, star_pos, track},
};
use antares_sim::*;
use eframe::egui::*;
use std::time::Duration;

#[derive(Default)]
pub struct OccupationView {
    pub animations: bool,
    bombardment: Option<(f64, usize)>,
    landing_start: Option<f64>,
    manifest: bool,
    selected_ship: Option<ShipId>,
    first_row: usize,
}

fn caption(ui: &Ui, a: &Art, r: Rect, text: impl AsRef<str>, color: Color32) {
    a.fonts[1].paint(ui.painter(), r, text.as_ref(), r.height() * 0.78, color);
}
fn heading(ui: &Ui, a: &Art, r: Rect, text: &str) {
    a.fonts[3].paint(ui.painter(), r, text, r.height() * 0.78, AMBER);
}
fn panel(ui: &mut Ui, ctx: &Context, a: &Art) -> Panel {
    let screen = ctx.screen_rect().size();
    let scale = ((screen.y - 36.) / 414.)
        .min((screen.x - 42.) / 640.)
        .min(1.9);
    let (r, _) = ui.allocate_exact_size(vec2(640., 414.) * scale, Sense::hover());
    ui.painter().rect_filled(r, 3., Color32::BLACK);
    picture(ui, &a.occupation_panel, r);
    Panel::new(r, vec2(640., 414.))
}
fn session(ui: &mut Ui, a: &Art, p: Panel, action: &mut Option<MenuAction>) {
    for (x, label, act) in [
        (20., "Save", MenuAction::Save),
        (81., "Load", MenuAction::Load),
    ] {
        if metal_action(ui, a, p.area(x, 372., 57., 25.), label, true).clicked() {
            *action = Some(act);
        }
    }
}
fn ship_image<'a>(
    g: &GameState,
    c: &ContentRegistry,
    a: &'a Art,
    ship: &Ship,
) -> Option<&'a TextureHandle> {
    if let Some(tex) = g
        .encounter_picture(ship)
        .and_then(|id| a.monster_hulls.get(&id))
        .and_then(|frames| frames.first())
    {
        return Some(tex);
    }
    let owner = g
        .empires()
        .get(&ship.owner)
        .map_or(0, |e| Art::livery(e.color_rgb));
    let builder = ship
        .builder
        .and_then(|id| g.empires().get(&id))
        .map_or(owner, |e| Art::livery(e.color_rgb));
    Some(a.ship_variant(
        c.hulls().get(&ship.hull_id)?,
        builder,
        owner,
        ship.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
    ))
}
/// Keep the scrolling list within its own field, independent of the action keys.
fn rows(ui: &mut Ui, rect: Rect, id: &str, body: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    child.set_clip_rect(rect);
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(&mut child, body);
}
fn entry(ui: &mut Ui, a: &Art, height: f32, text: &str, color: Color32) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    a.fonts[1].paint_aligned(ui.painter(), r, text, height * 0.78, color, Align::Min);
    response.on_hover_text(text);
}

impl OccupationView {
    pub(super) fn orbit(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        o: &OrbitalDecision,
    ) -> (Option<PlayerCommand>, Option<MenuAction>) {
        let mut cmd = None;
        let mut menu = None;
        let Some(planet) = o.target.planet.and_then(|id| g.planets().get(&id)) else {
            return (cmd, menu);
        };
        if self.manifest {
            self.fleet(ctx, g, c, a, o);
            return (cmd, menu);
        }
        if let Some(landing) = &o.landing {
            let now = ctx.input(|i| i.time);
            let frame = self
                .landing_start
                .filter(|_| self.animations)
                .map(|at| ((now - at).max(0.) / 0.54) as usize);
            let initial = [landing.attackers, landing.defenders];
            let playing = frame.and_then(|index| {
                if index == 0 {
                    Some(&initial)
                } else {
                    landing.exchanges.get(index - 1)
                }
            });
            page_modal("ground combat")
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    let (r, _) = ui.allocate_exact_size(ctx.screen_rect().size(), Sense::hover());
                    let p = Panel::new(r, vec2(640., 414.));
                    ui.painter().rect_filled(r, 0., Color32::BLACK);
                    picture(ui, &a.panels[&PanelArt::ColonySky], r);
                    picture(
                        ui,
                        &a.landscapes
                            [planet.climate as usize * 3 + usize::from(planet.variant) % 3],
                        r,
                    );
                    if let Some(col) = planet.colony_id.and_then(|id| g.colonies().get(&id)) {
                        let surface = col
                            .buildings
                            .iter()
                            .filter_map(|id| c.buildings()[id].original_product)
                            .filter(|n| !matches!(n, 3 | 8 | 14 | 40 | 41))
                            .filter_map(|n| a.structures.get(&n));
                        for (i, tex) in surface.take(8).enumerate() {
                            let x = 264. + 32. * (i % 4) as f32;
                            let y = 214. + 13. * (i / 4) as f32;
                            fitted(ui, tex, p.area(x, y, 34., 22.));
                        }
                    }
                    let forces = playing
                        .copied()
                        .unwrap_or([landing.surviving_attackers, landing.surviving_defenders]);
                    let sides = [o.target.attacker, o.target.defender];
                    let title = if playing.is_some() {
                        format!("Landing at {}", o.name)
                    } else {
                        format!(
                            "{}  /  {}",
                            o.name,
                            o.result.as_deref().unwrap_or("Ground battle")
                        )
                    };
                    heading(ui, a, p.area(16., 7., 608., 28.), &title);
                    for side in 0..2 {
                        let id = sides[side];
                        let left = if side == 0 { 6. } else { 390. };
                        let color = if side == 0 { ACCENT } else { AMBER };
                        let card = p.area(left, 41., 244., 134.);
                        ui.painter().rect_filled(
                            card.shrink(3.),
                            2.,
                            Color32::from_black_alpha(200),
                        );
                        picture(ui, &a.ground_panel, card);
                        caption(
                            ui,
                            a,
                            p.area(left + 6., 45., 232., 17.),
                            format!(
                                "{} / {}",
                                if side == 0 { "Attack" } else { "Defense" },
                                g.combatant_name(id)
                            ),
                            color,
                        );
                        let race = g.empires()[&id].race(c);
                        let rank = if initial[side][0] > 0 {
                            2 + usize::from(landing.stats.is_some_and(|s| s[side].battleoids))
                        } else {
                            usize::from(landing.stats.is_some_and(|s| s[side].powered_armor))
                        };
                        if let Some(tex) = race
                            .original_index
                            .and_then(|i| a.garrison_icons.get(i * 4 + rank))
                            .or_else(|| a.portrait(&race))
                        {
                            fitted(ui, tex, p.area(left + 9., 72., 45., 51.));
                        }
                        let before = initial[side];
                        let counts = forces[side];
                        let line_height = 17.;
                        let mut y = 67.;
                        for (unit, name) in ["Armor", "Marines", "Militia", "Insurgents"]
                            .into_iter()
                            .enumerate()
                            .filter(|(i, _)| before[*i] > 0)
                        {
                            caption(
                                ui,
                                a,
                                p.area(left + 56., y, 180., line_height),
                                format!(
                                    "{name}: {} of {}   /   {} lost",
                                    counts[unit],
                                    before[unit],
                                    before[unit].saturating_sub(counts[unit])
                                ),
                                Color32::WHITE,
                            );
                            y += line_height;
                        }
                        if before == [0; 4] {
                            caption(
                                ui,
                                a,
                                p.area(left + 7., 67., 230., 18.),
                                "No ground force",
                                Color32::WHITE,
                            );
                        }
                        if let Some(stats) = landing.stats {
                            let s = stats[side];
                            caption(
                                ui,
                                a,
                                p.area(left + 7., 152., 230., 16.),
                                format!("Equipment {:+} / troop bonus {:+}", s.equipment, s.race),
                                color,
                            );
                        }
                        // Each formation uses the actual remaining count. Large forces
                        // share the field in ranks; the force panel carries exact totals.
                        let mut offset = 0;
                        for (unit, count) in counts.into_iter().enumerate() {
                            let variant = if unit == 0 {
                                2 + usize::from(landing.stats.is_some_and(|s| s[side].battleoids))
                            } else {
                                side
                            };
                            for _ in 0..count.min(18 - offset) {
                                let x = if side == 0 {
                                    64. + (offset % 6) as f32 * 19.
                                } else {
                                    552. - (offset % 6) as f32 * 19.
                                };
                                let y = 257. + (offset / 6) as f32 * 11.;
                                fitted(
                                    ui,
                                    &a.ground_troops[Art::livery(g.empires()[&id].color_rgb)]
                                        [variant],
                                    p.area(x, y, 15., 17.),
                                );
                                offset += 1;
                            }
                        }
                    }
                    let footer = p.area(0., 303., 640., 111.);
                    ui.painter()
                        .rect_filled(footer, 0., Color32::from_black_alpha(218));
                    if playing.is_some() {
                        caption(
                            ui,
                            a,
                            p.area(100., 312., 440., 21.),
                            "Ground engagement in progress",
                            Color32::WHITE,
                        );
                        if metal_action(ui, a, p.area(249., 360., 142., 27.), "Show outcome", true)
                            .clicked()
                            || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
                        {
                            self.landing_start = None;
                        }
                        ctx.request_repaint_after(Duration::from_millis(100));
                    } else {
                        self.landing_start = None;
                        let losses = format!(
                            "Orbital losses: {} residents, {} marines, {} armor, {} structures",
                            o.lost_people.len(),
                            o.lost_marines,
                            o.lost_armor,
                            o.lost_buildings.len()
                        );
                        caption(ui, a, p.area(16., 305., 608., 17.), losses, Color32::WHITE);
                        rows(
                            ui,
                            p.area(18., 325., 604., 42.),
                            "landing transports",
                            |ui| {
                                let h = p.area(0., 0., 0., 17.).height();
                                for (ids, fate, color) in [
                                    (&landing.consumed, "expended", Color32::WHITE),
                                    (&landing.retained, "returned to fleet", ACCENT),
                                ] {
                                    for id in ids {
                                        let name = landing
                                            .transport_names
                                            .get(id)
                                            .map(String::as_str)
                                            .or_else(|| g.combat_ship(*id).map(|s| s.name.as_str()))
                                            .unwrap_or("Transport");
                                        entry(
                                            ui,
                                            a,
                                            h,
                                            &format!("{name} #{} / {fate}", id.0),
                                            color,
                                        );
                                    }
                                }
                                for id in &o.lost_buildings {
                                    entry(
                                        ui,
                                        a,
                                        h,
                                        &format!("Destroyed: {}", c.buildings()[id].name),
                                        AMBER,
                                    );
                                }
                                if g.empires()[&o.target.defender].eliminated {
                                    entry(
                                        ui,
                                        a,
                                        h,
                                        &format!(
                                            "{} eliminated",
                                            g.combatant_name(o.target.defender)
                                        ),
                                        AMBER,
                                    );
                                }
                                for id in &landing.spoils {
                                    entry(
                                        ui,
                                        a,
                                        h,
                                        &format!("Captured: {}", c.techs()[id].name),
                                        ACCENT,
                                    );
                                }
                            },
                        );
                        session(ui, a, p, &mut menu);
                        if metal_action(
                            ui,
                            a,
                            p.area(237., 372., 159., 25.),
                            "Surviving fleet",
                            true,
                        )
                        .clicked()
                        {
                            self.manifest = true;
                        }
                        if metal_action(ui, a, p.area(493., 372., 128., 25.), "Continue", true)
                            .clicked()
                        {
                            cmd = Some(PlayerCommand::Orbit(OrbitOrder::Continue));
                        }
                    }
                });
        } else {
            self.landing_start = None;
            Modal::new("orbit decision".into())
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    let p = panel(ui, ctx, a);
                    heading(ui, a, p.area(18., 11., 604., 37.), &o.name);
                    let col = planet.colony_id.and_then(|id| g.colonies().get(&id));
                    let world = if planet.body == Body::AsteroidBelt {
                        &a.colony_planets[51]
                    } else {
                        &a.combat_planets[planet.climate as usize * 5 + planet.size as usize]
                    };
                    fitted(ui, world, p.area(191., 83., 236., 181.));
                    if let Some((start, kind)) = self.bombardment {
                        let elapsed = ctx.input(|i| i.time) - start;
                        if let Some(tex) = a.bomb_effects[kind]
                            .get((elapsed * 14.) as usize)
                            .filter(|_| self.animations)
                        {
                            picture(ui, tex, p.area(283., 146., 51., 51.));
                            ctx.request_repaint_after(Duration::from_millis(50));
                        } else {
                            self.bombardment = None;
                        }
                    }
                    caption(
                        ui,
                        a,
                        p.area(185., 262., 244., 20.),
                        if planet.body == Body::AsteroidBelt {
                            "Asteroid belt".into()
                        } else {
                            format!("{:?} / {:?}", planet.size, planet.climate)
                        },
                        Color32::WHITE,
                    );
                    caption(ui, a, p.area(15., 68., 197., 22.), "Surface", AMBER);
                    caption(
                        ui,
                        a,
                        p.area(18., 92., 192., 18.),
                        col.map_or_else(
                            || {
                                if planet.body == Body::AsteroidBelt {
                                    "Asteroid belt".into()
                                } else if let Some(id) = g.outposts().get(&planet.id) {
                                    format!("{} outpost", g.combatant_name(*id))
                                } else {
                                    "Uninhabited".into()
                                }
                            },
                            |col| format!("{} controls", g.combatant_name(col.owner)),
                        ),
                        Color32::WHITE,
                    );
                    rows(ui, p.area(23., 115., 174., 155.), "surface forces", |ui| {
                        let h = p.area(0., 0., 0., 19.).height();
                        if let Some(col) = col {
                            for text in [
                                format!("{} residents", col.population()),
                                format!("{} marines", col.occupation.marines),
                                format!("{} armor", col.occupation.armor),
                            ] {
                                entry(ui, a, h, &text, Color32::WHITE);
                            }
                            for id in &col.buildings {
                                entry(ui, a, h, &c.buildings()[id].name, ACCENT);
                            }
                        }
                    });
                    let transports = g.landing_transports(c, o.target);
                    let troops = transports
                        .iter()
                        .map(|id| u64::from(g.troops_aboard(c, *id)))
                        .sum::<u64>();
                    caption(
                        ui,
                        a,
                        p.area(420., 68., 204., 22.),
                        format!("{} fleet", g.combatant_name(o.target.attacker)),
                        ACCENT,
                    );
                    caption(
                        ui,
                        a,
                        p.area(423., 94., 198., 18.),
                        format!("{} transports / {troops} troops", transports.len()),
                        Color32::WHITE,
                    );
                    if o.result.is_none() {
                        caption(
                            ui,
                            a,
                            p.area(416., 114., 208., 16.),
                            format!("{} bombs / {} biological", o.hits, o.biological),
                            Color32::WHITE,
                        );
                    }
                    let options = g.orbit_options(c, o);
                    let mut hover = None;
                    for (i, order) in options.iter().rev().enumerate() {
                        let (index, label, hint) = match order {
                            OrbitOrder::Invade => {
                                (54, "Land troops", "Land the embarked troops on this world.")
                            }
                            OrbitOrder::Destroy => (
                                53,
                                "Destroy planet",
                                "Use the Stellar Converter to destroy this world.",
                            ),
                            OrbitOrder::MindControl => (
                                80,
                                "Mind control",
                                "Take control of this colony through telepathy.",
                            ),
                            OrbitOrder::Refrain => {
                                (82, "Refrain", "End the attack and hold orbit.")
                            }
                            OrbitOrder::Halt => (
                                60,
                                "Halt bombardment",
                                "Keep existing losses and give up the remaining bombardment.",
                            ),
                            OrbitOrder::Bombard => (
                                55,
                                "Bombard once",
                                "Spend one bombardment hit and review surface losses.",
                            ),
                            OrbitOrder::DropAll => {
                                (79, "Drop all", "Use the remaining bombardment allowance.")
                            }
                            OrbitOrder::Continue => (0, "Continue", "Return to the campaign."),
                        };
                        let r = p.area(449., 143. + i as f32 * 36., 151., 32.);
                        let response = if index == 0 {
                            metal_action(ui, a, r, label, true)
                        } else {
                            face(ui, r, r, &a.occupation_keys[&index], label)
                        };
                        if response.hovered() || response.has_focus() {
                            hover = Some(hint);
                        }
                        if response.clicked() {
                            if matches!(order, OrbitOrder::Bombard | OrbitOrder::DropAll) {
                                self.bombardment =
                                    Some((ctx.input(|i| i.time), usize::from(o.hits == 0)));
                            }
                            if *order == OrbitOrder::Invade {
                                self.landing_start = Some(ctx.input(|i| i.time));
                            }
                            cmd = Some(PlayerCommand::Orbit(*order));
                        }
                    }
                    let status = o.result.as_deref().unwrap_or(if o.bombing {
                        "Bombardment in progress"
                    } else {
                        "Fleet holds orbit"
                    });
                    caption(ui, a, p.area(22., 283., 410., 23.), status, AMBER);
                    rows(ui, p.area(22., 310., 408., 52.), "surface losses", |ui| {
                        let h = p.area(0., 0., 0., 17.).height();
                        entry(
                            ui,
                            a,
                            h,
                            &format!(
                                "Lost: {} residents / {} marines / {} armor",
                                o.lost_people.len(),
                                o.lost_marines,
                                o.lost_armor
                            ),
                            Color32::WHITE,
                        );
                        for id in &o.lost_buildings {
                            entry(
                                ui,
                                a,
                                h,
                                &format!("Destroyed: {}", c.buildings()[id].name),
                                AMBER,
                            );
                        }
                        if g.empires()[&o.target.defender].eliminated {
                            entry(
                                ui,
                                a,
                                h,
                                &format!("{} eliminated", g.combatant_name(o.target.defender)),
                                AMBER,
                            );
                        }
                    });
                    session(ui, a, p, &mut menu);
                    if metal_action(ui, a, p.area(147., 372., 133., 25.), "Inspect fleet", true)
                        .clicked()
                    {
                        self.manifest = true;
                    }
                    caption(
                        ui,
                        a,
                        p.area(286., 371., 331., 28.),
                        hover.unwrap_or(if o.result.is_some() {
                            "Continue returns to the campaign."
                        } else if o.bombing {
                            "Halt keeps the damage already inflicted."
                        } else {
                            "Cancel ends the attack and holds orbit."
                        }),
                        Color32::WHITE,
                    );
                });
        }
        (cmd, menu)
    }

    fn fleet(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        o: &OrbitalDecision,
    ) {
        let mut ships = g
            .combat_fleet(o.target.fleet)
            .map(|f| f.ships.clone())
            .unwrap_or_default();
        ships.sort_by_key(|id| g.troops_aboard(c, *id) == 0);
        if self.selected_ship.is_none_or(|id| !ships.contains(&id)) {
            self.selected_ship = ships.first().copied();
        }
        page_modal("surviving fleet")
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = page(ui, a, PanelArt::FleetOperations);
                // The occupation decision still owns this fleet. Only inspection,
                // scrolling and returning to its report are available here.
                for (idx, x, y, label) in [
                    (3, 19., 249., "Previous fleet"),
                    (4, 283., 249., "Next fleet"),
                    (6, 348., 380., "All"),
                    (7, 441., 380., "Relocate"),
                    (8, 549., 380., "Scrap"),
                    (11, 342., 430., "Leaders"),
                    (9, 425., 435., "Support"),
                    (10, 487., 435., "Combat"),
                ] {
                    field(ui, p, [x, y], &a.roster_keys[idx - 2], label, false, false);
                }
                let map = p.area(17., 53., 303., 179.);
                a.backdrop(ui.painter(), map, Vec2::ZERO);
                for star in g.stars().values() {
                    let pt = star_pos(g, map.shrink(7.), star.position);
                    let color = if g.charted(g.player_empire(), star.id) {
                        ACCENT
                    } else {
                        Color32::GRAY
                    };
                    ui.painter().circle_filled(pt, 2., color);
                    if star.id == o.target.star {
                        ui.painter()
                            .circle_stroke(pt, 7., Stroke::new(2_f32, AMBER));
                    }
                }
                caption(ui, a, p.area(20., 246., 297., 21.), &o.name, AMBER);
                caption(
                    ui,
                    a,
                    p.area(20., 287., 297., 22.),
                    format!(
                        "{} / {} surviving vessels",
                        g.combatant_name(o.target.attacker),
                        ships.len()
                    ),
                    ACCENT,
                );
                let rows = ships.len().div_ceil(4);
                for (idx, x, y, down, title) in [
                    (0, 606., 59., false, "Scroll up"),
                    (3, 605., 325., true, "Scroll down"),
                ] {
                    let enabled = if down {
                        self.first_row + 5 < rows
                    } else {
                        self.first_row > 0
                    };
                    if field(ui, p, [x, y], &a.roster_keys[idx], title, false, enabled).clicked() {
                        if down {
                            self.first_row += 1;
                        } else {
                            self.first_row -= 1;
                        }
                    }
                }
                track(
                    ui,
                    p.area(607., 86., 10., 234.),
                    rows,
                    5,
                    &mut self.first_row,
                );
                for (i, id) in ships.iter().skip(4 * self.first_row).take(20).enumerate() {
                    let Some(ship) = g.combat_ship(*id) else {
                        continue;
                    };
                    let cell = p.area(
                        347. + 62. * (i % 4) as f32,
                        53. + 60. * (i / 4) as f32,
                        57.,
                        57.,
                    );
                    let hit = plate(ui, cell, ("surviving ship", id), &ship.name);
                    if hit.clicked() || hit.secondary_clicked() {
                        self.selected_ship = Some(*id);
                    }
                    if hit.hovered() || hit.has_focus() {
                        picture(ui, &a.roster_marks[5], cell);
                    }
                    if self.selected_ship == Some(*id) {
                        picture(ui, &a.roster_marks[4], cell);
                    }
                    if let Some(tex) = ship_image(g, c, a, ship) {
                        fitted(ui, tex, cell.shrink(cell.height() * 0.12));
                    }
                }
                if let Some(ship) = self.selected_ship.and_then(|id| g.combat_ship(id)) {
                    caption(
                        ui,
                        a,
                        p.area(20., 322., 297., 24.),
                        format!("{} #{}", ship.name, ship.id.0),
                        AMBER,
                    );
                    caption(
                        ui,
                        a,
                        p.area(20., 352., 297., 20.),
                        format!(
                            "Damage: {} armor / {} structure",
                            ship.armor_damage, ship.structure_damage
                        ),
                        Color32::WHITE,
                    );
                    if c.hulls()
                        .get(&ship.hull_id)
                        .is_some_and(|h| h.landing_troops > 0)
                    {
                        caption(
                            ui,
                            a,
                            p.area(20., 377., 297., 20.),
                            format!("{} troops aboard", g.troops_aboard(c, ship.id)),
                            ACCENT,
                        );
                    }
                }
                caption(
                    ui,
                    a,
                    p.area(20., 423., 297., 18.),
                    "Select a surviving ship",
                    Color32::WHITE,
                );
                if field(
                    ui,
                    p,
                    [556., 430.],
                    &a.roster_keys[10],
                    "Return",
                    false,
                    true,
                )
                .clicked()
                    || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                {
                    self.manifest = false;
                    self.first_row = 0;
                    self.selected_ship = None;
                }
            });
    }
}

fn vessel(ui: &mut Ui, a: &Art, tex: Option<&TextureHandle>, name: &str, status: &str, h: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let picture = Rect::from_min_size(r.min, vec2(h * 1.25, h));
    if let Some(tex) = tex {
        fitted(ui, tex, picture);
    }
    let left = if tex.is_some() {
        picture.right() + 4.
    } else {
        r.left() + 4.
    };
    for (i, text) in [name, status].into_iter().enumerate() {
        let line = Rect::from_min_size(
            pos2(left, r.top() + i as f32 * h * 0.49),
            vec2((r.right() - left).max(1.), h * 0.48),
        );
        a.fonts[1].paint_aligned(
            ui.painter(),
            line,
            text,
            line.height() * 0.8,
            if i == 0 { ACCENT } else { Color32::WHITE },
            Align::Min,
        );
    }
    ui.painter().hline(
        r.x_range(),
        r.bottom(),
        Stroke::new(1_f32, Color32::from_gray(47)),
    );
}
pub(super) fn survivors(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    r: &BattleReport,
    cmd: &mut Option<PlayerCommand>,
    menu: &mut Option<MenuAction>,
) {
    Modal::new("battle survivors".into())
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let p = panel(ui, ctx, a);
            heading(
                ui,
                a,
                p.area(18., 10., 604., 38.),
                &format!("Battle of {}", g.battle_system(r.target)),
            );
            let victor = if r.attacker_won {
                r.target.attacker
            } else {
                r.target.defender
            };
            caption(
                ui,
                a,
                p.area(18., 67., 604., 23.),
                format!(
                    "{} holds orbit after {} rounds",
                    g.combatant_name(victor),
                    r.rounds
                ),
                AMBER,
            );
            for (i, side) in [r.target.attacker, r.target.defender]
                .into_iter()
                .enumerate()
            {
                let x = 23. + i as f32 * 303.;
                caption(
                    ui,
                    a,
                    p.area(x, 101., 285., 20.),
                    g.combatant_name(side),
                    ACCENT,
                );
                rows(
                    ui,
                    p.area(x, 128., 286., 179.),
                    if i == 0 {
                        "attacking vessels"
                    } else {
                        "defending vessels"
                    },
                    |ui| {
                        let h = p.rect.height() * 0.104;
                        if r.ships.iter().all(|s| s.owner != side) {
                            entry(ui, a, h * 0.53, "No ships engaged", Color32::WHITE);
                        }
                        for s in r.ships.iter().filter(|s| s.owner == side) {
                            let status = match s.fate {
                                ShipFate::Holding => format!(
                                    "Holding / damage {} armor, {} hull",
                                    s.armor_damage, s.structure_damage
                                ),
                                ShipFate::Destroyed => "Destroyed".into(),
                                ShipFate::Stranded => "Lost / no retreat destination".into(),
                                ShipFate::Retreated(star) => format!(
                                    "To {} / damage {} armor, {} hull",
                                    g.stars()[&star].name,
                                    s.armor_damage,
                                    s.structure_damage
                                ),
                            };
                            let prize = s.captured_from.map_or(String::new(), |from| {
                                format!(" / prize from {}", g.combatant_name(from))
                            });
                            vessel(
                                ui,
                                a,
                                g.combat_ship(s.id)
                                    .and_then(|ship| ship_image(g, c, a, ship)),
                                &format!("{} #{}{}", s.name, s.id.0, prize),
                                &status,
                                h,
                            );
                        }
                    },
                );
            }
            rows(
                ui,
                p.area(24., 315., 592., 42.),
                "orbital installations",
                |ui| {
                    let h = p.rect.height() * 0.044;
                    for id in &r.lost_buildings {
                        entry(
                            ui,
                            a,
                            h,
                            &format!("Installation lost: {}", c.buildings()[id].name),
                            AMBER,
                        );
                    }
                    if r.attacker_won
                        && let Some(col) = r.target.planet.and_then(|id| g.planets()[&id].colony_id)
                    {
                        entry(
                            ui,
                            a,
                            h,
                            &format!(
                                "{} is exposed to the surviving fleet.",
                                g.colonies()[&col].name
                            ),
                            Color32::WHITE,
                        );
                    }
                },
            );
            session(ui, a, p, menu);
            if metal_action(ui, a, p.area(484., 368., 134., 29.), "Continue", true).clicked() {
                *cmd = Some(PlayerCommand::AcknowledgeBattle);
            }
        });
}
