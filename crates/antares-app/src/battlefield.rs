mod display;
use crate::{
    art::{ACCENT, AMBER, Art, Panel, picture, plate},
    campaign::MenuAction,
    console::face,
    management::{action_key, utility_dialog},
};
use antares_sim::*;
use eframe::egui::*;
use std::{collections::VecDeque, time::Duration};

#[derive(Default)]
pub struct Battlefield {
    selected: Option<BattleId>,
    actor: Option<BattleId>,
    viewport: Option<([f32; 2], [f32; 2])>,
    queue: VecDeque<BattleEffect>,
    showing: Option<BattleEffect>,
    fading_volley: Option<(BattleEffect, f64, f64)>,
    sounds: Vec<CombatCue>,
    contact_sounds: Vec<CombatCue>,
    pub final_frame: Option<(GameState, Box<TacticalBattle>)>,
    board_mode: bool,
    quick: bool,
    auto: bool,
    finish: bool,
    scuttle: bool,
    history: bool,

    show_grid: bool,
    show_moves: bool,
    show_shields: bool,
    hide_warning: bool,
    fast: bool,
    last_effect: u64,
    effect_start: f64,
    specials: bool,
    scan: bool,
    options: bool,
    release: Option<BattleId>,
    tools: bool,
    contact: Option<u32>,
    edge_time: f32,
    warned: Option<u32>,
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
    pub fn take_sounds(&mut self) -> Vec<CombatCue> {
        std::mem::take(&mut self.sounds)
    }
    pub fn playing(&self) -> bool {
        self.showing.is_some() || !self.queue.is_empty()
    }
    fn readout<'a>(
        &self,
        ship: &'a BattleShip,
        before_contact: bool,
    ) -> (std::borrow::Cow<'a, BattleShip>, i32) {
        let mut display = std::borrow::Cow::Borrowed(ship);
        let mut internal = ship.internal_condition().0;
        // Undo pending packets in reverse so a later hit cannot appear on the console early.
        for event in self
            .showing
            .iter()
            .filter(|_| before_contact)
            .chain(self.queue.iter())
            .rev()
        {
            if matches!(event.visual,BattleVisual::Shot{target,..} if target==ship.id)
                && let Some((face, before)) = event.before_hit
            {
                let vessel = display.to_mut();
                if let Some(shield) = vessel.shields.get_mut(face) {
                    *shield = before[0];
                }
                vessel.armor = before[1];
                vessel.structure = before[2];
                internal = before[3];
            }
        }
        (display, internal)
    }
    pub fn feedback_view(&self) -> serde_json::Value {
        serde_json::json!({"selected":self.selected, "target":self.aimed, "detail":self.detail,  "options":self.options, "battle_log":self.history, "scan":self.scan})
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
        let Some(active) = b
            .active()
            .or_else(|| self.actor.and_then(|id| b.ships.get(id.0)))
            .or_else(|| b.ships.first())
        else {
            return (None, None);
        };
        let human = g.player_empire();

        let mut order = None;
        let mut control = None;
        let mut menu = None;
        let entering = self.actor.is_none();
        if entering {
            self.last_effect = b.effects.back().map_or(0, |e| e.sequence);
        }
        let chosen = self
            .selected
            .and_then(|id| b.ships.get(id.0))
            .filter(|s| s.live());
        let now = ctx.input(|i| i.time);
        for e in b.effects.iter().filter(|e| e.sequence > self.last_effect) {
            self.queue.push_back(e.clone());
        }
        if let Some(e) = b.effects.back() {
            self.last_effect = e.sequence;
        }
        let seconds = |e: Option<&BattleEffect>| {
            let base = match e.map(|e| &e.visual) {
                Some(BattleVisual::Notice) if e.is_some_and(|e| e.text.is_empty()) => 0.01,
                Some(BattleVisual::Motion { .. }) => 0.075,
                Some(BattleVisual::Transit { .. }) => 0.16,
                Some(BattleVisual::Blast { .. }) => 0.65,
                _ => 0.45,
            };
            if self.quick || !animations {
                0.01
            } else if self.fast {
                base / 2.
            } else {
                base
            }
        };
        let duration = seconds(self.showing.as_ref());
        if now - self.effect_start >= duration * 0.4 {
            self.sounds.append(&mut self.contact_sounds);
        }
        if self
            .fading_volley
            .as_ref()
            .is_some_and(|(_, start, length)| now >= start + length)
        {
            self.fading_volley = None;
        }
        // A second beam bank can start once the first has made contact. Retain
        // the outgoing packet until its impact art has finished.
        let partners = |e: &BattleEffect| match &e.visual {
            BattleVisual::Shot {
                source,
                target,
                weapon,
                ..
            } if c
                .equipment
                .weapons
                .iter()
                .any(|w| w.id == *weapon && w.kind == WeaponKind::Beam) =>
            {
                Some((*source, *target))
            }
            _ => None,
        };
        let elapsed = now - self.effect_start;
        let overlap = animations
            && !self.quick
            && self.fading_volley.is_none()
            && elapsed >= duration * 0.55
            && elapsed < duration
            && self
                .showing
                .as_ref()
                .and_then(partners)
                .is_some_and(|pair| self.queue.front().and_then(partners) == Some(pair));
        if self.showing.is_none() || elapsed >= duration || overlap {
            if overlap {
                self.fading_volley = self
                    .showing
                    .take()
                    .map(|e| (e, self.effect_start, duration));
            }
            self.showing = self.queue.pop_front();
            if let Some(e) = &self.showing
                && !self.quick
            {
                for cue in &e.cues {
                    if matches!(e.visual, BattleVisual::Shot { .. })
                        && matches!(
                            cue,
                            CombatCue::Impact | CombatCue::Shield | CombatCue::ShieldContact { .. }
                        )
                    {
                        self.contact_sounds.push(cue.clone());
                    } else {
                        self.sounds.push(cue.clone());
                    }
                }
            }
            self.effect_start = now;
        }
        let duration = seconds(self.showing.as_ref());
        if self.showing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        let actor = self.showing.as_ref().and_then(|e| match e.visual {
            BattleVisual::Shot { source, .. } => Some(source),
            BattleVisual::Motion { ship, .. } if b.ships[ship.0].speed > 0 => Some(ship),
            _ => self.actor,
        });
        let active = actor.and_then(|id| b.ships.get(id.0)).unwrap_or(active);
        let before_contact = now - self.effect_start < duration * 0.4;
        let (active_readout, internal) = self.readout(active, before_contact);
        let active = active_readout.as_ref();
        let chosen_readout = chosen.map(|t| self.readout(t, before_contact).0);
        let chosen = chosen_readout.as_deref();
        let friendly = active.owner == human;
        let changed = self.actor != Some(active.id);
        if changed {
            self.actor = Some(active.id);
            self.selected = None;
            self.board_mode = false;
            self.teleport = false;
        }
        let previous_detail = self.detail;
        let keys_open = self.detail.is_none()
            && self.help.is_none()
            && !self.boarding
            && !self.finish
            && !self.scuttle
            && !self.history
            && self.release.is_none()
            && !self.tools;
        if self.quick || !animations {
            // Drain visual work in one frame. The simulation has already committed every event.
            if self.playing() {
                if self.quick {
                    self.contact_sounds.clear();
                } else {
                    self.sounds.append(&mut self.contact_sounds);
                    self.sounds
                        .extend(self.queue.iter().flat_map(|e| e.cues.iter().cloned()));
                }
                self.sounds.push(CombatCue::EngineStop);
            }
            self.showing = None;
            self.fading_volley = None;
            self.queue.clear();
        }
        let mut center = if let Some(e) = &self.showing {
            self.viewport
                .filter(|_| !matches!(e.visual, BattleVisual::Motion{ship,..} if b.ships[ship.0].speed==0))
                .filter(|(lo, hi)| {
                    (0..2).any(|i| (e.to[i] as f32) < lo[i] || (e.to[i] as f32) > hi[i])
                })
                .map(|_| e.to)
        } else {
            changed.then_some(active.position)
        };
        if entering
            && active.owner != human
            && human == b.target.defender
            && let Some(home) = b
                .ships
                .iter()
                .find(|s| {
                    s.owner == human
                        && s.live()
                        && matches!(s.ship, CombatObject::Installation { .. })
                })
                .or_else(|| b.ships.iter().find(|s| s.owner == human && s.live()))
        {
            center = Some(home.position);
            self.next_pilot = now + 1.;
        }
        let mut fit = false;
        let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let battle_keys = keys_open && !self.options && !ctx.wants_keyboard_input();
        if battle_keys && key(Key::Z) {
            self.quick = !self.quick;
            self.auto = self.quick;
        }
        if battle_keys && key(Key::OpenBracket) {
            self.auto = false;
            self.quick = false;
        }
        if battle_keys && key(Key::C) {
            center = Some(active.position);
        }
        if keys_open && !self.finish && (key(Key::O) || key(Key::Escape)) {
            self.options = !self.options;
        }
        if friendly && battle_keys && key(Key::T) {
            order = Some(Maneuver::EndTurn);
        }
        let native_scale =
            (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / 640.);
        if self.zoom == 0. {
            self.zoom = 1.;
        }
        let screen = ctx.screen_rect();
        let background = ctx.layer_painter(LayerId::background());
        let space = &a.battle_space[usize::from(b.nebula)];
        let cover = (screen.size() / space.size_vec2()).max_elem();
        let uv_size = screen.size() / (space.size_vec2() * cover);
        background.image(
            space.id(),
            screen,
            Rect::from_center_size(pos2(0.5, 0.5), uv_size),
            Color32::WHITE,
        );
        for (layer, depth) in a.battle_stars.iter().zip([0.32, 0.55]) {
            let tile = layer.size_vec2() * native_scale * self.zoom;
            let uv =
                Rect::from_min_size((-self.pan * depth / tile).to_pos2(), screen.size() / tile);
            background.image(layer.id(), screen, uv, Color32::from_white_alpha(70));
        }
        let sprite_tick = if animations { (now * 7.) as usize } else { 0 };
        if animations {
            ctx.request_repaint_after(Duration::from_millis(70));
        }
        let draw_console = |ui: &mut Ui| {
            let area = ui.max_rect();
            let size = vec2(
                (area.height() * 640. / 129.).min(area.width()),
                area.height(),
            );
            let p = Panel::new(
                Rect::from_center_size(area.center(), size),
                vec2(640., 129.),
            );
            picture(ui, &a.battle_panel, p.rect);
            let portrait = p.area(15., 28., 87., 71.);
            picture(ui, &a.combat_effects["bar_status"][0], portrait);
            picture(
                ui,
                &a.combat_effects["bar_frame"][0],
                p.area(
                    13.,
                    24.,
                    a.combat_effects["bar_frame"][0].size_vec2().x,
                    a.combat_effects["bar_frame"][0].size_vec2().y,
                ),
            );
            for (x, y, width, height) in [(114., 27., 149., 88.), (401., 27., 87., 88.)] {
                for line in (0..height as usize).step_by(2) {
                    ui.painter().rect_filled(
                        p.area(x, y + line as f32, width, 1.),
                        0.,
                        Color32::from_rgb(12, 14, 27),
                    );
                }
            }
            if let Some(tex) = display::portrait_texture(g, c, a, active) {
                display::portrait(ui, portrait, active, &tex);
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
            display::condition(ui, a, p, active, internal);
            let bay = p.area(114., 27., 149., 88.);
            let equipment = |ui: &mut Ui| {
                if self.specials {
                    if active.specials.is_empty() {
                        ui.label("No special systems");
                    }
                    for sys in &active.specials {
                        let response = ui.colored_label(
                            if active.has(sys) {
                                ACCENT
                            } else {
                                Color32::LIGHT_RED
                            },
                            crate::designer::tech_name(c, sys),
                        );
                        if response.interact(Sense::click()).secondary_clicked() {
                            self.help = Some(crate::designer::description(a, c, sys).into());
                        }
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
                        let aimed =
                            chosen.is_some_and(|t| b.inspect_fire(c, active.id, i, t.id).is_ok());
                        let kind = c
                            .equipment
                            .weapons
                            .iter()
                            .find(|w| w.id == bank.fit.weapon)
                            .map(|w| w.kind);
                        let available = kind.map_or(bank.working, |kind| bank.available(kind));
                        let ink = if bank.working == 0 || bank.selection == BankSelection::Off {
                            Color32::LIGHT_RED
                        } else if !bank.ready
                            || available == 0
                            || bank.selection == BankSelection::Standby
                        {
                            Color32::YELLOW
                        } else if aimed {
                            Color32::GREEN
                        } else {
                            Color32::from_rgb(73, 172, 57)
                        };
                        let ammo = if kind == Some(WeaponKind::Torpedo) && bank.recharge > 0 {
                            format!(" {} turns", bank.recharge)
                        } else if kind == Some(WeaponKind::Craft) {
                            format!(" ×{available}")
                        } else if bank.fit.ammunition > 0
                            || kind == Some(WeaponKind::Bomb)
                            || bank.fit.weapon == "anti_missile_rockets"
                        {
                            format!(" ×{}", bank.ammunition)
                        } else {
                            String::new()
                        };
                        let info = format!(
                            "{} · {} installed · {} rounds",
                            crate::designer::bank_summary(c, &bank.fit),
                            bank.fit.count,
                            if kind == Some(WeaponKind::Craft) {
                                u32::from(available)
                            } else {
                                bank.ammunition
                            }
                        );
                        let h = bay.height() / 7.;
                        let (field, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                        let mount = if bank.fit.modifications & 2 != 0 {
                            "Hv "
                        } else if bank.fit.modifications & 4 != 0 {
                            "Pd "
                        } else {
                            ""
                        };
                        let arc = match bank.fit.arc {
                            FiringArc::Forward => "F",
                            FiringArc::ForwardExtended => "FX",
                            FiringArc::Aft => "A",
                            FiringArc::AftExtended => "AX",
                            FiringArc::Left => "L",
                            FiringArc::Right => "R",
                            FiringArc::All => "360",
                        };
                        let caption = format!(
                            "{} {}{} ({}){}",
                            if bank.ready && bank.selection == BankSelection::Ready {
                                available
                            } else {
                                0
                            },
                            mount,
                            a.weapon_name(&bank.fit.weapon, available),
                            arc,
                            ammo
                        );
                        let name = a.weapon_name(&bank.fit.weapon, available);
                        let r = plate(ui, field, i, &caption).on_hover_text(&info);
                        a.text.body.paint_aligned(
                            ui.painter(),
                            field,
                            &caption,
                            h * 0.82,
                            ink,
                            Align::Min,
                        );
                        if friendly && r.clicked() {
                            order = Some(Maneuver::CycleBank(i));
                        }
                        if r.secondary_clicked() {
                            let desc = crate::designer::description(a, c, &bank.fit.weapon);
                            self.help = Some(format!("{name}\n{info}\n{desc}"));
                        }
                    }
                    for salvo in &b.projectiles {
                        if let Some(bank) = (0..active.banks.len())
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
                    friendly && active.crew > 0 && !active.systems.boarded,
                    false,
                ),
                (
                    337.,
                    41.,
                    "Retreat active ship",
                    friendly && b.can_retreat(active),
                    false,
                ),
                (273., 69., "Wait · delay active ship", friendly, false),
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
                let r = if enabled {
                    r
                } else {
                    r.on_disabled_hover_text(match i {
                        _ if !friendly => "Wait for one of your ships to become active.",
                        4 if active.crew == 0 => "Boarding requires surviving crew.",
                        4 => "This ship has already boarded this activation.",
                        5 if active.ship.ship_id().is_none() => "This unit cannot retreat.",
                        5 if active.engines <= 0 => "Retreat requires working engines.",
                        5 if active.systems.tractored => "A tractor beam is holding this ship.",
                        _ => "An enemy warp dissipater prevents retreat.",
                    })
                };
                if latched {
                    crate::chrome::keys::framed(ui.painter(), rect, &r, pair, label, true);
                }
                if r.secondary_clicked() {
                    if i == 8 {
                        self.tools = true;
                    } else {
                        self.help = Some(label.to_owned());
                    }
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
                            self.quick = false;
                            self.next_pilot = now + 0.7;
                            self.scan = false;
                        }
                        3 => {
                            self.scan = !self.scan;
                            self.board_mode = false;
                        }
                        4 => {
                            self.board_mode = !self.board_mode;
                            self.scan = false;
                            self.party = active.crew.div_ceil(2);
                        }
                        5 => order = Some(Maneuver::Retreat),
                        6 => order = Some(Maneuver::Wait),
                        7 => order = Some(Maneuver::Done),
                        _ => self.options = !self.options,
                    }
                }
            }
            if let Some(group) = self
                .contact
                .and_then(|id| b.projectiles.iter().find(|p| p.id == id))
            {
                p.text(ui, p.area(400., 9., 90., 15.), "Ordnance", 12., ACCENT);
                let w = c.equipment.weapons.iter().find(|w| w.id == group.weapon);
                let speed = w.map_or(0, |w| {
                    w.projectile_speed
                        + i32::from(group.mods & 4096 != 0) * 4
                        + if w.kind == WeaponKind::Torpedo {
                            0
                        } else {
                            b.ships[group.source.0].systems.drive_bonus
                        }
                });
                for (i, line) in [
                    a.weapon_name(&group.weapon, group.count).into(),
                    format!("Count {}", group.count),
                    format!("Speed {speed}"),
                    if group.craft {
                        if group.returning {
                            "Returning".into()
                        } else {
                            let total: u8 = match group.weapon.as_str() {
                                "fighter_bays" => 4,
                                "heavy_fighter_bays" => 2,
                                _ => 1,
                            };
                            format!("Strikes left {}", total.saturating_sub(group.passes))
                        }
                    } else {
                        format!("Travel {}", (speed - group.travel_spent).max(0))
                    },
                    b.ships[group.target.0].name.clone(),
                ]
                .iter()
                .enumerate()
                {
                    p.text(
                        ui,
                        p.area(400., 28. + i as f32 * 14., 89., 13.),
                        line,
                        11.,
                        Color32::WHITE,
                    );
                }
            } else if let Some(t) = chosen {
                p.text(ui, p.area(400., 9., 90., 15.), &t.name, 12., ACCENT);
                let target_rect = p.area(403., 27., 84., 53.);
                picture(ui, &a.combat_effects["bar_status"][0], target_rect);
                if let Some(tex) = display::portrait_texture(g, c, a, t) {
                    display::portrait(ui, target_rect, t, &tex);
                }
                p.text(
                    ui,
                    p.area(400., 82., 90., 15.),
                    format!("Armor {}", t.armor),
                    11.,
                    Color32::LIGHT_BLUE,
                );
                p.text(
                    ui,
                    p.area(400., 98., 90., 15.),
                    format!("Structure {}", t.structure),
                    11.,
                    Color32::WHITE,
                );
            } else {
                display::systems(ui, a, p, active);
            }
            let map = p.area(499., 10., 123., 105.);
            let unit = map.size() / vec2(b.size[0] as f32, b.size[1] as f32);
            let loc =
                |xy: Cell| map.min + (vec2(xy[0] as f32, xy[1] as f32) + Vec2::splat(0.5)) * unit;
            if let Some((lo, hi)) = self.viewport {
                let marker = Rect::from_min_max(
                    map.min + vec2(lo[0], lo[1]) * unit,
                    map.min + vec2(hi[0], hi[1]) * unit,
                )
                .intersect(map);
                if marker.is_positive() {
                    ui.painter().rect_stroke(
                        marker,
                        0.,
                        Stroke::new(1_f32, Color32::DARK_GRAY),
                        StrokeKind::Inside,
                    );
                }
            }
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
                if friendly
                    && self.warned != Some(incoming.id)
                    && cell_range(incoming.position, active.position) <= 3
                {
                    self.warned = Some(incoming.id);
                    self.sounds.push(CombatCue::Sample(41));
                }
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
            .show_separator_line(false)
            .frame(Frame::NONE)
            .exact_height(
                (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / 640.) * 129.,
            )
            .show(ctx, draw_console);
        let slide = ctx.animate_bool_with_time(
            "tactical options slide".into(),
            self.options,
            if animations { 0.30 } else { 0. },
        );
        if slide > 0. {
            let size = a.battle_options.size_vec2() * native_scale;
            let screen = ctx.screen_rect();
            let position = pos2(
                screen.center().x + 12. * native_scale - size.x / 2.,
                screen.bottom() - size.y * slide,
            );
            Area::new("battle options".into())
                .fixed_pos(position)
                .constrain(false)
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    let tex = &a.battle_options;
                    let scale = native_scale;
                    let size = tex.size_vec2();
                    let (full, _) = ui.allocate_exact_size(size * scale, Sense::hover());
                    let rect = Rect::from_min_size(full.min, size * scale);
                    picture(ui, tex, rect);
                    let panel = Panel::new(rect, tex.size_vec2());
                    let orders = panel.area(45., 1., 76., 24.);
                    let hit = plate(ui, orders, "orders", "Return to orders (O)");
                    crate::chrome::keys::response(ui.painter(), orders, &hit, "Orders", false);
                    if hit.clicked() {
                        self.options = false;
                    }
                    let scuttle = panel.area(30., 47., 110., 26.);
                    let hit = ui
                        .add_enabled_ui(friendly && active.ship.ship_id().is_some(), |ui| {
                            plate(ui, scuttle, "scuttle", "Self-destruct active ship")
                        })
                        .inner;
                    crate::chrome::keys::response(
                        ui.painter(),
                        scuttle,
                        &hit,
                        "Self-destruct",
                        false,
                    );
                    if hit.clicked() {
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
                            self.show_moves,
                            self.show_shields,
                            self.show_grid,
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
                        let text = panel.area(34., y - 2., 126., 15.);
                        ui.painter()
                            .rect_filled(text, 0., Color32::from_rgb(16, 20, 27));
                        a.text.body.paint_plain(
                            ui.painter(),
                            text,
                            label,
                            text.height(),
                            crate::lettering::READOUT,
                            Align::Min,
                        );
                        let r = plate(ui, panel.area(12., y - 3., 146., 16.), label, label)
                            .on_hover_text(format!("{label} · {}", if on { "on" } else { "off" }));
                        if r.clicked() {
                            match i {
                                0 => self.hide_warning = on,
                                1 => self.fast = !on,
                                2 => self.show_moves = !on,
                                3 => self.show_shields = !on,
                                _ => self.show_grid = !on,
                            }
                        }
                    }
                });
        }
        if self.tools {
            let m = utility_dialog(
                ctx,
                a,
                "battle tools",
                "Battle controls",
                vec2(220., 260.),
                |ui| {
                    let rect = ui.max_rect().shrink2(vec2(16., 28.));
                    let extras = Panel::new(rect, vec2(130., 200.));
                    for (i, label) in [
                        "Fit view",
                        "Resolve battle",
                        "Save",
                        "Load",
                        "Battle log",
                        "Return",
                    ]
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
                                4 => self.history = true,
                                _ => {}
                            }
                            self.tools = false;
                        }
                    }
                },
            );
            if m.should_close() {
                self.tools = false;
            }
        }
        if let Some(target) = self.release {
            let m = utility_dialog(
                ctx,
                a,
                "release stasis",
                "Release stasis field?",
                vec2(310., 150.),
                |ui| {
                    ui.horizontal(|ui| {
                        if action_key(ui, a, "Release", true).clicked() {
                            order = Some(Maneuver::ReleaseStasis(target));
                            true
                        } else {
                            action_key(ui, a, "Cancel", true).clicked()
                        }
                    })
                    .inner
                },
            );
            if m.inner || m.should_close() {
                self.release = None;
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
                            for e in b.effects.iter().rev().filter(|e| !e.text.is_empty()) {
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
                    ui.add(Slider::new(&mut self.party, 0..=active.crew.div_ceil(2)).text("Crew"));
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
            if response.hovered() && ui.input(|i| i.smooth_scroll_delta.y) != 0. {
                self.zoom = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.004).exp())
                    .clamp(0.05, 4.);
            }
            let native = (r.height() / 351.).min(r.width() / 640.);
            let unit = 20. * native * self.zoom;
            let midpoint = vec2((b.size[0] - 1) as f32, (b.size[1] - 1) as f32) * 0.5;
            if let Some(xy) = center {
                self.pan = (midpoint - vec2(xy[0] as f32, xy[1] as f32)) * unit;
            }
            if fit {
                self.zoom = (r.width() / b.size[0] as f32).min(r.height() / b.size[1] as f32)
                    / (20. * native);
                self.pan = Vec2::ZERO;
                ctx.request_repaint();
            }
            if !response.dragged()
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
                    let dt = ui.input(|i| i.stable_dt.min(0.05));
                    self.edge_time = (self.edge_time + dt).min(1.);
                    self.pan += direction * unit * (4. + self.edge_time * 12.) * dt;
                    ctx.request_repaint_after(Duration::from_millis(16));
                } else {
                    self.edge_time = 0.;
                }
            }
            let bounds = vec2(b.size[0] as f32, b.size[1] as f32) * unit * 0.5;
            self.pan = self.pan.clamp(-bounds, bounds);
            let origin = r.center() + self.pan
                - vec2((b.size[0] - 1) as f32, (b.size[1] - 1) as f32) * unit / 2.;
            let at = |xy: Cell| origin + vec2(xy[0] as f32, xy[1] as f32) * unit;
            self.viewport = Some((
                ((r.min - origin) / unit).into(),
                ((r.max - origin) / unit).into(),
            ));
            let xy = response.hover_pos().map(|pt| {
                let v = (pt - origin) / unit;
                [v.x.round() as i32, v.y.round() as i32]
            });
            let hovered = xy.and_then(|at| b.ships.iter().find(|s| s.live() && s.occupies(at)));
            let contact = xy.and_then(|xy| b.projectiles.iter().find(|p| p.position == xy));
            if self.contact != contact.map(|p| p.id) {
                self.contact = contact.map(|p| p.id);
                ctx.request_repaint();
            }
            if !self.boarding && self.detail.is_none() {
                let next = hovered.map(|s| s.id);
                if self.selected != next {
                    self.selected = next;
                    ctx.request_repaint();
                }
            }
            if let Some(center) = b.antares_planet {
                let rect = Rect::from_center_size(
                    at(center) + Vec2::splat(2.5 * unit),
                    a.antares_planet.size_vec2() * (unit/20.),
                );
                p.image(
                    a.antares_planet.id(),
                    rect,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            if self.show_grid {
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
            if friendly && self.show_moves {
                for xy in b.destinations(active) {
                    p.rect_filled(
                        Rect::from_center_size(at(xy), Vec2::splat(unit - 1.)),
                        0.,
                        Color32::from_rgba_unmultiplied(89, 128, 161, 45),
                    );
                }
            }
            if let Some(t)=hovered{
                if self.scan{ctx.set_cursor_icon(CursorIcon::Help);}
                else if self.board_mode{ctx.set_cursor_icon(if b.can_board(active.id,t.id){CursorIcon::PointingHand}else{CursorIcon::NotAllowed});}
            }
            if friendly && !self.scan && !self.board_mode && let Some(cell) = xy {
                if hovered.is_none() && b.move_cost(active, cell).is_some() {
                    let size = active.width() as f32;
                    let cursor=match active.width(){1=>"move_small",2=>"move_medium",_=>"move_large"};
                    if let Some(frames)=a.combat_effects.get(cursor){
                        let frame=&frames[sprite_tick % 4];
                        p.image(frame.id(),Rect::from_center_size(at(cell)+Vec2::splat((size-1.)*unit/2.),frame.size_vec2()*unit/20.),crate::art::UV,Color32::WHITE);
                    }
                } else if let Some(t) = hovered
                    && (0..active.banks.len())
                        .any(|i| b.inspect_fire(c, active.id, i, t.id).is_ok())
                {
                    ctx.set_cursor_icon(CursorIcon::Crosshair);
                }else if hovered.is_none() || hovered.is_some_and(|t|t.owner!=active.owner){ctx.set_cursor_icon(CursorIcon::NotAllowed);}
            }
            for s in &b.ships {
                let mut upcoming = self.showing.iter().chain(self.queue.iter());
                let exploding = upcoming
                    .clone()
                    .any(|e| matches!(e.visual,BattleVisual::Blast{victim,..} if victim==s.id));
                if !s.live() && !exploding {
                    continue;
                }
                let motion = upcoming
                    .find(|e| matches!(e.visual,BattleVisual::Motion{ship,..} if ship==s.id));
                let (location, direction) = if let Some(m) = motion
                    && let BattleVisual::Motion { before, after, .. } = m.visual
                {
                    let phase = if self
                        .showing
                        .as_ref()
                        .is_some_and(|e| e.sequence == m.sequence)
                    {
                        ((now - self.effect_start) / duration).clamp(0., 1.) as f32
                    } else {
                        0.
                    };
                    (
                        at(m.from).lerp(at(m.to), phase),
                        if phase < 0.5 { before } else { after },
                    )
                } else {
                    (at(s.position), s.facing)
                };
                let pt = location + Vec2::splat((s.width() - 1) as f32 * unit / 2.);
                let phase = if animations && !s.reserved && !s.systems.captured {
                    [1, 2, 3, 2][(sprite_tick + s.id.0) % 4]
                } else { 0 };
                let folded = fold(direction) + phase;
                let Some(tex) = hull(g, c, a, s, folded) else {
                    continue;
                };
                let sprite = tex.size_vec2() * unit / 20.;
                let size = sprite.max_elem();
                let x = if (5..=12).contains(&direction) {
                    [1., 0.]
                } else {
                    [0., 1.]
                };
                let y = if direction < 8 && direction > 0 {
                    [1., 0.]
                } else {
                    [0., 1.]
                };
                p.image(
                    tex.id(),
                    Rect::from_center_size(pt, sprite),
                    Rect {
                        min: pos2(x[0], y[0]),
                        max: pos2(x[1], y[1]),
                    },
                    if s.systems.cloaked {
                        Color32::from_white_alpha(90)
                    } else {
                        Color32::WHITE
                    },
                );
                let overlay= if b.ships.iter().any(|caster|caster.systems.stasis==Some(s.id)) { Some("stasis_ball") }
                    else if s.systems.web>0 {Some("web_field")}
                    else if s.systems.gravity_source.is_some(){Some("black_hole_generator")}
                    else if s.systems.cloaked{Some("cloak")}else{None};
                if let Some(frames)=overlay.and_then(|k|a.combat_effects.get(k)) {
                    let img=&frames[((now*8.) as usize)%frames.len()];
                    p.image(img.id(),Rect::from_center_size(pt,Vec2::splat(size.max(unit)*1.15)),crate::art::UV,Color32::from_white_alpha(148));
                }
                if s.id == active.id && friendly && s.live() {
                    let (key, offset) = match s.width() {
                        1 => ("move_small", vec2(-3., -3.)),
                        2 => ("move_medium", vec2(-5., -4.)),
                        _ => ("move_large", vec2(-8., -8.)),
                    };
                    let frames = &a.combat_effects[key];
                    let marker = &frames[sprite_tick % 4];
                    let corner = location - Vec2::splat(unit / 2.) + offset * unit / 20.;
                    p.image(marker.id(), Rect::from_min_size(corner, marker.size_vec2() * unit / 20.), crate::art::UV, Color32::WHITE);
                }
                if self.show_shields && s.shield_max > 0 {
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
                if self.queue.iter().any(|e| matches!(e.visual, BattleVisual::Launch{group,..} if group==salvo.id)) ||
                    self.showing.as_ref().is_some_and(|e| matches!(e.visual, BattleVisual::Transit{group,..}|BattleVisual::Launch{group,..} if group==salvo.id)) {
                    continue;
                }
                let position=self.queue.iter().find_map(|e| match e.visual{BattleVisual::Transit{group,..} if group==salvo.id=>Some(e.from), _=>None}).unwrap_or(salvo.position);
                let p0=at(position);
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
                if !display::draw_ordnance(
                    &p,
                    a,
                    c,
                    &salvo.weapon,
                    salvo.count,
                    !g.turn().is_multiple_of(2),
                    heading(position, dest),
                    p0,
                    (now * 10.) as usize,
                    unit,
                ) {
                    p.arrow(
                        p0 - direction * 9.,
                        direction * 15.,
                        Stroke::new(2.6_f32, AMBER),
                    );
                    p.circle_filled(p0, 2.5, Color32::WHITE);
                }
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

            if let Some(e) = &self.showing {
                let phase = ((now - self.effect_start) / duration).clamp(0., 1.) as f32;
                let frame = display::CombatFrame { painter: &p, art: a, game: g, content: c, battle: b, unit };
                if let Some((earlier, start, length)) = &self.fading_volley {
                    frame.effect(earlier, at, ((now - start) / length).clamp(0., 1.) as f32);
                }
                frame.effect(e, at, phase);
            }
            if !self.options
                && keys_open
                && !self.playing()
                && (response.clicked() || response.secondary_clicked())
                && let Some(pt) = response.interact_pointer_pos()
            {
                let cell = (pt - origin) / unit;
                let xy = [cell.x.round() as i32, cell.y.round() as i32];
                if response.secondary_clicked() && friendly {
                    if active.current_speed() > 0 {
                        order = Some(Maneuver::Face(xy));
                    }
                } else if let Some(group) = contact
                    && !self.scan
                {
                    if let Some(bank) =
                        (0..active.banks.len()).find(|n| b.can_intercept(c, active.id, *n, group))
                    {
                        order = Some(Maneuver::Intercept {
                            bank,
                            projectile: group.id,
                        });
                    }
                } else if let Some(t) = hovered {
                    if self.scan {
                        self.detail = Some(t.id);
                    } else if b
                        .ships
                        .iter()
                        .any(|s| s.owner == human && s.systems.stasis == Some(t.id))
                    {
                        self.release = Some(t.id);
                    } else if self.board_mode && b.can_board(active.id, t.id) {
                        self.board_mode = false;
                        self.selected = Some(t.id);
                        self.boarding = true;
                    } else if !self.board_mode && friendly && t.owner != active.owner {
                        let banks = (0..active.banks.len())
                            .filter(|i| b.inspect_fire(c, active.id, *i, t.id).is_ok())
                            .collect::<Vec<_>>();
                        if !banks.is_empty() {
                            order = Some(Maneuver::Fire {
                                banks,
                                target: t.id,
                            });
                        }
                    } else if !self.board_mode && friendly && !b.initiative && b.order.contains(&t.id) {
                        order = Some(Maneuver::Select(t.id));
                    }
                } else if friendly && !self.scan && !self.board_mode {
                    if self.teleport {
                        order = Some(Maneuver::Teleport(xy));
                        self.teleport = false;
                    } else if b.move_cost(active, xy).is_some() {
                        order = Some(Maneuver::Move(xy));
                    }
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
        let paused = self.release.is_some()
            || self.tools
            || self.detail.is_some()
            || self.help.is_some()
            || self.options
            || self.boarding
            || self.scan
            || self.history
            || self.finish
            || self.scuttle;
        if !paused
            && self.showing.is_none()
            && menu.is_none()
            && control.is_none()
            && order.is_none()
            && (!friendly || self.auto)
        {
            if now >= self.next_pilot {
                control = Some(TacticalCommand::Pilot);
                self.next_pilot = now
                    + if self.quick {
                        0.
                    } else if self.fast {
                        0.12
                    } else {
                        0.45
                    }
            }
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if self.playing() {
            order = None;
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
    4 * usize::from(facing.min(16 - facing).min(facing.abs_diff(8)))
}
const HEADINGS: [&str; 16] = [
    "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW", "N", "NNE", "NE",
    "ENE",
];
fn hull(
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    s: &BattleShip,
    folded: usize,
) -> Option<TextureHandle> {
    Some(match &s.ship {
        CombatObject::Ship(id) => {
            let ship = g.combat_ship(*id)?;
            let builder = ship.builder.unwrap_or(ship.owner);
            if let Some(frames) = g
                .encounter_picture(ship)
                .and_then(|p| a.monster_hulls.get(&p))
            {
                frames[folded % frames.len()].clone()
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
                let owner = g
                    .empires()
                    .get(&s.owner)
                    .map_or(color, |e| Art::livery(e.color_rgb));
                a.tactical_hull(color, owner, shape, folded)
            }
        }
        CombatObject::Planet { world } => {
            let p = &g.planets()[world];
            a.combat_planets[p.climate as usize * 5 + p.size as usize].clone()
        }
        CombatObject::Installation { colony, building } => {
            let p = &g.planets()[&g.colonies()[colony].planet_id];
            if s.ship.surface() {
                a.combat_planets[p.climate as usize * 5 + p.size as usize].clone()
            } else {
                let tier = c
                    .equipment
                    .orbitals
                    .iter()
                    .position(|o| &o.building == building)
                    .unwrap_or(0)
                    .min(2);
                let family = Art::livery(g.empires()[&g.colonies()[colony].owner].color_rgb);
                let owner = g
                    .empires()
                    .get(&s.owner)
                    .map_or(family, |e| Art::livery(e.color_rgb));
                a.tactical_hull(family, owner, 40 + tier, folded)
            }
        }
    })
}
