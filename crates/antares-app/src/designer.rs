use super::art::*;
use antares_sim::*;
use eframe::egui::*;

enum Picker {
    Weapon,
    Special,
}
pub struct Designer {
    previous: Option<(DesignId, u32)>,
    fit: Blueprint,
    picker: Option<Picker>,
}
pub fn tech_name<'a>(c: &'a ContentRegistry, id: &'a str) -> &'a str {
    c.techs()
        .get(id)
        .map_or(if id == "none" { "None" } else { id }, |t| t.name.as_str())
}
impl Designer {
    pub fn new(c: &ContentRegistry, e: &Empire, id: Option<DesignId>) -> Self {
        let entry = id.and_then(|id| e.library.get(&id));
        let fit = entry.map_or_else(
            || Blueprint::empty(&c.equipment.classes[0].id, "New design"),
            |e| e.current.fit.clone(),
        );
        Self {
            previous: entry.map(|e| (e.current.id, e.current.revision)),
            fit,
            picker: None,
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        c: &ContentRegistry,
        e: &Empire,
        a: &Art,
        colony: ColonyId,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let p = Panel::scene(ui);
        picture(ui, &a.panels[&PanelArt::Designer], p.rect);
        let area = |x, y, w, h| p.area(x, y, w, h);
        let quote = e.fit_quote(c, &self.fit);
        let manual = e.ship_rules == ShipRules::Tactical;
        let mut done = false;
        let mut remove = None;
        let mut forget = None;
        ui.scope_builder(UiBuilder::new().max_rect(area(23., 15., 198., 29.)), |ui| {
            ui.add_enabled(
                manual,
                TextEdit::singleline(&mut self.fit.name).desired_width(ui.available_width()),
            );
        });
        if let Some(h) = c.hulls().get(&self.fit.hull) {
            fitted(ui, a.ship(h), area(25., 55., 78., 64.));
        }
        ui.painter().rect_filled(
            area(120., 54., 106., 94.),
            0.,
            Color32::from_rgb(12, 16, 27),
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(area(121., 55., 103., 83.)),
            |ui| {
                ui.label("Hull class");
                ComboBox::from_id_salt("hull class")
                    .selected_text(&c.hulls()[&self.fit.hull].name)
                    .show_ui(ui, |ui| {
                        for h in &c.equipment.classes {
                            if manual {
                                ui.selectable_value(
                                    &mut self.fit.hull,
                                    h.id.clone(),
                                    &c.hulls()[&h.id].name,
                                );
                            }
                        }
                    });
            },
        );
        if let Ok(q) = &quote {
            ui.scope_builder(
                UiBuilder::new().max_rect(area(237., 54., 178., 94.)),
                |ui| {
                    ui.colored_label(AMBER, tech_name(c, &q.drive));
                    ui.label(format!(
                        "{} pc/turn · Combat speed {}",
                        q.warp, q.combat_speed
                    ));
                    ui.colored_label(AMBER, tech_name(c, &q.armor));
                    ui.label(format!("Structure {}   Armor {}", q.structure, q.plating));
                    ui.label(format!(
                        "Fuel range  {}",
                        match q.range {
                            FuelRange::Unlimited => "Unlimited".into(),
                            FuelRange::Limited(n) => format!("{n} pc"),
                        }
                    ));
                },
            );
        }
        ui.scope_builder(
            UiBuilder::new().max_rect(area(436., 52., 183., 96.)),
            |ui| {
                for (label, selection, rows) in [
                    ("Shield", &mut self.fit.shield, &c.equipment.shields),
                    ("Computer", &mut self.fit.computer, &c.equipment.computers),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        ui.add_enabled_ui(manual, |ui| {
                            ComboBox::from_id_salt(label)
                                .selected_text(
                                    selection
                                        .as_ref()
                                        .map_or("Best available", |k| tech_name(c, k)),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(selection, None, "Best available");
                                    for tier in rows.iter().filter(|x| {
                                        x.tech == "none" || e.known_techs.contains(&x.tech)
                                    }) {
                                        ui.selectable_value(
                                            selection,
                                            Some(tier.tech.clone()),
                                            tech_name(c, &tier.tech),
                                        );
                                    }
                                });
                        });
                    });
                }
                if let Ok(q) = &quote {
                    ui.label(format!(
                        "Beam attack {:+}   Defense {:+}",
                        q.attack, q.defense
                    ));
                    ui.label(format!("Missile evasion {}%", q.missile_defense));
                }
            },
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(area(20., 167., 600., 108.)),
            |ui| {
                ScrollArea::vertical().id_salt("banks").show(ui, |ui| {
                    for (i, b) in self.fit.banks.iter_mut().enumerate() {
                        let Some(w) = c.equipment.weapons.iter().find(|w| w.id == b.weapon) else {
                            continue;
                        };
                        ui.push_id(i, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(tech_name(c, &w.id));
                                ui.add_enabled(
                                    manual,
                                    DragValue::new(&mut b.count)
                                        .range(1..=u16::MAX)
                                        .prefix("× "),
                                );
                                ui.label(format!("Damage {}", w.damage));
                                ui.add_enabled_ui(manual, |ui| {
                                    if matches!(w.kind, WeaponKind::Beam | WeaponKind::Missile) {
                                        ComboBox::from_id_salt("arc")
                                            .selected_text(format!("{:?}", b.arc))
                                            .show_ui(ui, |ui| {
                                                for arc in [
                                                    FiringArc::Forward,
                                                    FiringArc::Aft,
                                                    FiringArc::Left,
                                                    FiringArc::Right,
                                                    FiringArc::All,
                                                ] {
                                                    ui.selectable_value(
                                                        &mut b.arc,
                                                        arc,
                                                        format!("{arc:?}"),
                                                    );
                                                }
                                            });
                                    }
                                    if w.kind == WeaponKind::Missile {
                                        ComboBox::from_id_salt("rack")
                                            .selected_text(format!("{} shots", b.ammunition))
                                            .show_ui(ui, |ui| {
                                                for n in [2, 5, 10, 15, 20] {
                                                    ui.selectable_value(
                                                        &mut b.ammunition,
                                                        n,
                                                        n.to_string(),
                                                    );
                                                }
                                            });
                                    }
                                    ui.menu_button("Modifications", |ui| {
                                        let mask = e.modifier_mask(c, w);
                                        let names = [
                                            "",
                                            "Heavy mount",
                                            "Point defense",
                                            "Armor piercing",
                                            "Auto fire",
                                            "Continuous",
                                            "Enveloping",
                                            "No range dissipation",
                                            "Shield piercing",
                                            "ECCM",
                                            "Fast",
                                            "Heavy armor",
                                            "MIRV",
                                            "Emissions guidance",
                                            "Overloaded",
                                        ];
                                        if mask == 0 {
                                            ui.label("No modifications available");
                                        }
                                        for m in &c.equipment.modifiers {
                                            let flag = 1 << m.bit;
                                            if mask & flag == 0 {
                                                continue;
                                            }
                                            let mut selected = b.modifications & flag != 0;
                                            if ui
                                                .checkbox(
                                                    &mut selected,
                                                    names
                                                        .get(m.bit as usize)
                                                        .copied()
                                                        .unwrap_or("Modification"),
                                                )
                                                .changed()
                                            {
                                                if selected {
                                                    if m.bit == 1 || m.bit == 2 {
                                                        b.modifications &= !6;
                                                    }
                                                    b.modifications |= flag;
                                                } else {
                                                    b.modifications &= !flag;
                                                }
                                            }
                                        }
                                    });
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            })
                        });
                    }
                    if manual && ui.button("Add weapon bank").clicked() {
                        self.picker = Some(Picker::Weapon);
                    }
                });
            },
        );
        if let Some(i) = remove {
            self.fit.banks.remove(i);
        }
        ui.scope_builder(
            UiBuilder::new().max_rect(area(23., 318., 590., 102.)),
            |ui| {
                ScrollArea::vertical().id_salt("systems").show(ui, |ui| {
                    for (i, k) in self.fit.specials.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(tech_name(c, k));
                            if manual && ui.small_button("Remove").clicked() {
                                forget = Some(i);
                            }
                        });
                    }
                    if manual && ui.button("Add special system").clicked() {
                        self.picker = Some(Picker::Special);
                    }
                });
            },
        );
        if let Some(i) = forget {
            self.fit.specials.remove(i);
        }
        let quote = e.fit_quote(c, &self.fit);
        match &quote {
            Ok(q) => {
                p.text(
                    ui,
                    area(28., 443., 112., 21.),
                    format!("{} PP", q.price),
                    15.,
                    AMBER,
                );
                p.text(
                    ui,
                    area(165., 443., 178., 21.),
                    format!("{} space free", q.free_space()),
                    14.,
                    if q.free_space() < 0 {
                        Color32::LIGHT_RED
                    } else {
                        AMBER
                    },
                );
            }
            Err(err) => {
                p.text(
                    ui,
                    area(23., 442., 346., 26.),
                    err.to_string(),
                    12.,
                    Color32::LIGHT_RED,
                );
            }
        }
        if manual
            && ui
                .put(area(377., 441., 60., 27.), Button::new("Clear"))
                .clicked()
        {
            self.fit.banks.clear();
            self.fit.specials.clear();
        }
        if ui
            .put(
                area(465., 441., 60., 27.),
                Button::new(if manual { "Cancel" } else { "Return" }),
            )
            .clicked()
        {
            done = true;
        }
        if manual
            && let Ok(q) = quote
            && q.free_space() >= 0
            && !self.fit.name.trim().is_empty()
            && ui
                .put(area(548., 441., 69., 27.), Button::new("Publish"))
                .clicked()
        {
            *cmd = Some(PlayerCommand::PublishDesign {
                colony,
                previous: self.previous,
                fit: self.fit.clone(),
                quoted: Box::new(q),
            });
            done = true;
        }
        if let Some(picker) = &self.picker {
            let weapons = matches!(picker, Picker::Weapon);
            let mut chosen = None;
            let mut close = false;
            let modal = Modal::new("equipment selection".into()).show(ui.ctx(), |ui| {
                ui.set_width(420.);
                ui.heading(if weapons {
                    "Weapon banks"
                } else {
                    "Special systems"
                });
                ScrollArea::vertical()
                    .max_height(ui.ctx().screen_rect().height() * 0.48)
                    .show(ui, |ui| {
                        let items: Vec<_> = if weapons {
                            c.equipment
                                .weapons
                                .iter()
                                .filter(|w| {
                                    w.access == EquipmentAccess::Player
                                        && e.known_techs.contains(&w.id)
                                })
                                .map(|w| (&w.id, Some(w)))
                                .collect()
                        } else {
                            c.equipment
                                .specials
                                .iter()
                                .filter(|s| {
                                    s.access == EquipmentAccess::Player
                                        && e.known_techs.contains(&s.id)
                                        && !self.fit.specials.contains(&s.id)
                                })
                                .map(|s| (&s.id, None))
                                .collect()
                        };
                        for (id, w) in items {
                            let mut candidate = self.fit.clone();
                            if let Some(w) = w {
                                candidate.banks.push(WeaponBank::standard(w, 1));
                            } else {
                                candidate.specials.push(id.clone());
                            }
                            match e.fit_quote(c, &candidate) {
                                Ok(q) => {
                                    if ui
                                        .button(format!(
                                            "{}   ·   {} PP   ·   {} space free",
                                            tech_name(c, id),
                                            q.price,
                                            q.free_space()
                                        ))
                                        .clicked()
                                    {
                                        chosen = Some(candidate);
                                    }
                                }
                                Err(err) => {
                                    ui.add_enabled(false, Button::new(tech_name(c, id)))
                                        .on_disabled_hover_text(err.to_string());
                                }
                            }
                        }
                    });
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
            if let Some(f) = chosen {
                self.fit = f;
                close = true;
            }
            if close || modal.should_close() {
                self.picker = None;
            }
        }
        done
    }
}
