use super::*;

fn replace_bank(fit: &mut Blueprint, i: usize, bank: Option<WeaponBank>) {
    if i < fit.banks.len() {
        fit.banks.remove(i);
    }
    if let Some(b) = bank {
        fit.banks.insert(i, b);
    }
}

fn toggle_modification(bank: &mut WeaponBank, bit: u8) {
    let flag = 1 << bit;
    let enable = bank.modifications & flag == 0;
    bank.modifications &= if matches!(bit, 1 | 2) { !6 } else { !flag };
    if enable {
        bank.modifications |= flag;
    }
}
fn group(w: &Weapon) -> usize {
    match w.kind {
        WeaponKind::Beam => 0,
        WeaponKind::Missile | WeaponKind::Torpedo => 1,
        WeaponKind::Bomb => 2,
        _ => 3,
    }
}
impl Designer {
    pub(super) fn show_station(&mut self, ctx: &Context, c: &ContentRegistry, e: &Empire, a: &Art) {
        let Some(mut station) = self.station.take() else {
            return;
        };
        let weapon = matches!(station, Station::Weapon { .. });
        let height = if weapon { 390. } else { 270. };
        let response = Modal::new("design station".into())
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let size = vec2(
                    screen.width().min(screen.height() * 2.25) * 0.985,
                    screen.height() * height / 480.,
                );
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = Panel::new(r, vec2(636., height));
                let start = if weapon { 28 } else { 68 };
                let footer = if weapon { 193. } else { 37. };
                for (part, y, h) in [
                    (0, 0., 54.),
                    (1, 54., height - 54. - footer),
                    (2, height - footer, footer),
                ] {
                    picture(
                        ui,
                        &a.station_panels[&(start + part)],
                        p.area(0., y, 636., h),
                    );
                }
                let title = match station {
                    Station::Weapon { .. } => "Select weapon",
                    Station::Special(_) => "Select special system",
                    Station::Computer => "Select computer",
                    Station::Shield => "Select shield",
                    Station::Hull => "Select hull",
                };
                if !matches!(station, Station::Weapon { .. } | Station::Special(_)) {
                    let header = p.area(48., 10., 540., 28.);
                    ui.painter().rect_filled(header, 1., INK);
                    label(ui, a, header, title, r.height(), Color32::WHITE);
                }
                let list = p.area(24., 57., 586., if weapon { 138. } else { 165. });
                let mut rows = ui.new_child(UiBuilder::new().max_rect(list));
                let mut chosen = false;
                let mut help = "";
                ScrollArea::vertical().id_salt(title).show(&mut rows, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    match &mut station {
                        Station::Weapon { bank, index } => {
                            if station_row(ui, a, p, "No weapon", "", bank.is_none(), true)
                                .activated()
                            {
                                *bank = None;
                                replace_bank(&mut self.fit, *index, None);
                                chosen = true;
                            }
                            for w in c.equipment.weapons.iter().filter(|w| {
                                w.access == EquipmentAccess::Player
                                    && e.known_techs.contains(&w.id)
                                    && self.filters[group(w)]
                            }) {
                                let selected = bank.as_ref().is_some_and(|b| b.weapon == w.id);
                                let mut bare = self.fit.clone();
                                replace_bank(&mut bare, *index, None);
                                let base = e.fit_quote(c, &bare);
                                let mut candidate = bare;
                                candidate.banks.push(if selected {
                                    bank.clone().unwrap()
                                } else {
                                    WeaponBank::standard(w, 1)
                                });
                                let after = e.fit_quote(c, &candidate);
                                let detail = base.ok().zip(after.as_ref().ok()).map_or_else(
                                    String::new,
                                    |(old, new)| {
                                        format!(
                                            "Damage {} · {} PP · {} space",
                                            damage(
                                                w,
                                                if selected {
                                                    bank.as_ref().unwrap().modifications
                                                } else {
                                                    0
                                                }
                                            ),
                                            new.price - old.price,
                                            new.used - old.used
                                        )
                                    },
                                );
                                let fits = after.is_ok_and(|q| q.free_space() >= 0);
                                if station_row(
                                    ui,
                                    a,
                                    p,
                                    tech_name(c, &w.id),
                                    &detail,
                                    selected,
                                    fits || selected,
                                )
                                .activated()
                                {
                                    if selected && fits {
                                        replace_bank(&mut self.fit, *index, bank.clone());
                                        chosen = true;
                                    } else if !selected {
                                        *bank = Some(WeaponBank::standard(w, 1));
                                    }
                                }
                            }
                        }
                        Station::Special(i) => {
                            let mut bare = self.fit.clone();
                            let existing =
                                (*i < bare.specials.len()).then(|| bare.specials.remove(*i));
                            if station_row(ui, a, p, "No special", "", existing.is_none(), true)
                                .activated()
                            {
                                self.fit = bare.clone();
                                chosen = true;
                            }
                            let base = e.fit_quote(c, &bare);
                            for dev in c.equipment.specials.iter().filter(|d| {
                                d.access == EquipmentAccess::Player && e.known_techs.contains(&d.id)
                            }) {
                                let mut next = bare.clone();
                                next.specials.insert(*i, dev.id.clone());
                                let quote = e.fit_quote(c, &next);
                                let details = match (&base, &quote) {
                                    (Ok(b), Ok(q)) => format!(
                                        "{} space · {} PP · {} free",
                                        q.used - b.used,
                                        q.price - b.price,
                                        q.free_space()
                                    ),
                                    (_, Err(err)) => err.to_string(),
                                    _ => String::new(),
                                };
                                let hit = station_row(
                                    ui,
                                    a,
                                    p,
                                    tech_name(c, &dev.id),
                                    &details,
                                    existing.as_ref() == Some(&dev.id),
                                    quote.as_ref().is_ok_and(|q| q.free_space() >= 0),
                                );
                                let body = description(a, c, &dev.id);
                                if hit.contains_pointer()
                                    || hit.has_focus()
                                    || (help.is_empty() && existing.as_ref() == Some(&dev.id))
                                {
                                    help = body;
                                }
                                if hit.on_hover_text(body).activated() {
                                    self.fit = next;
                                    chosen = true;
                                }
                            }
                        }
                        Station::Computer | Station::Shield => {
                            let shield = matches!(station, Station::Shield);
                            let tiers = if shield {
                                &c.equipment.shields
                            } else {
                                &c.equipment.computers
                            };
                            for id in std::iter::once(None).chain(
                                tiers
                                    .iter()
                                    .filter(|x| x.tech == "none" || e.known_techs.contains(&x.tech))
                                    .map(|x| Some(x.tech.clone())),
                            ) {
                                let mut next = self.fit.clone();
                                let part = if shield {
                                    &mut next.shield
                                } else {
                                    &mut next.computer
                                };
                                let selected = *part == id;
                                part.clone_from(&id);
                                let quote = e.fit_quote(c, &next);
                                let details =
                                    quote.as_ref().map_or_else(ToString::to_string, |q| {
                                        format!("{} PP · {} space free", q.price, q.free_space())
                                    });
                                if station_row(
                                    ui,
                                    a,
                                    p,
                                    id.as_deref().map_or("Best available", |k| tech_name(c, k)),
                                    &details,
                                    selected,
                                    quote.as_ref().is_ok_and(|q| q.free_space() >= 0),
                                )
                                .activated()
                                {
                                    self.fit = next;
                                    chosen = true;
                                }
                            }
                        }
                        Station::Hull => {
                            for h in &c.equipment.classes {
                                if station_row(
                                    ui,
                                    a,
                                    p,
                                    &c.hulls()[&h.id].name,
                                    &format!("{} space", h.space),
                                    self.fit.hull == h.id,
                                    true,
                                )
                                .activated()
                                {
                                    self.fit.hull.clone_from(&h.id);
                                    self.fit.picture_variant = 0;
                                    chosen = true;
                                }
                            }
                        }
                    }
                });
                if let Station::Weapon { index, bank } = &mut station {
                    let bottom = height - 193.;
                    for (i, x) in [102., 204., 326., 429.].into_iter().enumerate() {
                        if field(
                            ui,
                            p,
                            [x, bottom + 10.],
                            &a.design_keys[&(22 + i)],
                            ["Beams", "Missiles and torpedoes", "Bombs", "Other weapons"][i],
                            self.filters[i],
                            true,
                        )
                        .activated()
                        {
                            self.filters[i] = !self.filters[i];
                        }
                    }
                    picture(
                        ui,
                        &a.station_panels[&32],
                        p.area(29., bottom + 70., 185., 101.),
                    );
                    picture(
                        ui,
                        &a.station_panels[&48],
                        p.area(224., bottom + 70., 297., 102.),
                    );
                    let selected_weapon = bank.as_ref().and_then(|b| {
                        c.equipment
                            .weapons
                            .iter()
                            .find(|w| w.id == b.weapon && self.filters[group(w)])
                    });
                    let visible = bank.is_none() || selected_weapon.is_some();
                    if let (Some(b), Some(w)) = (bank.as_mut(), selected_weapon) {
                        let arcs = [
                            FiringArc::Forward,
                            FiringArc::ForwardExtended,
                            FiringArc::AftExtended,
                            FiringArc::Aft,
                            FiringArc::All,
                        ];
                        if let Some(arc) = arcs.iter().position(|&arc| arc == b.arc) {
                            picture(
                                ui,
                                &a.station_panels[&(33 + arc)],
                                p.area(33., bottom + 73., 83., 89.),
                            );
                        } else {
                            text(
                                ui,
                                a,
                                p.area(35., bottom + 104., 79., 18.),
                                arc_label(b.arc),
                                AMBER,
                            );
                        }
                        if w.kind == WeaponKind::Beam {
                            for (i, arc) in arcs.iter().enumerate() {
                                if field(
                                    ui,
                                    p,
                                    [119., bottom + 84. + 16. * i as f32],
                                    &a.design_keys[&(38 + i)],
                                    arc_label(*arc),
                                    b.arc == *arc,
                                    true,
                                )
                                .activated()
                                {
                                    b.arc = *arc;
                                }
                            }
                        } else if w.kind == WeaponKind::Missile {
                            for (i, n) in [2, 5, 10, 15, 20].into_iter().enumerate() {
                                let caption = format!("{n} shots");
                                if field(
                                    ui,
                                    p,
                                    [127., bottom + 88. + 15. * i as f32],
                                    &a.design_keys[&(43 + i)],
                                    &caption,
                                    n == b.ammunition,
                                    true,
                                )
                                .activated()
                                {
                                    b.ammunition = n;
                                }
                            }
                        }
                        let mask = e.modifier_mask(c, w);
                        if mask.count_ones() > 10 || mask & (1 << 15) != 0 {
                            let rect = p.area(231., bottom + 76., 282., 88.);
                            let mut list = ui.new_child(UiBuilder::new().max_rect(rect));
                            ScrollArea::vertical().id_salt("extended modifiers").show(
                                &mut list,
                                |ui| {
                                    for m in c
                                        .equipment
                                        .modifiers
                                        .iter()
                                        .filter(|m| mask & (1 << m.bit) != 0)
                                    {
                                        let mut selected = b.modifications & (1 << m.bit) != 0;
                                        if crate::management::switch(
                                            ui,
                                            a,
                                            MODS[usize::from(m.bit)],
                                            &mut selected,
                                        )
                                        .changed()
                                        {
                                            toggle_modification(b, m.bit);
                                        }
                                    }
                                },
                            );
                        } else {
                            for (i, m) in c
                                .equipment
                                .modifiers
                                .iter()
                                .filter(|m| mask & (1 << m.bit) != 0)
                                .enumerate()
                            {
                                let flag = 1 << m.bit;
                                let image = match (w.kind, m.bit) {
                                    (WeaponKind::Missile, 10) => 12,
                                    (WeaponKind::Missile, 13) => 11,
                                    (kind, 5) if kind != WeaponKind::Beam => 13,
                                    (kind, 8) if kind != WeaponKind::Beam => 14,
                                    (_, 1..=9) => usize::from(m.bit - 1),
                                    (_, 10) => 16,
                                    (_, 11) => 9,
                                    (_, 12) => 10,
                                    (_, 13) => 15,
                                    (_, 14) => 17,
                                    _ => continue,
                                };
                                let name = MODS[usize::from(m.bit)];
                                if field(
                                    ui,
                                    p,
                                    [
                                        233. + (i % 2) as f32 * 153.,
                                        bottom + 87. + (i / 2) as f32 * 17.,
                                    ],
                                    &a.design_keys[&(49 + image)],
                                    name,
                                    b.modifications & flag != 0,
                                    true,
                                )
                                .activated()
                                {
                                    toggle_modification(b, m.bit);
                                }
                            }
                        }
                        if mask == 0 {
                            text(
                                ui,
                                a,
                                p.area(234., bottom + 91., 250., 19.),
                                "No modifications available",
                                MUTED,
                            );
                        }
                    }
                    let mut next = self.fit.clone();
                    replace_bank(&mut next, *index, bank.clone());
                    let quote = e.fit_quote(c, &next);
                    let summary = if visible {
                        quote.as_ref().map_or_else(ToString::to_string, |q| {
                            format!("{} PP · {} space available", q.price, q.free_space())
                        })
                    } else {
                        "Select a visible weapon".to_owned()
                    };
                    label(
                        ui,
                        a,
                        p.area(40., bottom + 42., 540., 20.),
                        summary,
                        r.height(),
                        AMBER,
                    );
                    if field(
                        ui,
                        p,
                        [538., bottom + 139.],
                        &a.design_keys[&27],
                        "Accept weapon",
                        false,
                        visible && quote.as_ref().is_ok_and(|q| q.free_space() >= 0),
                    )
                    .activated()
                    {
                        self.fit = next;
                        chosen = true;
                    }
                }
                if !help.is_empty() {
                    let r = p.area(25., height - 60., 462., 36.);
                    let mut footer = ui.new_child(UiBuilder::new().max_rect(r));
                    footer.set_clip_rect(r);
                    footer.add(
                        Label::new(
                            RichText::new(help.split(['.', '\n']).next().unwrap_or(help))
                                .color(AMBER)
                                .size(r.height() * 0.38),
                        )
                        .wrap(),
                    );
                }
                let cancel = if weapon {
                    field(
                        ui,
                        p,
                        [537., height - 193. + 91.],
                        &a.design_keys[&26],
                        "Cancel weapon",
                        false,
                        true,
                    )
                } else {
                    field(
                        ui,
                        p,
                        [510., height - 49.],
                        &a.design_keys[&71],
                        "Cancel station",
                        false,
                        true,
                    )
                };
                chosen || cancel.activated()
            });
        if !response.inner && !response.should_close() {
            self.station = Some(station);
        }
    }
}
fn station_row(
    ui: &mut Ui,
    a: &Art,
    p: Panel,
    name: &str,
    details: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    let (r, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), p.area(0., 0., 0., 18.).height()),
        Sense::hover(),
    );
    let mut child = ui.new_child(UiBuilder::new().max_rect(r));
    if !enabled {
        child.disable();
    }
    let hit = plate(&mut child, r, name, name);
    if selected || hit.hovered() {
        ui.painter()
            .rect_filled(r, 0., Color32::from_rgb(40, 49, 60));
    }
    let cut = r.left() + r.width() * 0.42;
    let color = if !enabled {
        MUTED
    } else if selected {
        ACCENT
    } else {
        AMBER
    };
    text(
        ui,
        a,
        Rect::from_min_max(r.min, pos2(cut, r.bottom())),
        name,
        color,
    );
    text(
        ui,
        a,
        Rect::from_min_max(pos2(cut, r.top()), r.max),
        details,
        color,
    );
    hit
}
