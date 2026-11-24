use crate::{
    art::{ACCENT, AMBER, Art, Panel, fitted, picture, plate},
    campaign::MenuAction,
    console::face,
};
use antares_sim::*;
use eframe::egui::*;
use std::{collections::BTreeSet, time::Duration};

#[derive(Default)]
pub struct Battlefield {
    selected: Option<BattleId>,
    bank_selection: Option<(BattleId, BTreeSet<usize>)>,
    auto: bool,
    specials: bool,
    scan: bool,
    options: bool,
    detail: Option<BattleId>,
    help: Option<String>,
    boarding: bool,
    aimed: Option<BattleId>,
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
            self.aimed = None;
            self.boarding = false;
            self.teleport = false;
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
        let legal: Vec<_> = banks
            .iter()
            .copied()
            .filter(|i| chosen.is_some_and(|t| b.inspect_fire(c, active.id, *i, t.id).is_ok()))
            .collect();
        let previous_detail = self.detail;
        let keys_open = self.detail.is_none() && self.help.is_none() && !self.boarding;
        let mut center = None;
        let mut fit = false;
        if keys_open && ctx.input(|i| i.key_pressed(Key::C)) {
            center = Some(active.position);
        }
        if keys_open && ctx.input(|i| i.key_pressed(Key::O) || i.key_pressed(Key::Escape)) {
            self.options = !self.options;
        }
        TopBottomPanel::top("battle title").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "{}  ·  Round {}",
                    g.battle_system(b.target),
                    b.round
                ));
                ui.label(if b.initiative {
                    "Initiative"
                } else {
                    "Alternating sides"
                });
                if b.nebula {
                    ui.colored_label(AMBER, "Nebula");
                }
                ui.separator();
                ComboBox::from_id_salt("tactical targets")
                    .selected_text(chosen.map_or("Target", |t| &t.name))
                    .show_ui(ui, |ui| {
                        for t in b
                            .ships
                            .iter()
                            .filter(|s| s.live() && s.owner != active.owner)
                        {
                            ui.selectable_value(&mut self.selected, Some(t.id), &t.name);
                        }
                    });
                if let Some(t) = chosen {
                    let face = t.face_hit(active.position);
                    ui.label(format!(
                        "{} cells · {} shield {}",
                        cell_range(active.position, t.position),
                        FACES[face],
                        t.shields[face]
                    ));
                    if ui
                        .add_enabled(
                            friendly && !legal.is_empty(),
                            Button::new(format!("Fire ({})", legal.len())),
                        )
                        .on_hover_text("Fire selected ready banks at this target")
                        .clicked()
                    {
                        order = Some(Maneuver::Fire {
                            banks: legal.clone(),
                            target: t.id,
                        });
                    }
                }
                for (label, step) in [("Turn left", -1), ("Turn right", 1)] {
                    if ui
                        .add_enabled(friendly && active.movement > 0, Button::new(label))
                        .clicked()
                    {
                        order = Some(Maneuver::Turn(step));
                    }
                }
            });
        });
        let draw_console = |ui: &mut Ui| {
            let p = Panel::new(ui.max_rect(), vec2(640., 129.));
            picture(ui, &a.battle_panel, p.rect);
            let portrait = p.area(15., 28., 87., 71.);
            if let Some(tex) = hull(g, c, a, active, 0) {
                fitted(ui, tex, portrait.shrink(3.));
            }
            let resp = plate(ui, portrait, "center ship", "Center active ship (C)")
                .on_hover_text("Center active ship (C)");
            if resp.clicked() {
                center = Some(active.position);
            }
            if resp.secondary_clicked() {
                self.detail = Some(active.id);
            }
            p.text(ui, p.area(14., 9., 89., 14.), &active.name, 11., ACCENT);
            ui.painter()
                .rect_filled(p.area(15., 102., 87., 17.), 0., Color32::BLACK);
            p.text(
                ui,
                p.area(14., 102., 89., 17.),
                format!(
                    "Move {} · {}",
                    active.movement, HEADINGS[active.facing as usize]
                ),
                11.,
                Color32::WHITE,
            );
            let bay = p.area(114., 27., 149., 88.);
            let equipment = |ui: &mut Ui| {
                if self.specials {
                    if active.specials.is_empty() {
                        ui.label("No special systems");
                    }
                    for sys in &active.specials {
                        ui.label(sys.replace('_', " "));
                    }
                    if (active.systems.tractor.is_some() || active.systems.stasis.is_some())
                        && ui
                            .add_enabled(friendly, Button::new("Release link"))
                            .clicked()
                    {
                        order = Some(Maneuver::Release);
                    }
                    if friendly
                        && (active.has("sub_space_teleporter") || active.has("phase_shifter"))
                    {
                        ui.toggle_value(&mut self.teleport, "Choose teleport cell");
                    }
                } else {
                    for (i, bank) in active.banks.iter().enumerate() {
                        let mut enabled = banks.contains(&i);
                        let name = bank.fit.weapon.replace('_', " ");
                        let state = if bank.working == 0 {
                            "Damaged".into()
                        } else if bank.recharge > 0 {
                            format!("Recharge {}", bank.recharge)
                        } else if !bank.ready {
                            "Fired".into()
                        } else if let Some(t) = chosen {
                            b.inspect_fire(c, active.id, i, t.id)
                                .map_or_else(|e| e.to_string(), |_| "Ready".into())
                        } else {
                            "Ready".into()
                        };
                        let ammo = if bank.fit.ammunition > 0 {
                            format!(" · {} ammo", bank.ammunition)
                        } else {
                            String::new()
                        };
                        let info = format!("{:?} · {state}{ammo}", bank.fit.arc);
                        let r = ui
                            .checkbox(&mut enabled, format!("{} × {name}", bank.working))
                            .on_hover_text(&info);
                        if r.changed() {
                            if enabled {
                                banks.insert(i);
                            } else {
                                banks.remove(&i);
                            }
                        }
                        if r.secondary_clicked() {
                            let desc = crate::designer::description(a, c, &bank.fit.weapon);
                            self.help = Some(format!("{name}\n{info}\n{desc}"));
                        }
                        ui.small(info);
                    }
                    for salvo in &b.projectiles {
                        if let Some(bank) = banks
                            .iter()
                            .copied()
                            .find(|i| b.can_intercept(c, active.id, *i, salvo))
                            && ui
                                .add_enabled(
                                    friendly,
                                    Button::new(format!("Intercept salvo {}", salvo.id)),
                                )
                                .clicked()
                        {
                            order = Some(Maneuver::Intercept {
                                bank,
                                projectile: salvo.id,
                            });
                        }
                    }
                }
            };
            ui.scope_builder(UiBuilder::new().max_rect(bay), |ui| {
                ui.set_clip_rect(bay);
                ScrollArea::vertical()
                    .id_salt("equipment list")
                    .show(ui, equipment);
            });
            for (i, (x, y, label, enabled, latched)) in [
                (114., 10., "Weapons", true, !self.specials),
                (187., 10., "Specials", true, self.specials),
                (273., 13., "Auto · toggle automatic orders", true, self.auto),
                (337., 13., "Scan · choose a vessel", true, self.scan),
                (
                    273.,
                    41.,
                    "Board selected target",
                    friendly && chosen.is_some_and(|t| b.can_board(active.id, t.id)),
                    false,
                ),
                (
                    337.,
                    41.,
                    "Retreat active ship",
                    friendly && b.can_retreat(active),
                    false,
                ),
                (
                    273.,
                    69.,
                    "Wait · delay active ship",
                    friendly && !active.waited && b.order.len() > 1,
                    false,
                ),
                (337., 69., "Done · end this activation", friendly, false),
                (298., 97., "Options (O)", true, self.options),
            ]
            .into_iter()
            .enumerate()
            {
                let pair = &a.battle_keys[i];
                let size = pair[0].size_vec2();
                let rect = p.area(x, y, size.x, size.y);
                let r = ui
                    .add_enabled_ui(enabled, |ui| face(ui, rect, rect, pair, label))
                    .inner;
                if latched {
                    picture(ui, &pair[1], rect);
                }
                if r.secondary_clicked() {
                    self.help = Some(label.to_owned());
                }
                if r.clicked() {
                    match i {
                        0 => self.specials = false,
                        1 => self.specials = true,
                        2 => self.auto = !self.auto,
                        3 => self.scan = !self.scan,
                        4 => {
                            self.boarding = true;
                            self.party = active.crew.div_ceil(2);
                        }
                        5 => order = Some(Maneuver::Retreat),
                        6 => order = Some(Maneuver::Wait),
                        7 => order = Some(Maneuver::Done),
                        _ => self.options = !self.options,
                    }
                }
            }
            p.text(ui, p.area(400., 9., 90., 15.), "Systems", 12., ACCENT);
            for (i, line) in [
                format!("Armor {}/{}", active.armor, active.armor_max),
                format!("Hull {}/{}", active.structure, active.structure_max),
                format!("Drive {}/{}", active.engines, active.engines_max),
                format!("Crew {}", active.crew),
                format!("Shield {}", active.shields[0]),
            ]
            .iter()
            .enumerate()
            {
                p.text(
                    ui,
                    p.area(400., 27. + i as f32 * 13., 89., 13.),
                    line,
                    11.,
                    Color32::WHITE,
                );
            }
            let map = p.area(499., 10., 123., 105.);
            let unit = map.size() / vec2(b.size[0] as f32, b.size[1] as f32);
            let loc =
                |xy: Cell| map.min + (vec2(xy[0] as f32, xy[1] as f32) + Vec2::splat(0.5)) * unit;
            for ship in b.ships.iter().filter(|s| s.live()) {
                ui.painter().circle_filled(
                    loc(ship.position),
                    if ship.id == active.id { 4. } else { 2.8 },
                    if ship.owner == human { ACCENT } else { AMBER },
                );
            }
            for salvo in &b.projectiles {
                ui.painter()
                    .circle_filled(loc(salvo.position), 1.7, Color32::WHITE);
            }
            let r = plate(ui, map, "overview", "Recenter on this sector");
            if r.clicked()
                && let Some(pt) = r.interact_pointer_pos()
            {
                let xy = (pt - map.min) / unit;
                center = Some([xy.x as i32, xy.y as i32]);
            }
        };
        TopBottomPanel::bottom("battle console")
            .frame(Frame::NONE.fill(Color32::BLACK))
            .exact_height((ctx.screen_rect().height() * 0.26).clamp(140., 255.))
            .show(ctx, draw_console);
        if self.options {
            Modal::new("battle options".into()).show(ctx, |ui| {
                ui.heading("Battle options");
                if ui.button("Fit battlefield").clicked() {
                    fit = true;
                    self.options = false;
                }
                if ui.button("Fast finish").clicked() {
                    control = Some(TacticalCommand::Finish);
                    self.options = false;
                }
                if friendly && active.ship.ship_id().is_some() {
                    ui.menu_button("Scuttle", |ui| {
                        if ui.button("Self-destruct ship").clicked() {
                            order = Some(Maneuver::SelfDestruct);
                            self.options = false;
                            ui.close_menu();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    for (label, act) in [("Save", MenuAction::Save), ("Load", MenuAction::Load)] {
                        if ui.button(label).clicked() {
                            menu = Some(act);
                            self.options = false;
                        }
                    }
                });
                if ui.button("Return to battle").clicked() {
                    self.options = false;
                }
            });
        }
        if self.boarding
            && let Some(t) = chosen
        {
            Modal::new("boarding party".into()).show(ctx, |ui| {
                ui.heading(format!("Board {}", t.name));
                ui.add(Slider::new(&mut self.party, 1..=active.crew.div_ceil(2)).text("Crew"));
                ui.horizontal(|ui| {
                    for (label, raid) in [("Raid", true), ("Capture", false)] {
                        if ui.button(label).clicked() {
                            order = Some(Maneuver::Board {
                                target: t.id,
                                party: self.party,
                                raid,
                            });
                            self.boarding = false;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.boarding = false;
                    }
                });
            });
        }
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
            let midpoint = vec2((b.size[0] - 1) as f32, (b.size[1] - 1) as f32) * 0.5;
            if let Some(xy) = center {
                self.pan = (midpoint - vec2(xy[0] as f32, xy[1] as f32)) * unit;
            }
            if fit {
                self.zoom = 1.;
                self.pan = Vec2::ZERO;
                ctx.request_repaint();
            }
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
                let Some(tex) = hull(g, c, a, s, folded) else {
                    continue;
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
            if (response.clicked() || response.secondary_clicked())
                && let Some(pt) = response.interact_pointer_pos()
            {
                let cell = (pt - origin) / unit;
                let xy = [cell.x.round() as i32, cell.y.round() as i32];
                if let Some(s) = b.ships.iter().find(|s| s.live() && s.position == xy) {
                    if self.scan || response.secondary_clicked() {
                        self.detail = Some(s.id);
                        self.scan = false;
                    } else if friendly
                        && s.owner != active.owner
                        && self.aimed == Some(s.id)
                        && self.selected == Some(s.id)
                        && !legal.is_empty()
                    {
                        order = Some(Maneuver::Fire {
                            banks: legal.clone(),
                            target: s.id,
                        });
                    } else if s.owner != active.owner {
                        self.selected = Some(s.id);
                        self.aimed = Some(s.id);
                    } else {
                        self.detail = Some(s.id);
                    }
                } else if response.secondary_clicked() && friendly && active.movement > 0 {
                    let diff = (heading(active.position, xy) + 8 - active.facing) % 8;
                    if diff != 0 {
                        order = Some(Maneuver::Turn(if diff <= 4 { 1 } else { -1 }));
                    }
                } else if response.clicked() && friendly && self.teleport {
                    order = Some(Maneuver::Teleport(xy));
                    self.teleport = false;
                } else if response.clicked() && friendly && reachable.contains(&xy) {
                    order = Some(Maneuver::Move(xy));
                }
            }
        });
        if let Some(t) = self.detail.and_then(|id| b.ships.get(id.0)) {
            Modal::new("scan detail".into())
                .frame(Frame::NONE.fill(Color32::BLACK))
                .show(ctx, |ui| {
                    let height = (ctx.screen_rect().height() * 0.81).min(535.);
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(height * 341. / 406., height), Sense::hover());
                    picture(ui, &a.battle_detail, rect);
                    let p = Panel::new(rect, vec2(341., 406.));
                    let inner = p.area(17., 16., 307., 374.);
                    ui.painter()
                        .rect_filled(inner, 1., Color32::from_rgb(11, 18, 28));
                    ui.scope_builder(UiBuilder::new().max_rect(inner.shrink(8.)), |ui| {
                        ui.heading(&t.name);
                        ui.label(g.combatant_name(t.owner));
                        if let Some(tex) = hull(g, c, a, t, 0) {
                            let (_, r) =
                                ui.allocate_space(vec2(ui.available_width(), height * 0.18));
                            fitted(ui, tex, r);
                        }
                        ScrollArea::vertical()
                            .max_height(height * 0.47)
                            .show(ui, |ui| {
                                stats(ui, t);
                                ui.separator();
                                for bank in &t.banks {
                                    let row = ui.label(format!(
                                        "{} × {} · {:?}",
                                        bank.working,
                                        bank.fit.weapon.replace('_', " "),
                                        bank.fit.arc
                                    ));
                                    if row.secondary_clicked() {
                                        self.help = Some(format!(
                                            "{} · {:?}\n{}",
                                            bank.fit.weapon.replace('_', " "),
                                            bank.fit.arc,
                                            crate::designer::description(a, c, &bank.fit.weapon)
                                        ));
                                    }
                                }
                                for sys in &t.specials {
                                    ui.label(sys.replace('_', " "));
                                }
                            });
                        if ui.button("Return to battle").clicked() {
                            self.detail = None;
                        }
                    });
                });
            if previous_detail == Some(t.id)
                && self.help.is_none()
                && (ctx.input(|i| i.pointer.primary_clicked())
                    || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)))
            {
                self.detail = None;
            }
        }
        if let Some(help) = self.help.clone() {
            Modal::new("battle help".into()).show(ctx, |ui| {
                ui.heading("Combat help");
                ui.label(help);
                if ui.button("Close").clicked()
                    || ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter))
                {
                    self.help = None;
                }
            });
        }
        let paused = self.detail.is_some()
            || self.help.is_some()
            || self.options
            || self.boarding
            || self.scan;
        let now = ctx.input(|i| i.time);
        if !paused
            && menu.is_none()
            && control.is_none()
            && order.is_none()
            && (!friendly || self.auto)
        {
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

const FACES: [&str; 4] = ["front", "right", "aft", "left"];
const HEADINGS: [&str; 8] = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"];
fn hull<'a>(
    g: &GameState,
    c: &ContentRegistry,
    a: &'a Art,
    s: &BattleShip,
    folded: usize,
) -> Option<&'a TextureHandle> {
    Some(match &s.ship {
        CombatObject::Ship(id) => {
            let ship = g.combat_ship(*id)?;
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
                &a.combat_hulls[Art::livery(g.empires()[&g.colonies()[colony].owner].color_rgb)
                    * 44
                    + 40
                    + tier][0]
            }
        }
    })
}
