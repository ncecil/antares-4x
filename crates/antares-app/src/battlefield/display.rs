use super::*;
use crate::art::UV;

/// A console field with live lettering, including fallback glyphs for pack names.
pub(super) fn key(ui: &mut Ui, a: &Art, rect: Rect, label: &str, enabled: bool) -> Response {
    let mut field = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(label));
    if !enabled {
        field.disable();
    }
    let r = plate(&mut field, rect, label, label);
    let held = r.is_pointer_button_down_on() && r.contains_pointer();
    // Stretch the unlettered metal beside the installed Wait caption. Its two
    // end caps retain the same proportions as the other battle-console keys.
    let texture = &a.battle_keys[6][usize::from(held)];
    let native = texture.size_vec2();
    let cap = (rect.height() * 7. / native.y).min(rect.width() * 0.22);
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_gray(145)
    };
    for (left, right, u, v) in [
        (rect.left(), rect.left() + cap, 0., 7.),
        (rect.left() + cap, rect.right() - cap, 7., 8.),
        (rect.right() - cap, rect.right(), native.x - 7., native.x),
    ] {
        let dst = Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom()));
        let uv = Rect::from_min_max(pos2(u / native.x, 0.), pos2(v / native.x, 1.));
        ui.painter().image(texture.id(), dst, uv, tint);
    }
    let ink = if held {
        Color32::from_rgb(88, 44, 4)
    } else {
        Color32::from_rgb(16, 19, 26)
    };
    a.fonts[2].key_caption(
        ui.painter(),
        rect.shrink2(vec2(cap, 4.)),
        label,
        rect.height() * 0.52,
        ink,
    );
    if r.has_focus() {
        ui.painter()
            .rect_stroke(rect, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    r
}

pub(super) fn systems(ui: &Ui, a: &Art, p: Panel, ship: &BattleShip) {
    let ink = Color32::from_rgb(150, 176, 221);
    let row = |text: &str, y: f32, align| {
        let rect = p.area(404., y, 82., 10.);
        a.fonts[1].paint_aligned(ui.painter(), rect, text, rect.height() * 0.9, ink, align);
    };
    row("Systems", 10., Align::Center);
    let i = &ship.systems.internals;
    let rows = [
        (
            if ship.speed == 0 { "Immobile" } else { "Drive" },
            (ship.speed > 0).then_some(ship.engines),
        ),
        (
            if i.shield_initial == 0 {
                "No Shields"
            } else {
                "Shields"
            },
            (i.shield_initial > 0).then_some(i.shield),
        ),
        ("Computer", Some(i.computer)),
        ("Structure", Some(ship.structure)),
        ("Armor", Some(ship.armor)),
        ("Max Speed", Some(ship.current_speed())),
        ("Remaining", Some(ship.movement)),
    ];
    for ((label, value), y) in rows.into_iter().zip([32., 42., 52., 62., 72., 92., 103.]) {
        row(label, y, Align::Min);
        if let Some(value) = value {
            row(&value.to_string(), y, Align::Max);
        }
    }
}

pub(super) fn portrait_texture(
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    s: &BattleShip,
) -> Option<TextureHandle> {
    if let CombatObject::Planet { world } = s.ship {
        return Some(a.combat_planets[g.planets()[&world].climate as usize * 5].clone());
    }
    super::hull(g, c, a, s, super::fold(s.facing))
}

pub(super) fn portrait(ui: &Ui, rect: Rect, ship: &BattleShip, tex: &TextureHandle) {
    let scale = (rect.height() / 71.).min(rect.width() / 87.);
    let size = tex.size_vec2() * scale;
    let ratio = (rect.size() / size).min_elem().min(1.);
    let image = Rect::from_center_size(rect.center(), size * ratio);
    let mut uv = UV;
    if (5..=12).contains(&ship.facing) {
        std::mem::swap(&mut uv.min.x, &mut uv.max.x);
    }
    if ship.facing < 8 && ship.facing > 0 {
        std::mem::swap(&mut uv.min.y, &mut uv.max.y);
    }
    ui.painter().image(tex.id(), image, uv, Color32::WHITE);
    if ship.shield_max > 0 {
        shields(
            ui.painter(),
            ship,
            rect.center(),
            (image.size().max_elem() * 0.57 + 3.).min(rect.height() * 0.48),
        );
    }
}

pub(super) fn shields(p: &Painter, ship: &BattleShip, center: Pos2, radius: f32) {
    for (face, charge) in ship.shields.iter().enumerate() {
        let angle = std::f32::consts::FRAC_PI_8 * (f32::from(ship.facing) + 4. * face as f32);
        let points = (0..7)
            .map(|j| center + Vec2::angled(angle + (j as f32 - 3.) * 0.18) * radius)
            .collect();
        let color = if *charge > 0 {
            Color32::from_rgba_unmultiplied(
                101,
                175,
                249,
                (65 + 135 * charge / ship.shield_max.max(1)).clamp(65, 200) as u8,
            )
        } else {
            Color32::DARK_GRAY
        };
        p.add(Shape::line(points, Stroke::new(1.7_f32, color)));
    }
}

pub(super) fn scan(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    t: &BattleShip,
    help: &mut Option<String>,
) -> bool {
    Modal::new("scan detail".into())
        .frame(Frame::NONE.fill(Color32::BLACK))
        .show(ctx, |ui| {
            let height = (ctx.screen_rect().height() * 0.85).min(650.);
            let size = vec2((height * 1.05).min(ctx.screen_rect().width() - 24.), height);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            picture(ui, &a.battle_detail, rect);
            let p = Panel::new(rect, vec2(400., 400.));
            let board = p.area(12., 12., 376., 376.);
            ui.painter()
                .rect_filled(board, 0., Color32::from_rgb(11, 20, 32));
            let title = p.area(20., 17., 360., 26.);
            a.fonts[3].paint(ui.painter(), title, &t.name, title.height() * 0.85, AMBER);
            let image = p.area(22., 52., 105., 108.);
            if let Some(tex) = hull(g, c, a, t, fold(t.facing)) {
                portrait(ui, image, t, &tex);
            }
            for (i, text) in [
                g.combatant_name(t.owner).to_owned(),
                format!("Movement {} / {}", t.movement, t.current_speed()),
                format!("Facing {}   Crew {}", HEADINGS[t.facing as usize], t.crew),
                format!(
                    "Beam attack {:+}   defense {:+}",
                    t.offense,
                    t.beam_defense()
                ),
            ]
            .iter()
            .enumerate()
            {
                let line = p.area(138., 52. + 25. * i as f32, 237., 19.);
                a.fonts[1].paint_aligned(
                    ui.painter(),
                    line,
                    text,
                    line.height() * 0.84,
                    if i == 0 { ACCENT } else { Color32::WHITE },
                    Align::Min,
                );
            }
            for (i, (name, v, max)) in [
                ("Armor", t.armor, t.armor_max),
                ("Structure", t.structure, t.structure_max),
                ("Engines", t.engines, t.engines_max),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 22. + i as f32 * 120.;
                let bar = p.area(x, 180., 110., 5.);
                ui.painter().rect_filled(bar, 0., Color32::from_gray(48));
                let fraction = (v as f32 / max.max(1) as f32).clamp(0., 1.);
                ui.painter().rect_filled(
                    Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())),
                    0.,
                    ACCENT,
                );
                let line = p.area(x, 161., 110., 18.);
                a.fonts[1].paint(
                    ui.painter(),
                    line,
                    &format!("{name} {v}/{max}"),
                    line.height() * 0.84,
                    Color32::WHITE,
                );
            }
            let shields = p.area(22., 192., 354., 24.);
            a.fonts[1].paint(
                ui.painter(),
                shields,
                &format!(
                    "Shields   Front {}   Right {}   Aft {}   Left {}",
                    t.shields[0], t.shields[1], t.shields[2], t.shields[3]
                ),
                shields.height() * 0.74,
                ACCENT,
            );
            let bay = p.area(22., 223., 356., 124.);
            let mut rows = ui.new_child(UiBuilder::new().max_rect(bay));
            rows.set_clip_rect(bay);
            ScrollArea::vertical()
                .id_salt("scan systems")
                .show(&mut rows, |ui| {
                    let h = bay.height() / 5.;
                    let mut row = |name: &str, detail: &str, ink| {
                        let (r, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                        a.fonts[1].paint_aligned(ui.painter(), r, name, h * 0.66, ink, Align::Min);
                        if !detail.is_empty() && response.on_hover_text(detail).secondary_clicked()
                        {
                            *help = Some(format!("{name}\n{detail}"));
                        }
                    };
                    row("Weapons and systems", "", AMBER);
                    for b in &t.banks {
                        row(
                            &format!(
                                "{} x {}   {:?}   {}",
                                b.working,
                                a.weapon_name(&b.fit.weapon, b.working),
                                b.fit.arc,
                                if b.ready { "Ready" } else { "Spent" }
                            ),
                            crate::designer::description(a, c, &b.fit.weapon),
                            Color32::WHITE,
                        );
                    }
                    for sys in &t.specials {
                        row(
                            crate::designer::tech_name(c, sys),
                            crate::designer::description(a, c, sys),
                            Color32::WHITE,
                        );
                    }
                    for condition in conditions(t) {
                        row(&condition, "", AMBER);
                    }
                });
            key(ui, a, p.area(131., 353., 138., 24.), "Return", true).clicked()
        })
        .inner
}

