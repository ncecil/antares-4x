use crate::{
    art::{ACCENT, AMBER, Art},
    campaign::MenuAction,
};
use antares_sim::*;
use eframe::egui::*;
use std::{collections::BTreeSet, time::Duration};

#[derive(Default)]
pub struct Battlefield {
    selected: Option<BattleId>,
    bank_selection: Option<(BattleId, BTreeSet<usize>)>,
    auto: bool,
    next_pilot: f64,
    party: u16,
    teleport: bool,
    zoom: f32,
    pan: Vec2,
}
impl Battlefield {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        b: &TacticalBattle,
    ) -> (Option<PlayerCommand>, Option<MenuAction>) {
        let Some(active) = b.active() else {
            return (None, None);
        };
        let human = g.player_empire();
        let friendly = active.owner == human;
        let mut order = None;
        let mut control = None;
        let mut menu = None;
        if self
            .bank_selection
            .as_ref()
            .is_none_or(|(id, _)| *id != active.id)
        {
            self.bank_selection = Some((active.id, (0..active.banks.len()).collect()));
            if self
                .selected
                .and_then(|id| b.ships.get(id.0))
                .is_some_and(|s| s.owner == active.owner)
            {
                self.selected = None;
            }
        }
        if self
            .selected
            .and_then(|i| b.ships.get(i.0))
            .is_none_or(|t| !t.live())
        {
            self.selected = b
                .ships
                .iter()
                .filter(|s| s.live() && s.owner != active.owner)
                .min_by_key(|s| cell_range(s.position, active.position))
                .map(|s| s.id);
        }
        let chosen = self.selected.and_then(|id| b.ships.get(id.0));
        let banks = &mut self.bank_selection.as_mut().unwrap().1;
        TopBottomPanel::top("battle title").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(g.battle_system(b.target));
                ui.label(format!(
                    "Round {}   ·   {}",
                    b.round,
                    if b.initiative {
                        "Ship initiative"
                    } else {
                        "Alternating sides"
                    }
                ));
                if b.nebula {
                    ui.colored_label(AMBER, "Nebular interference");
                }
                ui.separator();
                if ui.button("Save").clicked() {
                    menu = Some(MenuAction::Save)
                }
                if ui.button("Load").clicked() {
                    menu = Some(MenuAction::Load)
                }
                ui.toggle_value(&mut self.auto, "Auto");
                if ui.button("Fast finish").clicked() {
                    control = Some(TacticalCommand::Finish)
                }
            });
        });
        SidePanel::right("battle stations")
            .resizable(false)
            .exact_width((ctx.screen_rect().width() * 0.28).clamp(240., 370.))
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::from_rgb(222, 229, 236));
                ScrollArea::vertical().show(ui, |ui| {
                    ui.heading(&active.name);
                    ui.colored_label(
                        if friendly { ACCENT } else { AMBER },
                        format!(
                            "{} · {} movement",
                            g.combatant_name(active.owner),
                            active.movement
                        ),
                    );
                    stats(ui, active);
                    ui.separator();
                    ui.strong("Weapon banks");
                    for (i, bank) in active.banks.iter().enumerate() {
                        let mut selected = banks.contains(&i);
                        let availability = if bank.working == 0 {
                            "damaged".into()
                        } else if bank.recharge > 0 {
                            format!("recharge {}", bank.recharge)
                        } else if !bank.ready {
                            "fired".into()
                        } else if let Some(t) = chosen {
                            b.inspect_fire(c, active.id, i, t.id)
                                .map_or_else(|e| e.to_string(), |_| "in range".into())
                        } else {
                            "ready".into()
                        };
                        let ammo = if bank.fit.ammunition > 0 {
                            format!(" · {} ammo", bank.ammunition)
                        } else {
                            String::new()
                        };
                        if ui
                            .checkbox(
                                &mut selected,
                                format!(
                                    "{} × {}{}",
                                    bank.working,
                                    bank.fit.weapon.replace('_', " "),
                                    ammo
                                ),
                            )
                            .changed()
                        {
                            if selected {
                                banks.insert(i);
                            } else {
                                banks.remove(&i);
                            }
                        }
                        ui.small(format!("{:?} · {availability}", bank.fit.arc));
                    }
                    ui.separator();
                    ui.strong("Selected target");
                    ComboBox::from_id_salt("tactical targets")
                        .selected_text(chosen.map_or("Choose target", |t| t.name.as_str()))
                        .show_ui(ui, |ui| {
                            for t in b
                                .ships
                                .iter()
                                .filter(|t| t.live() && t.owner != active.owner)
                            {
                                ui.selectable_value(&mut self.selected, Some(t.id), &t.name);
                            }
                        });
                    if let Some(t) = chosen {
                        ui.label(format!(
                            "{}   ·   {} cells",
                            t.name,
                            cell_range(active.position, t.position)
                        ));
                        stats(ui, t);
                        let legal: Vec<_> = banks
                            .iter()
                            .copied()
                            .filter(|i| b.inspect_fire(c, active.id, *i, t.id).is_ok())
                            .collect();
                        if ui
                            .add_enabled(
                                friendly && !legal.is_empty(),
                                Button::new(format!("Fire {} ready banks", legal.len())),
                            )
                            .clicked()
                        {
                            order = Some(Maneuver::Fire {
                                banks: legal,
                                target: t.id,
                            })
                        }
                    }
                    if let Some(t) = chosen
                        && friendly
                        && b.can_board(active.id, t.id)
                    {
                        let max = active.crew.div_ceil(2);
                        if self.party == 0 {
                            self.party = max
                        }
                        self.party = self.party.clamp(1, max);
                        ui.add(Slider::new(&mut self.party, 1..=max).text("Boarding party"));
                        ui.horizontal(|ui| {
                            for (label, raid) in [("Raid", true), ("Capture", false)] {
                                if ui.button(label).clicked() {
                                    order = Some(Maneuver::Board {
                                        target: t.id,
                                        party: self.party,
                                        raid,
                                    });
                                }
                            }
                        });
                    }
                    for p in &b.projectiles {
                        ui.label(format!(
                            "{} × {} toward {}",
                            p.count,
                            p.weapon.replace('_', " "),
                            p.intercepting.map_or_else(
                                || b.ships[p.target.0].name.clone(),
                                |id| format!("salvo {id}")
                            )
                        ));
                        if let Some(n) = banks
                            .iter()
                            .copied()
                            .find(|n| b.can_intercept(c, active.id, *n, p))
                            && ui
                                .add_enabled(
                                    friendly,
                                    Button::new(format!("Intercept salvo {}", p.id)),
                                )
                                .clicked()
                        {
                            order = Some(Maneuver::Intercept {
                                bank: n,
                                projectile: p.id,
                            })
                        }
                    }
                    ui.separator();
                    ui.strong("Upcoming activations");
                    for id in b.order.iter().skip(1).take(6) {
                        ui.label(&b.ships[id.0].name);
                    }
                    if !b.effects.is_empty() {
                        ui.separator();
                        for e in b.effects.iter().rev().take(5) {
                            ui.label(&e.text);
                        }
                    }
                });
            });
        TopBottomPanel::bottom("battle orders").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(friendly, |ui| {
                    if (active.systems.tractor.is_some() || active.systems.stasis.is_some())
                        && ui.button("Release link").clicked()
                    {
                        order = Some(Maneuver::Release);
                    }
                    if active.has("sub_space_teleporter") || active.has("phase_shifter") {
                        ui.toggle_value(&mut self.teleport, "Choose teleport cell");
                    }
                    if active.ship.ship_id().is_some() {
                        ui.menu_button("Scuttle", |ui| {
                            if ui.button("Self-destruct ship").clicked() {
                                order = Some(Maneuver::SelfDestruct);
                                ui.close_menu();
                            }
                        });
                    }
                    if ui.button("Turn left").clicked() {
                        order = Some(Maneuver::Turn(-1))
                    }
                    if ui.button("Turn right").clicked() {
                        order = Some(Maneuver::Turn(1))
                    }
                    if ui
                        .add_enabled(!active.waited && b.order.len() > 1, Button::new("Wait"))
                        .clicked()
                    {
                        order = Some(Maneuver::Wait)
                    }
                    if ui.button("Done").clicked() {
                        order = Some(Maneuver::Done)
                    }
                    if ui
                        .add_enabled(b.can_retreat(active), Button::new("Retreat"))
                        .clicked()
                    {
                        order = Some(Maneuver::Retreat)
                    }
                });
                if ui.button("Fit view").clicked() {
                    self.pan = Vec2::ZERO;
                    self.zoom = 1.;
                }
            });
            ui.small(
                "Click a vessel to inspect. Click a lit cell to move. Scroll to zoom, drag to pan.",
            );
        });
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let (response, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
            let r = response.rect;
            if response.dragged() {
                self.pan += response.drag_delta();
            }
            if self.zoom == 0. {
                self.zoom = 1.
            }
            if response.hovered() {
                self.zoom = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.004).exp())
                    .clamp(0.5, 4.);
            }
            let unit = (r.width() / (b.size[0] + 1) as f32)
                .min(r.height() / (b.size[1] + 1) as f32)
                * self.zoom;
            let origin = r.center() + self.pan
                - vec2((b.size[0] - 1) as f32, (b.size[1] - 1) as f32) * unit / 2.;
            let at = |xy: Cell| origin + vec2(xy[0] as f32, xy[1] as f32) * unit;
            a.backdrop(&p, r, self.pan * 0.1);
            if let Some(center) = b.antares_planet {
                let rect = Rect::from_center_size(
                    at(center) + vec2(unit / 2., 0.),
                    vec2(2. * unit, 3. * unit),
                );
                p.image(
                    a.antares_planet.id(),
                    rect,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            for x in 0..b.size[0] {
                let v = at([x, 0]) - Vec2::splat(unit / 2.);
                p.line_segment(
                    [v, v + vec2(0., unit * b.size[1] as f32)],
                    Stroke::new(0.5_f32, Color32::from_white_alpha(35)),
                );
            }
            for y in 0..b.size[1] {
                let v = at([0, y]) - Vec2::splat(unit / 2.);
                p.line_segment(
                    [v, v + vec2(unit * b.size[0] as f32, 0.)],
                    Stroke::new(0.5_f32, Color32::from_white_alpha(35)),
                );
            }
            let d = DIRECTIONS[active.facing as usize];
            let mut reachable = BTreeSet::new();
            for n in 1..=active.movement {
                let xy = [active.position[0] + d[0] * n, active.position[1] + d[1] * n];
                if xy[0] < 0
                    || xy[1] < 0
                    || xy[0] >= b.size[0]
                    || xy[1] >= b.size[1]
                    || !b.open_cell(xy)
                {
                    break;
                }
                reachable.insert(xy);
                if friendly {
                    p.rect_filled(
                        Rect::from_center_size(at(xy), Vec2::splat(unit - 1.)),
                        1.,
                        Color32::from_rgba_unmultiplied(68, 174, 144, 60),
                    );
                }
            }
            for s in b.ships.iter().filter(|s| s.live()) {
                let pt = at(s.position);
                let col = if s.owner == human {
                    ACCENT
                } else {
                    Color32::from_rgb(250, 140, 105)
                };
                let size = unit * (0.85 + 0.10 * s.hull as f32);
                let folded = [0, 1, 2, 1, 0, 1, 2, 1][s.facing as usize];
                let tex = match &s.ship {
                    CombatObject::Ship(id) => {
                        let Some(ship) = g.combat_ship(*id) else {
                            continue;
                        };
                        let builder = ship.builder.unwrap_or(ship.owner);
                        if let Some(frames) = g
                            .encounter_picture(ship)
                            .and_then(|p| a.monster_hulls.get(&p))
                        {
                            &frames[folded]
                        } else {
                            let variant = ship
                                .fitted
                                .as_ref()
                                .map_or(0, |f| usize::from(f.fit.picture_variant % 8));
                            let shape = if s.hull < 5 { s.hull * 8 + variant } else { 43 };
                            let color = g
                                .empires()
                                .get(&builder)
                                .map_or(builder.0 as usize % 8, |e| Art::livery(e.color_rgb));
                            &a.combat_hulls[color * 44 + shape][folded]
                        }
                    }
                    CombatObject::Installation { colony, building } => {
                        let p = &g.planets()[&g.colonies()[colony].planet_id];
                        if s.ship.surface() {
                            &a.planets[p.climate as usize * 5 + p.size as usize]
                        } else {
                            let tier = c
                                .equipment
                                .orbitals
                                .iter()
                                .position(|o| &o.building == building)
                                .unwrap_or(0)
                                .min(2);
                            &a.combat_hulls[Art::livery(
                                g.empires()[&g.colonies()[colony].owner].color_rgb,
                            ) * 44
                                + 40
                                + tier][0]
                        }
                    }
                };
                let ratio = tex.size_vec2() / tex.size_vec2().max_elem();
                let x = if (3..=6).contains(&s.facing) {
                    [1., 0.]
                } else {
                    [0., 1.]
                };
                let y = if s.facing > 4 { [1., 0.] } else { [0., 1.] };
                p.image(
                    tex.id(),
                    Rect::from_center_size(pt, ratio * size),
                    Rect {
                        min: pos2(x[0], y[0]),
                        max: pos2(x[1], y[1]),
                    },
                    Color32::WHITE,
                );
                if s.id == active.id || Some(s.id) == self.selected {
                    p.circle_stroke(
                        pt,
                        size * 0.55,
                        Stroke::new(if s.id == active.id { 2.5_f32 } else { 1.2_f32 }, col),
                    );
                }
                let nose = DIRECTIONS[s.facing as usize];
                p.circle_filled(
                    pt + vec2(nose[0] as f32, nose[1] as f32).normalized() * size * 0.58,
                    2.5,
                    col,
                );
                let crowded = b
                    .ships
                    .iter()
                    .any(|o| o.live() && s.id != o.id && cell_range(o.position, s.position) <= 2);
                if unit >= 20.
                    && (!crowded
                        || s.id == active.id
                        || response
                            .hover_pos()
                            .is_some_and(|xy| xy.distance(pt) < unit * 0.45))
                {
                    p.text(
                        pt + vec2(0., size * 0.55),
                        Align2::CENTER_TOP,
                        &s.name,
                        FontId::proportional((unit * 0.36).clamp(11., 18.)),
                        col,
                    );
                }
            }
            for s in b.ships.iter().filter(|s| s.live()) {
                for (target, color) in [
                    (s.systems.tractor, Color32::LIGHT_BLUE),
                    (s.systems.stasis, Color32::LIGHT_GREEN),
                ] {
                    if let Some(t) = target.and_then(|id| b.ships.get(id.0)) {
                        p.line_segment([at(s.position), at(t.position)], Stroke::new(2_f32, color));
                        if s.systems.stasis == Some(t.id) {
                            p.circle_stroke(at(t.position), unit * 0.6, Stroke::new(2_f32, color));
                        }
                    }
                }
            }
            for salvo in &b.projectiles {
                let p0 = at(salvo.position);
                p.circle_filled(p0, 4., AMBER);
                p.text(
                    p0 + vec2(6., 0.),
                    Align2::LEFT_CENTER,
                    salvo.count,
                    FontId::monospace(12.),
                    AMBER,
                );
            }
            if let Some(e) = b.effects.back()
                && e.from != e.to
                && e.text.contains("hits")
            {
                p.line_segment(
                    [at(e.from), at(e.to)],
                    Stroke::new(1.8_f32, Color32::from_rgba_unmultiplied(255, 195, 87, 170)),
                );
            }
            if response.clicked()
                && let Some(pt) = response.interact_pointer_pos()
            {
                let cell = (pt - origin) / unit;
                let xy = [cell.x.round() as i32, cell.y.round() as i32];
                if let Some(s) = b.ships.iter().find(|s| s.live() && s.position == xy) {
                    self.selected = Some(s.id)
                } else if friendly && self.teleport {
                    order = Some(Maneuver::Teleport(xy));
                    self.teleport = false;
                } else if friendly && reachable.contains(&xy) {
                    order = Some(Maneuver::Move(xy));
                }
            }
        });
        let now = ctx.input(|i| i.time);
        if menu.is_none() && control.is_none() && order.is_none() && (!friendly || self.auto) {
            if now >= self.next_pilot {
                control = Some(TacticalCommand::Pilot);
                self.next_pilot = now + 0.23
            }
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        let cmd = control
            .or_else(|| {
                order.map(|action| TacticalCommand::Order {
                    ship: active.id,
                    action,
                })
            })
            .map(PlayerCommand::Tactical);
        (cmd, menu)
    }
}
fn stats(ui: &mut Ui, s: &BattleShip) {
    if s.systems.tractored {
        ui.colored_label(AMBER, format!("Tractored · speed {}", s.current_speed()));
    }
    if s.systems.web > 0 {
        ui.colored_label(AMBER, format!("Plasma web · {}", s.systems.web));
    }
    if s.systems.gravity_turns > 0 {
        ui.colored_label(AMBER, format!("Black hole · {}/3", s.systems.gravity_turns));
    }
    if s.systems.cloaked {
        ui.small("Cloaked");
    }
    if s.systems.captured {
        ui.small("Prize crew aboard");
    }
    ui.label(format!(
        "Armor {}/{}   ·   Structure {}/{}",
        s.armor, s.armor_max, s.structure, s.structure_max
    ));
    ui.small(format!(
        "Engines {}/{}   ·   Crew {}   ·   Facing {}",
        s.engines,
        s.engines_max,
        s.crew,
        ["E", "SE", "S", "SW", "W", "NW", "N", "NE"][s.facing as usize]
    ));
    ui.small(format!(
        "Shields  F {}   R {}   A {}   L {}",
        s.shields[0], s.shields[1], s.shields[2], s.shields[3]
    ));
}
