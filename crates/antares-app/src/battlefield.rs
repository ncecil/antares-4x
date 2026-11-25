mod display;
use crate::{
    art::{ACCENT, AMBER, Art, Panel, picture, plate},
    campaign::MenuAction,
    console::face,
    management::{action_key, utility_dialog},
};
use antares_sim::*;
use eframe::egui::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

struct Flight {
    from: Cell,
    to: Cell,
    started: f64,
}

#[derive(Default)]
pub struct Battlefield {
    selected: Option<BattleId>,
    bank_selection: Option<(BattleId, BTreeSet<usize>)>,
    auto: bool,
    finish: bool,
    scuttle: bool,
    history: bool,
    choose_target: bool,
    hide_grid: bool,
    hide_moves: bool,
    hide_shields: bool,
    hide_warning: bool,
    fast: bool,
    flights: BTreeMap<u32, Flight>,
    last_effect: u64,
    effect_start: f64,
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
    pub fn feedback_view(&self) -> serde_json::Value {
        serde_json::json!({"selected":self.selected, "target":self.aimed, "detail":self.detail, "banks":self.bank_selection, "options":self.options, "battle_log":self.history, "scan":self.scan})
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        b: &TacticalBattle,
        animations: bool,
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
        let now = ctx.input(|i| i.time);
        if let Some(effect) = b.effects.back()
            && self.last_effect != effect.sequence
        {
            self.last_effect = effect.sequence;
            self.effect_start = now;
        }
        let previous_detail = self.detail;
        let keys_open = self.detail.is_none()
            && self.help.is_none()
            && !self.boarding
            && !self.finish
            && !self.scuttle
            && !self.history
            && !self.choose_target;
        let mut center = None;
        let mut fit = false;
        let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let battle_keys = keys_open && !self.options && !ctx.wants_keyboard_input();
        if battle_keys && key(Key::Z) {
            self.finish = true;
        }
        if battle_keys && key(Key::OpenBracket) {
            self.auto = false;
        }
        if battle_keys && key(Key::C) {
            center = Some(active.position);
        }
        if keys_open && !self.finish && (key(Key::O) || key(Key::Escape)) {
            self.options = !self.options;
        }
        let title_height = (ctx.screen_rect().height() * 0.095).clamp(53., 80.);
        TopBottomPanel::top("targeting console")
            .frame(Frame::NONE.fill(Color32::from_rgb(10, 19, 30)))
            .exact_height(title_height)
            .show(ctx, |ui| {
                let panel = Panel::new(ui.max_rect(), vec2(820., 54.));
                let label = |x, y, w, h, text: &str, ink| {
                    let r = panel.area(x, y, w, h);
                    a.fonts[1].paint(ui.painter(), r, text, r.height() * 0.82, ink);
                };
                label(7., 2., 182., 23., g.battle_system(b.target), ACCENT);
                label(
                    7.,
                    27.,
                    182.,
                    22.,
                    &format!(
                        "Round {} / {}",
                        b.round,
                        if b.nebula {
                            "Nebula"
                        } else if b.initiative {
                            "Initiative"
                        } else {
                            "Alternating"
                        }
                    ),
                    Color32::WHITE,
                );
                if let Some(t) = chosen {
                    let face = t.face_hit(active.position);
                    label(
                        196.,
                        27.,
                        260.,
                        22.,
                        &format!(
                            "Range {}   {} shield {}",
                            cell_range(active.position, t.position),
                            FACES[face],
                            t.shields[face]
                        ),
                        AMBER,
                    );
                }
                if display::key(
                    ui,
                    a,
                    panel.area(195., 2., 260., 24.),
                    &format!(
                        "Target: {}",
                        chosen.map_or("Select vessel", |t| t.name.as_str())
                    ),
                    true,
                )
                .clicked()
                {
                    self.choose_target = true;
                }
                if display::key(
                    ui,
                    a,
                    panel.area(465., 9., 130., 36.),
                    &format!("Fire ({})", legal.len()),
                    friendly && !legal.is_empty(),
                )
                .clicked()
                    && let Some(t) = chosen
                {
                    order = Some(Maneuver::Fire {
                        banks: legal.clone(),
                        target: t.id,
                    });
                }
                for (x, label, step) in [(602., "Turn left", -1), (708., "Turn right", 1)] {
                    if display::key(
                        ui,
                        a,
                        panel.area(x, 9., 99., 36.),
                        label,
                        friendly && active.movement > 0,
                    )
                    .clicked()
                    {
                        order = Some(Maneuver::Turn(step));
                    }
                }
            });
        if self.choose_target {
            let modal = utility_dialog(
                ctx,
                a,
                "target roster",
                "Select target",
                vec2(370., 275.),
                |ui| {
                    ScrollArea::vertical()
                        .max_height(ui.available_height() - 40.)
                        .show(ui, |ui| {
                            for t in b
                                .ships
                                .iter()
                                .filter(|t| t.live() && t.owner != active.owner)
                            {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(260., 32.), Sense::hover());
                                ui.push_id(t.id.0, |ui| {
                                    if display::key(ui, a, r, &t.name, true).clicked() {
                                        self.selected = Some(t.id);
                                        self.aimed = None;
                                        self.choose_target = false;
                                    }
                                });
                            }
                        });
                    action_key(ui, a, "Cancel", true).clicked()
                },
            );
            if modal.inner || modal.should_close() {
                self.choose_target = false;
            }
        }
        TopBottomPanel::bottom("tactical feedback")
            .frame(Frame::NONE.fill(Color32::from_rgb(10, 18, 28)))
            .exact_height(title_height * 0.7)
            .show(ctx, |ui| {
                let p = Panel::new(ui.max_rect(), vec2(820., 35.));
                let next = b
                    .order
                    .get(1)
                    .map(|id| format!(" / Next: {}", b.ships[id.0].name))
                    .unwrap_or_default();
                let actor = format!(
                    "{}{}: {}{}",
                    if self.auto { "Auto / " } else { "" },
                    g.combatant_name(active.owner),
                    active.name,
                    next
                );
                let line = p.area(9., 1., 698., 16.);
                a.fonts[1].paint_aligned(
                    ui.painter(),
                    line,
                    &actor,
                    line.height() * 0.83,
                    ACCENT,
                    Align::Min,
                );
                let feedback = if self.scan {
                    "Scan: choose a vessel".into()
                } else if let Some(e) = b.effects.back() {
                    e.text.replace('_', " ")
                } else {
                    "Select a target to aim. Select it again to fire.".into()
                };
                let line = p.area(9., 18., 698., 16.);
                a.fonts[1].paint_aligned(
                    ui.painter(),
                    line,
                    &feedback,
                    line.height() * 0.85,
                    Color32::WHITE,
                    Align::Min,
                );
                if display::key(ui, a, p.area(712., 4., 100., 28.), "Battle log", true).clicked() {
                    self.history = true;
                }
            });
        let draw_console = |ui: &mut Ui| {
            let p = Panel::new(ui.max_rect(), vec2(640., 129.));
            picture(ui, &a.battle_panel, p.rect);
            let portrait = p.area(15., 28., 87., 71.);
            if let Some(tex) = hull(g, c, a, active, fold(active.facing)) {
                display::portrait(ui, portrait.shrink(3.), active, tex);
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
                        && action_key(ui, a, "Release link", friendly).clicked()
                    {
                        order = Some(Maneuver::Release);
                    }
                    if friendly
                        && (active.has("sub_space_teleporter") || active.has("phase_shifter"))
                        && action_key(
                            ui,
                            a,
                            if self.teleport {
                                "Cancel teleport"
                            } else {
                                "Choose teleport cell"
                            },
                            true,
                        )
                        .clicked()
                    {
                        self.teleport ^= true;
                    }
                } else {
                    for (i, bank) in active.banks.iter().enumerate() {
                        let enabled = banks.contains(&i);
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
                        let h = (bay.height() / 5.0).clamp(18., 30.);
                        let (field, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                        let caption = format!("{} x {name}", bank.working);
                        let r = plate(ui, field, i, &caption).on_hover_text(&info);
                        let lamp = Rect::from_center_size(
                            pos2(field.left() + 6., field.center().y),
                            Vec2::splat(7.),
                        );
                        ui.painter().rect_filled(
                            lamp,
                            1.,
                            if enabled { ACCENT } else { Color32::DARK_GRAY },
                        );
                        let text_rect = Rect::from_min_max(field.min + vec2(14., 0.), field.max);
                        a.fonts[1].paint_aligned(
                            ui.painter(),
                            text_rect,
                            &caption,
                            h * 0.78,
                            Color32::WHITE,
                            Align::Min,
                        );
                        if r.clicked() {
                            if enabled {
                                banks.remove(&i);
                            } else {
                                banks.insert(i);
                            }
                        }
                        if r.secondary_clicked() {
                            let desc = crate::designer::description(a, c, &bank.fit.weapon);
                            self.help = Some(format!("{name}\n{info}\n{desc}"));
                        }
                        let (row, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                        a.fonts[1].paint_aligned(
                            ui.painter(),
                            row,
                            &info.replace(" · ", " / "),
                            h * 0.7,
                            if state == "Ready" { ACCENT } else { AMBER },
                            Align::Min,
                        );
                    }
                    for salvo in &b.projectiles {
                        if let Some(bank) = banks
                            .iter()
                            .copied()
                            .find(|i| b.can_intercept(c, active.id, *i, salvo))
                            && action_key(ui, a, &format!("Intercept salvo {}", salvo.id), friendly)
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
                let shortcut = match i {
                    2 => Some(Key::A),
                    3 => Some(Key::S),
                    4 => Some(Key::B),
                    5 => Some(Key::R),
                    6 => Some(Key::W),
                    7 => Some(Key::D),
                    _ => None,
                };
                if r.clicked() || enabled && battle_keys && shortcut.is_some_and(&key) {
                    match i {
                        0 => self.specials = false,
                        1 => self.specials = true,
                        2 => {
                            self.auto = !self.auto;
                            self.next_pilot = now + 0.7;
                            self.scan = false;
                        }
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
            if !self.hide_warning
                && let Some(incoming) = b
                    .projectiles
                    .iter()
                    .filter(|p| p.target == active.id && !p.returning && p.intercepting.is_none())
                    .min_by_key(|p| cell_range(p.position, active.position))
            {
                let line =
                    Rect::from_min_size(map.left_bottom() - vec2(0., 17.), vec2(map.width(), 17.));
                ui.painter().rect_filled(line, 0., Color32::BLACK);
                p.text(
                    ui,
                    line,
                    format!(
                        "Incoming ×{} · {} cells",
                        incoming.count,
                        cell_range(incoming.position, active.position)
                    ),
                    11.,
                    AMBER,
                );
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
            let m = Modal::new("battle options".into())
                .frame(Frame::NONE.fill(Color32::from_rgb(15, 24, 30)))
                .show(ctx, |ui| {
                    let tex = &a.battle_options;
                    let scale = (ctx.screen_rect().height() / 350.).clamp(1., 2.);
                    let size = tex.size_vec2();
                    let (full, _) =
                        ui.allocate_exact_size(vec2(size.x + 130., size.y) * scale, Sense::hover());
                    let rect = Rect::from_min_size(full.min, size * scale);
                    picture(ui, tex, rect);
                    let panel = Panel::new(rect, tex.size_vec2());
                    if plate(
                        ui,
                        panel.area(45., 1., 76., 24.),
                        "orders",
                        "Return to orders (O)",
                    )
                    .clicked()
                    {
                        self.options = false;
                    }
                    if ui
                        .add_enabled_ui(friendly && active.ship.ship_id().is_some(), |ui| {
                            plate(
                                ui,
                                panel.area(30., 47., 110., 26.),
                                "scuttle",
                                "Self-destruct active ship",
                            )
                        })
                        .inner
                        .clicked()
                    {
                        self.scuttle = true;
                        self.options = false;
                    }
                    for (i, label) in [
                        "Missile warning",
                        "Fast animations",
                        "Show legal moves",
                        "Show shield arcs",
                        "Display grid",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let y = 88. + 16. * i as f32;
                        let on = [
                            !self.hide_warning,
                            self.fast,
                            !self.hide_moves,
                            !self.hide_shields,
                            !self.hide_grid,
                        ][i];
                        picture(
                            ui,
                            &a.battle_light[usize::from(on)],
                            panel.area(
                                19.,
                                y,
                                a.battle_light[0].size_vec2().x,
                                a.battle_light[0].size_vec2().y,
                            ),
                        );
                        let r = plate(ui, panel.area(12., y - 3., 146., 16.), label, label)
                            .on_hover_text(format!("{label} · {}", if on { "on" } else { "off" }));
                        if r.clicked() {
                            match i {
                                0 => self.hide_warning = on,
                                1 => self.fast = !on,
                                2 => self.hide_moves = on,
                                3 => self.hide_shields = on,
                                _ => self.hide_grid = on,
                            }
                        }
                    }
                    let extras = Panel::new(
                        Rect::from_min_max(rect.right_top(), full.max),
                        vec2(130., size.y),
                    );
                    for (i, label) in ["Fit view", "Resolve battle", "Save", "Load", "Return"]
                        .into_iter()
                        .enumerate()
                    {
                        if display::key(
                            ui,
                            a,
                            extras.area(5., 8. + i as f32 * 32., 120., 25.),
                            label,
                            true,
                        )
                        .clicked()
                        {
                            match i {
                                0 => fit = true,
                                1 => self.finish = true,
                                2 => menu = Some(MenuAction::Save),
                                3 => menu = Some(MenuAction::Load),
                                _ => {}
                            }
                            self.options = false;
                        }
                    }
                });
            if m.should_close() {
                self.options = false;
            }
        }
        if self.finish || self.scuttle {
            let (title, detail) = if self.finish {
                (
                    "Resolve the rest of this battle?".to_owned(),
                    "Both fleets will fight automatically to the result.",
                )
            } else {
                (
                    format!("Destroy {}?", active.name),
                    "The ship and its crew will be lost.",
                )
            };
            if let Some(yes) = crate::management::session_question(ctx, a, &title, detail) {
                if yes {
                    if self.finish {
                        control = Some(TacticalCommand::Finish);
                    } else {
                        order = Some(Maneuver::SelfDestruct);
                    }
                }
                self.finish = false;
                self.scuttle = false;
            }
        }
        if self.history {
            let m = utility_dialog(
                ctx,
                a,
                "combat history",
                "Battle log",
                vec2(480., 330.),
                |ui| {
                    ScrollArea::vertical()
                        .max_height(ui.available_height() - 40.)
                        .show(ui, |ui| {
                            if b.effects.is_empty() {
                                ui.label("No combat events yet");
                            }
                            for e in b.effects.iter().rev() {
                                ui.label(e.text.replace('_', " "));
                            }
                        });
                    action_key(ui, a, "Return", true).clicked()
                },
            );
            if m.inner || m.should_close() {
                self.history = false;
            }
        }
        if self.boarding
            && let Some(t) = chosen
        {
            let m = utility_dialog(
                ctx,
                a,
                "boarding party",
                &format!("Board {}", t.name),
                vec2(420., 195.),
                |ui| {
                    ui.add(Slider::new(&mut self.party, 1..=active.crew.div_ceil(2)).text("Crew"));
                    ui.horizontal(|ui| {
                        for (label, raid) in [("Raid", true), ("Capture", false)] {
                            if action_key(ui, a, label, true).clicked() {
                                order = Some(Maneuver::Board {
                                    target: t.id,
                                    party: self.party,
                                    raid,
                                });
                                return true;
                            }
                        }
                        action_key(ui, a, "Cancel", true).clicked()
                    })
                    .inner
                },
            );
            if m.inner || m.should_close() {
                self.boarding = false;
            }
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
            if response.is_pointer_button_down_on()
                && let Some(pt) = response.hover_pos()
            {
                let margin = 14.;
                let mut direction = Vec2::ZERO;
                for axis in 0..2 {
                    if pt[axis] - r.min[axis] < margin {
                        direction[axis] = 1.;
                    } else if r.max[axis] - pt[axis] < margin {
                        direction[axis] = -1.;
                    }
                }
                if direction != Vec2::ZERO {
                    self.pan += direction * unit * 7. * ui.input(|i| i.stable_dt.min(0.05));
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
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
            if !self.hide_grid {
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
                if friendly && !self.hide_moves {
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
                let folded = fold(s.facing);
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
                if !self.hide_shields && s.shield_max > 0 {
                    display::shields(&p, s, pt, size * 0.65);
                }
                if s.status == TacticalStatus::Withdrawing {
                    p.text(
                        pt - vec2(0., size * 0.72),
                        Align2::CENTER_BOTTOM,
                        "Withdrawing",
                        FontId::proportional(13.),
                        AMBER,
                    );
                }
                let nose = DIRECTIONS[s.facing as usize];
                p.circle_filled(
                    pt + vec2(nose[0] as f32, nose[1] as f32).normalized() * size * 0.58,
                    2.5,
                    col,
                );
                let hovered = response.hover_pos().and_then(|xy| {
                    b.ships
                        .iter()
                        .find(|other| other.live() && at(other.position).distance(xy) < unit * 0.48)
                });
                let crowded = b.ships.iter().any(|other| {
                    other.live() && other.id != s.id && cell_range(other.position, s.position) <= 2
                });
                let show_name = !crowded
                    || hovered.map_or(s.id == active.id, |over| {
                        over.id == s.id
                            || s.id == active.id && cell_range(over.position, s.position) > 3
                    });
                if unit >= 20. && show_name {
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
            self.flights
                .retain(|id, _| b.projectiles.iter().any(|salvo| salvo.id == *id));
            for salvo in &b.projectiles {
                let flight = self.flights.entry(salvo.id).or_insert(Flight {
                    from: salvo.position,
                    to: salvo.position,
                    started: now,
                });
                if flight.to != salvo.position {
                    *flight = Flight {
                        from: flight.to,
                        to: salvo.position,
                        started: now,
                    };
                }
                let travel = if self.fast { 0.2 } else { 0.55 };
                let phase = if animations {
                    ((now - flight.started) / travel).clamp(0., 1.) as f32
                } else {
                    1.
                };
                let p0 = at(flight.from).lerp(at(flight.to), phase);
                if phase < 1. && flight.from != flight.to {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
                let dest = salvo
                    .intercepting
                    .and_then(|id| {
                        b.projectiles
                            .iter()
                            .find(|s| s.id == id)
                            .map(|s| s.position)
                    })
                    .unwrap_or(b.ships[salvo.target.0].position);
                let direction = (at(dest) - p0).normalized();
                p.arrow(
                    p0 - direction * 9.,
                    direction * 15.,
                    Stroke::new(2.6_f32, AMBER),
                );
                p.circle_filled(p0, 2.5, Color32::WHITE);
                if response
                    .hover_pos()
                    .is_some_and(|xy| xy.distance(p0) < unit * 0.6)
                {
                    p.text(
                        p0 - vec2(0., 10.),
                        Align2::CENTER_BOTTOM,
                        format!(
                            "{} ×{} · {}",
                            salvo.weapon.replace('_', " "),
                            salvo.count,
                            b.ships[salvo.target.0].name
                        ),
                        FontId::proportional(13.),
                        AMBER,
                    );
                }
                p.text(
                    p0 + vec2(6., 0.),
                    Align2::LEFT_CENTER,
                    salvo.count,
                    FontId::monospace(12.),
                    AMBER,
                );
            }
            let duration = if self.fast { 0.38 } else { 0.85 };
            let elapsed = now - self.effect_start;
            if let Some(e) = b.effects.back()
                && let Some(hits) = e.hits
                && elapsed < duration
            {
                let origin = at(e.from);
                let target = at(e.to);
                if animations {
                    let phase = (elapsed / duration) as f32;
                    let radius = unit * (0.25 + 0.5 * phase);
                    let tint = if hits == 0 {
                        Color32::LIGHT_GRAY
                    } else {
                        AMBER
                    };
                    let end = if hits == 0 {
                        target + Vec2::splat(unit * 0.52)
                    } else {
                        target
                    };
                    p.line_segment([origin, end], Stroke::new(1.8_f32, tint));
                    if hits > 0 {
                        p.circle_stroke(target, radius, Stroke::new(2_f32, AMBER));
                    }
                    ctx.request_repaint_after(Duration::from_millis(32));
                }
                p.text(
                    target - vec2(0., unit * 0.7),
                    Align2::CENTER_BOTTOM,
                    if hits == 0 {
                        "Miss".into()
                    } else {
                        format!("{hits} hit{}", if hits == 1 { "" } else { "s" })
                    },
                    FontId::proportional(15.),
                    Color32::WHITE,
                );
                ctx.request_repaint_after(Duration::from_secs_f64((duration - elapsed).max(0.01)));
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
            if display::scan(ctx, g, c, a, t, &mut self.help) {
                self.detail = None;
            }
            if previous_detail == Some(t.id)
                && self.help.is_none()
                && (ctx.input(|i| i.pointer.primary_clicked())
                    || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)))
            {
                self.detail = None;
            }
        }
        if let Some(help) = &self.help
            && crate::management::notice(ctx, a, "battle help", "Combat help", help)
        {
            self.help = None;
        }
        let paused = self.detail.is_some()
            || self.help.is_some()
            || self.options
            || self.boarding
            || self.scan
            || self.choose_target
            || self.history
            || self.finish
            || self.scuttle;
        if !paused
            && menu.is_none()
            && control.is_none()
            && order.is_none()
            && (!friendly || self.auto)
        {
            if now >= self.next_pilot {
                control = Some(TacticalCommand::Pilot);
                self.next_pilot = now + if self.fast { 0.23 } else { 0.75 }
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
fn conditions(s: &BattleShip) -> Vec<String> {
    let mut rows = Vec::new();
    if s.systems.tractored {
        rows.push(format!("Tractored · speed {}", s.current_speed()));
    }
    if s.systems.web > 0 {
        rows.push(format!("Plasma web · {}", s.systems.web));
    }
    if s.systems.gravity_turns > 0 {
        rows.push(format!("Black hole · {}/3", s.systems.gravity_turns));
    }
    if s.systems.cloaked {
        rows.push("Cloaked".into());
    }
    if s.systems.captured {
        rows.push("Prize crew aboard".into());
    }
    rows
}
fn fold(facing: u8) -> usize {
    [0, 1, 2, 1, 0, 1, 2, 1][facing as usize]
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
                &a.combat_planets[p.climate as usize * 5 + p.size as usize]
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