/// Missile packets spread out as more launchers fire. Craft fly in wings of four.
fn formation(count: u16, kind: WeaponKind, alternate: bool) -> &'static [i8] {
    if kind == WeaponKind::Torpedo {
        return match (count / 5 + 1).min(4) {
            1 => &[-1],
            2 if alternate => &[1, 5],
            2 => &[3, 7],
            3 if alternate => &[-1, 1, 5],
            3 => &[-1, 3, 7],
            _ => &[1, 3, 5, 7],
        };
    }
    let size = if kind == WeaponKind::Craft {
        count / 4
    } else {
        count / 5 + 1
    };
    match size.clamp(1, 9) {
        1 => &[-1],
        2 => &[1, 5],
        3 if alternate => &[-1, 3, 7],
        3 => &[-1, 1, 5],
        4 => &[1, 3, 5, 7],
        5 => &[-1, 1, 3, 5, 7],
        6 => &[1, 2, 3, 5, 6, 7],
        7 => &[-1, 1, 2, 3, 5, 6, 7],
        8 => &[0, 1, 2, 3, 4, 5, 6, 7],
        _ => &[-1, 0, 1, 2, 3, 4, 5, 6, 7],
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_ordnance(
    p: &Painter,
    a: &Art,
    c: &ContentRegistry,
    weapon: &str,
    count: u16,
    alternate: bool,
    face: u8,
    point: Pos2,
    tick: usize,
    unit: f32,
) -> bool {
    let Some(w) = c.equipment.weapons.iter().find(|w| w.id == weapon) else {
        return false;
    };
    let Some(family) = w.projectile_picture else {
        return false;
    };
    let Some(frames) = a
        .ordnance
        .get(family * 16 + usize::from((16 - face) % 16))
        .filter(|f| !f.is_empty())
    else {
        return false;
    };
    let members = formation(count, w.kind, alternate);
    let spacing = match (w.kind, members.len()) {
        (WeaponKind::Torpedo, _) => vec2(17., 17.),
        (_, 2) => vec2(7.5, 6.),
        _ => vec2(15., 12.),
    };
    for (i, &slot) in members.iter().enumerate() {
        let offset = if slot < 0 {
            Vec2::ZERO
        } else {
            let angle = (f32::from(slot) * 2. + f32::from(face)) * std::f32::consts::TAU / 16.;
            vec2(angle.sin() * spacing.x, -angle.cos() * spacing.y) * unit / 20.
        };
        let frame = if w.kind == WeaponKind::Craft {
            tick
        } else {
            tick + i
        };
        let tex = &frames[frame % frames.len()];
        p.image(
            tex.id(),
            Rect::from_center_size(point + offset, tex.size_vec2() * unit / 20.),
            UV,
            Color32::WHITE,
        );
    }
    true
}

pub(super) struct CombatFrame<'a> {
    pub painter: &'a Painter,
    pub art: &'a Art,
    pub game: &'a GameState,
    pub content: &'a ContentRegistry,
    pub battle: &'a TacticalBattle,
    pub unit: f32,
}

