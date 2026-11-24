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

pub(super) fn portrait(ui: &Ui, rect: Rect, ship: &BattleShip, tex: &TextureHandle) {
    let scale = (rect.height() / 49.).min(rect.width() / 49.);
    let size = tex.size_vec2() * scale;
    let ratio = (rect.size() / size).min_elem().min(1.);
    let image = Rect::from_center_size(rect.center(), size * ratio);
    let mut uv = UV;
    if (3..=6).contains(&ship.facing) {
        std::mem::swap(&mut uv.min.x, &mut uv.max.x);
    }
    if ship.facing > 4 {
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
        let angle = std::f32::consts::FRAC_PI_4 * (f32::from(ship.facing) + 2. * face as f32);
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
                portrait(ui, image, t, tex);
            }
            for (i, text) in [
                g.combatant_name(t.owner).to_owned(),
                format!("Movement {} / {}", t.movement, t.current_speed()),
                format!("Facing {}   Crew {}", HEADINGS[t.facing as usize], t.crew),
                format!("Beam attack {:+}   defense {:+}", t.offense, t.defense),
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
                                b.fit.weapon.replace('_', " "),
                                b.fit.arc,
                                if b.ready { "Ready" } else { "Spent" }
                            ),
                            crate::designer::description(a, c, &b.fit.weapon),
                            Color32::WHITE,
                        );
                    }
                    for sys in &t.specials {
                        row(
                            &sys.replace('_', " "),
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
