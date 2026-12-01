use super::art::*;
use super::management::{PointerEnter, field, label, metal_action};
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;

mod stations;
const INK: Color32 = Color32::from_rgb(11, 15, 23);
const MODS: [&str; 16] = [
    "Standard",
    "Heavy mount",
    "Point defense",
    "Armor piercing",
    "Continuous",
    "No range dissipation",
    "Shield piercing",
    "Auto fire",
    "Enveloping",
    "MIRV",
    "ECCM",
    "Heavy armor",
    "Fast",
    "Emissions guidance",
    "Overloaded",
    "Modification 15",
];

enum Station {
    Weapon {
        index: usize,
        bank: Option<WeaponBank>,
    },
    Special(usize),
    Shield,
    Computer,
    Hull,
}
pub struct Designer {
    previous: Option<(DesignId, u32)>,
    fit: Blueprint,
    station: Option<Station>,
    physical: bool,
    filters: [bool; 4],
    pub accepted: bool,
}
pub fn tech_name<'a>(c: &'a ContentRegistry, id: &'a str) -> &'a str {
    c.techs()
        .get(id)
        .map_or(if id == "none" { "None" } else { id }, |t| t.name.as_str())
}
fn text(ui: &Ui, a: &Art, r: Rect, value: impl AsRef<str>, color: Color32) {
    a.text.body.paint_aligned(
        ui.painter(),
        r,
        value.as_ref(),
        r.height() * 0.89,
        color,
        Align::Min,
    );
}
pub(crate) fn description<'a>(a: &'a Art, c: &'a ContentRegistry, id: &str) -> &'a str {
    c.techs()
        .get(id)
        .and_then(|t| {
            t.description.as_deref().or_else(|| {
                t.application
                    .and_then(|n| a.help_topics.get(usize::from(n)).map(String::as_str))
            })
        })
        .unwrap_or("")
}
fn mods(bits: u16) -> String {
    let selected: Vec<_> = MODS
        .iter()
        .enumerate()
        .filter(|(n, _)| bits & (1 << n) != 0)
        .map(|(_, s)| *s)
        .collect();
    if selected.is_empty() {
        "No modifications".into()
    } else {
        selected.join(", ")
    }
}
pub fn arc_label(arc: FiringArc) -> &'static str {
    match arc {
        FiringArc::Forward => "Forward",
        FiringArc::ForwardExtended => "Fwd Ext",
        FiringArc::AftExtended => "Back Ext",
        FiringArc::Aft => "Back",
        FiringArc::All => "360°",
        FiringArc::Left => "Left",
        FiringArc::Right => "Right",
    }
}
pub fn bank_summary(c: &ContentRegistry, b: &WeaponBank) -> String {
    let mut parts = vec![
        format!("{} × {}", b.count, tech_name(c, &b.weapon)),
        arc_label(b.arc).to_owned(),
    ];
    if b.ammunition > 0 {
        parts.push(format!("{} shots", b.ammunition));
    }
    if b.modifications != 0 {
        parts.push(mods(b.modifications));
    }
    parts.join(" · ")
}
fn damage(w: &Weapon, flags: u16) -> String {
    let percent = if flags & (2 | 16384) != 0 {
        150
    } else if flags & 4 != 0 {
        50
    } else {
        100
    };
    let min = (w.min_damage * percent + if percent == 50 { 50 } else { 0 }) / 100;
    let max = (w.max_damage * percent / 100).max(min);
    if min == max {
        min.to_string()
    } else {
        format!("{min}–{max}")
    }
}
impl Designer {
    pub fn new(c: &ContentRegistry, e: &Empire, id: Option<DesignId>) -> Self {
        let entry = id.and_then(|id| e.library.get(&id));
        Self {
            previous: entry.map(|d| (d.current.id, d.current.revision)),
            fit: entry.map_or_else(
                || Blueprint::empty(&c.equipment.classes[0].id, "New design"),
                |d| d.current.fit.clone(),
            ),
            station: None,
            filters: [true; 4],
            physical: false,
            accepted: false,
        }
    }
    pub fn physical(fit: &Blueprint) -> Self {
        Self {
            previous: None,
            fit: fit.clone(),
            station: None,
            filters: [true; 4],
            physical: true,
            accepted: false,
        }
    }
    pub fn blueprint(&self) -> &Blueprint {
        &self.fit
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
        a.panel(ui, PanelArt::Designer, p.rect);
        let mut parent = ui.new_child(UiBuilder::new().max_rect(p.rect));
        if self.station.is_some() {
            parent.disable();
        }
        let ui = &mut parent;
        let manual = e.ship_rules == ShipRules::Tactical;
        let area = |x, y, w, h| p.area(x, y, w, h);
        let name = area(21., 15., 202., 27.);
        if manual && !self.physical {
            ui.put(
                name,
                TextEdit::singleline(&mut self.fit.name)
                    .frame(false)
                    .text_color(AMBER),
            );
        } else {
            text(ui, a, name, &self.fit.name, AMBER);
        }
        let hull = &c.hulls()[&self.fit.hull];
        let color = Art::livery(e.color_rgb);
        fitted(
            ui,
            a.ship_variant(hull, color, color, self.fit.picture_variant),
            area(41., 61., 50., 51.),
        );
        let variants = manual && hull.hull_class != "Doom Star";
        for (i, x) in [17., 94.].into_iter().enumerate() {
            if field(
                ui,
                p,
                [x, 82.],
                &a.design_keys[&(i + 1)],
                ["Previous hull picture", "Next hull picture"][i],
                false,
                variants,
            )
            .activated()
            {
                self.fit.picture_variant =
                    (self.fit.picture_variant % 8 + if i == 0 { 7 } else { 1 }) % 8;
            }
        }
        let manual_hull = manual && !self.physical;
        if c.equipment.classes.len() == 6
            && c.equipment
                .classes
                .iter()
                .zip([
                    "frigate",
                    "destroyer",
                    "cruiser",
                    "battleship",
                    "titan",
                    "doom_star",
                ])
                .all(|(h, k)| h.id == k)
        {
            for (i, h) in c.equipment.classes.iter().enumerate() {
                if field(
                    ui,
                    p,
                    [118., [54., 70., 85., 103., 118., 133.][i]],
                    &a.design_keys[&(6 + i)],
                    &c.hulls()[&h.id].name,
                    self.fit.hull == h.id,
                    manual_hull,
                )
                .activated()
                    && self.fit.hull != h.id
                {
                    self.fit.hull.clone_from(&h.id);
                    self.fit.picture_variant = 0;
                }
            }
        } else {
            ui.painter()
                .rect_filled(area(118., 54., 111., 96.), 0., INK);
            if metal_action(ui, a, area(119., 65., 109., 23.), &hull.name, manual_hull).activated()
            {
                self.station = Some(Station::Hull);
            }
        }
        let quote = e.fit_quote(c, &self.fit);
        if let Ok(q) = &quote {
            text(
                ui,
                a,
                area(22., 125., 85., 18.),
                format!("Space     {}", q.capacity),
                AMBER,
            );
            for (i, s) in [
                tech_name(c, &q.drive).to_owned(),
                format!("{} pc/turn · combat speed {}", q.warp, q.combat_speed),
                format!(
                    "Fuel range  {}",
                    match q.range {
                        FuelRange::Limited(n) => format!("{n} pc"),
                        FuelRange::Unlimited => "Unlimited".into(),
                    }
                ),
                tech_name(c, &q.armor).to_owned(),
                format!("Structure {} · Armor {}", q.structure, q.plating),
            ]
            .iter()
            .enumerate()
            {
                text(ui, a, area(237., 53. + i as f32 * 18., 186., 17.), s, AMBER);
            }
        }
        for (i, station) in [Station::Shield, Station::Computer].into_iter().enumerate() {
            let (caption, part) = if i == 0 {
                ("Shield", self.fit.shield.as_deref())
            } else {
                ("Computer", self.fit.computer.as_deref())
            };
            let resolved = quote
                .as_ref()
                .ok()
                .map(|q| if i == 0 { &q.shield } else { &q.computer });
            let card = area(436., 55. + i as f32 * 39., 184., 36.);
            let name = part
                .or(resolved.map(String::as_str))
                .map_or("Best available", |s| tech_name(c, s));
            let mut child = ui.new_child(UiBuilder::new().max_rect(card));
            if !manual {
                child.disable();
            }
            let hit = plate(&mut child, card, caption, caption)
                .hint(|| format!("Choose the ship’s {caption}. Current equipment: {name}."))
                .on_disabled_hover_text("Strategic combat selects this equipment automatically.");
            text(
                ui,
                a,
                Rect::from_min_size(card.min, vec2(card.width(), card.height() * 0.5)),
                format!("{caption} · {name}"),
                AMBER,
            );
            if let Ok(q) = &quote {
                text(
                    ui,
                    a,
                    Rect::from_min_max(card.left_center(), card.max),
                    if i == 0 {
                        format!("{} damage absorbed", q.absorption)
                    } else {
                        format!("Beam attack {:+}", q.attack)
                    },
                    MUTED,
                );
            }
            if hit.activated() {
                self.station = Some(station);
            }
        }
        if let Ok(q) = &quote {
            text(
                ui,
                a,
                area(436., 132., 183., 16.),
                format!("Defense {:+} · Evasion {}%", q.defense, q.missile_defense),
                AMBER,
            );
        }
        self.banks(ui, p, a, c, e, manual);
        self.systems(ui, p, a, c, manual);
        let quote = e.fit_quote(c, &self.fit);
        if let Ok(q) = &quote {
            text(
                ui,
                a,
                area(21., 445., 114., 19.),
                format!("Cost     {} PP", q.price),
                AMBER,
            );
            text(
                ui,
                a,
                area(162., 445., 188., 19.),
                format!("Space available    {}", q.free_space()),
                if q.free_space() >= 0 {
                    AMBER
                } else {
                    Color32::LIGHT_RED
                },
            );
        } else if let Err(err) = &quote {
            text(
                ui,
                a,
                area(22., 444., 330., 23.),
                err.to_string(),
                Color32::LIGHT_RED,
            );
        }
        let mut done;
        if manual {
            if field(
                ui,
                p,
                [374., 443.],
                &a.design_keys[&3],
                "Clear equipment",
                false,
                true,
            )
            .activated()
            {
                self.fit.banks.clear();
                self.fit.specials.clear();
            }
            done = field(
                ui,
                p,
                [461., 443.],
                &a.design_keys[&4],
                "Cancel design",
                false,
                true,
            )
            .activated();
            let valid = quote.as_ref().is_ok_and(|q| q.free_space() >= 0)
                && !self.fit.name.trim().is_empty();
            if field(
                ui,
                p,
                [547., 443.],
                &a.design_keys[&5],
                if self.physical {
                    "Use this refit"
                } else {
                    "Publish blueprint"
                },
                false,
                valid,
            )
            .disabled_hint(|| match &quote {
                Err(reason) => reason.to_string(),
                Ok(q) if q.free_space() < 0 => format!(
                    "Remove {} space worth of equipment to fit the hull.",
                    -q.free_space()
                ),
                _ => "Give the design a name first.".into(),
            })
            .activated()
                && let Ok(q) = quote
            {
                self.accepted = true;
                if !self.physical {
                    *cmd = Some(PlayerCommand::PublishDesign {
                        colony,
                        previous: self.previous,
                        fit: self.fit.clone(),
                        quoted: Box::new(q),
                    });
                }
                done = true;
            }
        } else {
            let footer = area(369., 438., 255., 33.);
            ui.painter().rect_filled(footer, 1., INK);
            label(
                ui,
                a,
                area(371., 442., 157., 24.),
                "Standard design · Read only",
                footer.height(),
                MUTED,
            );
            done = metal_action(ui, a, area(545., 442., 74., 24.), "Return", true).activated();
        }
        if self.station.is_some() {
            self.show_station(ui.ctx(), c, e, a);
        } else if !ui.ctx().wants_keyboard_input()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            done = true;
        }
        done
    }

    fn banks(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        a: &Art,
        c: &ContentRegistry,
        e: &Empire,
        manual: bool,
    ) {
        for (x, w, s) in [
            (76., 157., "Weapon type"),
            (237., 65., "Damage"),
            (307., 46., "Arc"),
            (355., 40., "Cost"),
            (399., 48., "Space"),
            (453., 162., "Modifications"),
        ] {
            text(ui, a, p.area(x, 151., w, 16.), s, AMBER);
        }
        let rect = p.area(15., 167., 611., 114.);
        let mut panel = ui.new_child(UiBuilder::new().max_rect(rect));
        ScrollArea::vertical()
            .id_salt("weapon banks")
            .show(&mut panel, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let height = p.area(0., 0., 0., 13.).height();
                for i in 0..(self.fit.banks.len() + usize::from(manual)).max(8) {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                    let rp = Panel::new(row, vec2(611., 13.));
                    let bank = self.fit.banks.get(i).cloned();
                    if let Some(b) = &bank {
                        for (j, x) in [4., 40.].into_iter().enumerate() {
                            let mut next = self.fit.clone();
                            next.banks[i].count = if j == 0 {
                                b.count.saturating_add(1)
                            } else {
                                b.count.saturating_sub(1)
                            };
                            let legal = manual
                                && next.banks[i].count != b.count
                                && next.banks[i].count > 0
                                && (j == 1
                                    || e.fit_quote(c, &next).is_ok_and(|q| q.free_space() >= 0));
                            let hit = ui
                                .push_id(i, |ui| {
                                    field(
                                        ui,
                                        rp,
                                        [x, 2.],
                                        &a.design_keys[&(13 + j)],
                                        ["Increase quantity", "Decrease quantity"][j],
                                        false,
                                        legal,
                                    )
                                })
                                .inner;
                            if hit.activated() {
                                self.fit = next;
                            }
                        }
                        label(
                            ui,
                            a,
                            rp.area(17., 0., 22., 13.),
                            b.count.to_string(),
                            height,
                            AMBER,
                        );
                        let mut without = self.fit.clone();
                        without.banks.remove(i);
                        let costs = e
                            .fit_quote(c, &self.fit)
                            .ok()
                            .zip(e.fit_quote(c, &without).ok())
                            .map(|(q, base)| {
                                (
                                    (q.price - base.price) / i32::from(self.fit.banks[i].count),
                                    (q.used - base.used) / i32::from(self.fit.banks[i].count),
                                )
                            });
                        let w = c.equipment.weapons.iter().find(|w| w.id == b.weapon);
                        for (x, width, value) in [
                            (61., 157., tech_name(c, &b.weapon).to_owned()),
                            (
                                222.,
                                65.,
                                w.map_or_else(String::new, |w| damage(w, b.modifications)),
                            ),
                            (292., 44., arc_label(b.arc).to_owned()),
                            (
                                341.,
                                40.,
                                costs.map_or_else(String::new, |v| v.0.to_string()),
                            ),
                            (
                                385.,
                                48.,
                                costs.map_or_else(String::new, |v| v.1.to_string()),
                            ),
                            (
                                438.,
                                156.,
                                format!(
                                    "{}{}",
                                    if b.ammunition > 0 {
                                        format!("{} shots · ", b.ammunition)
                                    } else {
                                        String::new()
                                    },
                                    mods(b.modifications)
                                ),
                            ),
                        ] {
                            text(ui, a, rp.area(x, 0., width, 13.), value, AMBER);
                        }
                    }
                    if manual {
                        let hitrect = if bank.is_some() {
                            rp.area(61., 0., 550., 13.)
                        } else {
                            row
                        };
                        let name = bank
                            .as_ref()
                            .map_or("Add weapon", |b| tech_name(c, &b.weapon));
                        let hit = plate(ui, hitrect, ("bank", i), name);
                        if bank.is_none() && (hit.hovered() || hit.has_focus()) {
                            text(ui, a, rp.area(61., 0., 231., 13.), name, MUTED);
                        }
                        if hit.activated() {
                            self.station = Some(Station::Weapon {
                                index: i.min(self.fit.banks.len()),
                                bank,
                            });
                        }
                    }
                }
            });
    }
    fn systems(&mut self, ui: &mut Ui, p: Panel, a: &Art, c: &ContentRegistry, manual: bool) {
        text(ui, a, p.area(24., 302., 210., 16.), "Special system", AMBER);
        text(ui, a, p.area(274., 302., 334., 16.), "Description", AMBER);
        let rect = p.area(21., 319., 601., 109.);
        let mut panel = ui.new_child(UiBuilder::new().max_rect(rect));
        ScrollArea::vertical()
            .id_salt("special systems")
            .show(&mut panel, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                for i in 0..(self.fit.specials.len() + usize::from(manual)).max(8) {
                    let (row, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), p.area(0., 0., 0., 13.).height()),
                        Sense::hover(),
                    );
                    let rp = Panel::new(row, vec2(601., 13.));
                    let item = self.fit.specials.get(i);
                    let name = item.map_or("Add special system", |id| tech_name(c, id));
                    let hit = manual.then(|| plate(ui, row, ("device", i), name));
                    if item.is_some() || hit.as_ref().is_some_and(|r| r.hovered() || r.has_focus())
                    {
                        text(
                            ui,
                            a,
                            rp.area(3., 0., 232., 13.),
                            name,
                            if item.is_some() { AMBER } else { MUTED },
                        );
                    }
                    if let Some(id) = item {
                        let body = description(a, c, id);
                        text(
                            ui,
                            a,
                            rp.area(253., 0., 340., 13.),
                            body.split(['.', '\n']).next().unwrap_or(""),
                            AMBER,
                        );
                        if let Some(hit) = &hit {
                            hit.clone().on_hover_text(body);
                        }
                    }
                    if hit.is_some_and(|hit| hit.activated()) {
                        self.station = Some(Station::Special(i.min(self.fit.specials.len())));
                    }
                }
            });
    }
}