impl CombatFrame<'_> {
    fn animation(&self, key: &str, point: Pos2, diameter: f32, phase: f32) {
        if let Some(frames) = self.art.combat_effects.get(key).filter(|f| !f.is_empty()) {
            let tex = &frames[((phase * frames.len() as f32) as usize).min(frames.len() - 1)];
            let size = tex.size_vec2() * diameter / tex.size_vec2().max_elem();
            self.painter.image(
                tex.id(),
                Rect::from_center_size(point, size),
                UV,
                Color32::WHITE,
            );
        }
    }

    fn beam_animation(&self, key: &str, from: Pos2, to: Pos2, phase: f32) {
        let Some(frames) = self.art.combat_effects.get(key).filter(|f| !f.is_empty()) else {
            return;
        };
        let texture = &frames[((phase * frames.len() as f32) as usize).min(frames.len() - 1)];
        let delta = to - from;
        let middle = from + delta * 0.5;
        let mut mesh = Mesh::with_texture(texture.id());
        let size = vec2(delta.length(), texture.size_vec2().y * self.unit / 20.);
        mesh.add_rect_with_uv(Rect::from_center_size(middle, size), UV, Color32::WHITE);
        mesh.rotate(emath::Rot2::from_angle(delta.angle()), middle);
        self.painter.add(Shape::mesh(mesh));
    }

    pub fn effect(&self, e: &BattleEffect, at: impl Fn(Cell) -> Pos2, phase: f32) {
        let p = self.painter;
        let center = |id: BattleId, anchor: Cell| {
            at(anchor) + Vec2::splat((self.battle.ships[id.0].width() - 1) as f32 * self.unit / 2.)
        };
        match &e.visual {
            BattleVisual::Motion { .. } => {}
            BattleVisual::Notice => {
                if !e.text.is_empty() {
                    p.text(
                        at(e.to),
                        Align2::CENTER_BOTTOM,
                        &e.text,
                        FontId::proportional(self.unit * 0.45),
                        AMBER,
                    );
                }
            }
            BattleVisual::Launch {
                weapon,
                group,
                count,
            } => {
                let target = self
                    .battle
                    .projectiles
                    .iter()
                    .find(|p| p.id == *group)
                    .map(|p| self.battle.ships[p.target.0].position)
                    .unwrap_or(e.to);
                draw_ordnance(
                    p,
                    self.art,
                    self.content,
                    weapon,
                    *count,
                    !self.game.turn().is_multiple_of(2),
                    heading(e.from, target),
                    at(e.from),
                    (phase * 8.) as usize,
                    self.unit,
                );
            }
            BattleVisual::Transit { weapon, count, .. } => {
                draw_ordnance(
                    p,
                    self.art,
                    self.content,
                    weapon,
                    *count,
                    !self.game.turn().is_multiple_of(2),
                    heading(e.from, e.to),
                    at(e.from).lerp(at(e.to), phase),
                    (phase * 8.) as usize,
                    self.unit,
                );
            }
            BattleVisual::Blast {
                victim,
                wave,
                detonator,
            } => {
                let body = &self.battle.ships[victim.0];
                if let Some(kind) = &body.systems.monster {
                    let variant = if body.hull == 2 {
                        "stationary"
                    } else {
                        "roaming"
                    };
                    let effect = format!("{kind}_{variant}_death");
                    if self.art.combat_effects.contains_key(&effect) {
                        self.animation(&effect, center(*victim, e.to), self.unit * 3., phase);
                        return;
                    }
                }
                self.animation(
                    if *detonator {
                        "detonation"
                    } else if *wave {
                        "blast"
                    } else {
                        "hull_death"
                    },
                    center(*victim, e.to),
                    self.unit
                        * if *wave {
                            13.5
                        } else {
                            (self.battle.ships[victim.0].width() + 1) as f32
                        },
                    phase,
                );
            }
            BattleVisual::Intercept { weapon, losses } => {
                let from = at(e.from);
                let to = at(e.to);
                if phase < 0.65 {
                    let progress = (phase * 2.).min(1.);
                    p.line_segment(
                        [
                            from.lerp(to, (progress - 0.6).max(0.)),
                            from.lerp(to, progress),
                        ],
                        Stroke::new(
                            self.unit * 0.055,
                            if weapon == "anti_missile_rockets" {
                                AMBER
                            } else {
                                Color32::LIGHT_RED
                            },
                        ),
                    );
                }
                if phase >= 0.4 && *losses > 0 {
                    self.animation("impact", to, self.unit, (phase - 0.4) / 0.6);
                    p.text(
                        to - vec2(0., self.unit * 0.55),
                        Align2::CENTER_BOTTOM,
                        format!("−{losses}"),
                        FontId::proportional(self.unit * 0.5),
                        Color32::WHITE,
                    );
                }
            }
            BattleVisual::Device { weapon } => {
                let from = at(e.from);
                let to = at(e.to);
                match weapon.as_str() {
                    "gyro_destabilizer" | "stasis_field" | "tractor_beam" => {
                        self.beam_animation(weapon, from, to, phase)
                    }
                    "stellar_converter" => {
                        self.beam_animation(weapon, from, to, phase);
                        if phase > 0.5 {
                            self.animation(
                                "converter_contact",
                                to,
                                self.unit * 4.,
                                phase * 2. - 1.,
                            );
                        }
                    }
                    "pulsar" => {
                        self.animation("blast", from, self.unit * 7. * phase.max(0.1), phase)
                    }
                    "npc_weapon_45" => self.animation("plasma_web", to, self.unit * 3., phase),
                    _ if self
                        .content
                        .equipment
                        .weapons
                        .iter()
                        .any(|w| w.id == *weapon && w.kind == WeaponKind::Bomb) =>
                    {
                        let bio = matches!(weapon.as_str(), "death_spores" | "bio_terminator");
                        let frames = &self.art.bomb_effects[usize::from(bio)];
                        if let Some(tex) = frames.get(
                            ((phase * frames.len() as f32) as usize)
                                .min(frames.len().saturating_sub(1)),
                        ) {
                            p.image(
                                tex.id(),
                                Rect::from_center_size(to, Vec2::splat(self.unit * 3.)),
                                UV,
                                Color32::WHITE,
                            );
                        }
                    }
                    _ => self.animation(weapon, to, self.unit * 3., phase),
                }
            }
            BattleVisual::Shot {
                source,
                target,
                weapon,
                count,
                mods,
                shield,
                physical,
            } => {
                let s = &self.battle.ships[source.0];
                let t = &self.battle.ships[target.0];
                let from = center(*source, e.from);
                let hit = center(*target, e.to);
                let fitted = s.ship.ship_id().and_then(|id| self.game.combat_ship(id));
                let shape = if s.hull < 5 {
                    s.hull * 8
                        + fitted
                            .and_then(|v| v.fitted.as_ref())
                            .map_or(0, |f| usize::from(f.fit.picture_variant % 8))
                } else {
                    43
                };
                let color = fitted
                    .and_then(|v| self.game.empires().get(&v.builder.unwrap_or(v.owner)))
                    .map_or(0, |v| Art::livery(v.color_rgb));
                let points = self.art.fire_points.get(color * 49 + shape);
                let ray = (hit - from).normalized();
                let missed = e.hits == Some(0);
                let end = if missed {
                    hit + ray * self.unit * 2. + ray.rot90() * self.unit * 0.7
                } else {
                    hit
                };
                let kind = self
                    .content
                    .equipment
                    .weapons
                    .iter()
                    .find(|w| w.id == *weapon)
                    .map(|w| w.kind);
                if phase < 0.68 && (kind == Some(WeaponKind::Beam) || weapon == "proton_torpedoes")
                {
                    let tint = match weapon.as_str() {
                        "laser_cannon" | "fusion_beam" => Color32::from_rgb(255, 57, 41),
                        "phasor" | "plasma_cannon" => Color32::from_rgb(254, 194, 57),
                        "disrupter_cannon" | "particle_beam" => Color32::from_rgb(145, 107, 255),
                        _ => Color32::from_rgb(97, 195, 255),
                    };
                    let bursts = if mods & 128 != 0 { 3. } else { 1. };
                    let travel = (phase / 0.68 * bursts).fract();
                    for i in 0..match count {
                        0..=10 => 1,
                        11..=29 => 2,
                        30..=59 => 3,
                        60..=98 => 4,
                        _ => 5,
                    } {
                        let offset = points.map_or(Vec2::ZERO, |points| {
                            let [x, y] = points[i % 4];
                            emath::Rot2::from_angle(
                                f32::from(s.facing) * std::f32::consts::FRAC_PI_8,
                            ) * vec2(f32::from(x) - 26., f32::from(y) - 24.)
                                * self.unit
                                / 20.
                        });
                        let muzzle = from + offset;
                        p.line_segment(
                            [
                                muzzle.lerp(end, (travel * 2. - 1.).max(0.)),
                                muzzle.lerp(end, (travel * 3.).min(1.)),
                            ],
                            Stroke::new(self.unit * if mods & 2 != 0 { 0.11 } else { 0.055 }, tint),
                        );
                    }
                }
                if !missed && phase > 0.40 {
                    let tphase = (phase - 0.40) / 0.60;
                    let size = (t.width() as f32 + 0.6) * self.unit;
                    if *shield > 0 {
                        self.animation("shield", hit, size, tphase);
                    }
                    if *physical > 0 {
                        self.animation("impact", hit, size * 0.65, tphase);
                    }
                    if shield + physical > 0 {
                        p.text(
                            hit - vec2(0., size * (0.35 + 0.25 * tphase)),
                            Align2::CENTER_BOTTOM,
                            shield + physical,
                            FontId::proportional(self.unit * 0.55),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
    }
}

pub(super) fn condition(ui: &Ui, a: &Art, p: Panel, s: &BattleShip, internal: i32) {
    let sprite = |key: &str, x: f32, y: f32| {
        let t = &a.combat_effects[key][0];
        let size = t.size_vec2();
        picture(ui, t, p.area(x, y, size.x, size.y));
    };
    sprite("bar_background", 14., 103.);
    if s.ship.surface() || s.systems.monster.is_some() {
        sprite("bar_planet", 15., 110.);
        if s.systems.monster.is_some() {
            sprite("bar_monster", 15., 104.);
        }
    }
    let dark = Color32::from_rgb(43, 45, 50);
    let mask = |x: f32, y: f32, w: f32| {
        if w > 0. {
            ui.painter().rect_filled(p.area(x, y, w, 4.), 0., dark);
        }
    };
    let lost = |v: i32, m: i32| {
        if m > 0 {
            1. - v.clamp(0, m) as f32 / m as f32
        } else {
            0.
        }
    };
    let damage = 44. * lost(s.armor, s.armor_max);
    mask(15., 104., damage);
    mask(103. - damage, 104., damage);
    mask(15., 110., 44. * lost(s.structure, s.structure_max));
    let (_, full) = s.internal_condition();
    let damage = 44. * lost(internal, full);
    mask(103. - damage, 110., damage);
}
