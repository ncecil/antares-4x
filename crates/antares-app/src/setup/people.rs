use super::*;
use crate::art::{LIVERIES, Panel, PanelArt, fitted, picture, plate};
use crate::management::{PointerEnter, field, metal_action};

fn caption(ui: &Ui, a: &Art, r: Rect, text: &str, color: Color32) {
    a.fonts[1].paint(ui.painter(), r, text, r.height() * 0.84, color);
}

impl Setup {
    pub(super) fn people(
        &mut self,
        ctx: &Context,
        c: &ContentRegistry,
        a: &Art,
    ) -> Option<SetupAction> {
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = Panel::scene(ui);
                picture(ui, &a.panels[&PanelArt::SetupBase], p.rect);
                let page = self.page;
                match page {
                    Page::Race => self.templates(ui, p, c, a),
                    Page::Custom => self.editor(ui, p, c, a),
                    Page::Banner => {
                        if self.banners(ui, p, c, a) {
                            if self.founding.home.is_empty()
                                && let Some(name) = c.default_home_name(&c.races()[&self.race])
                            {
                                self.founding.home = name.to_owned();
                            }
                            self.page = Page::HomeName;
                        }
                    }
                    Page::Naming | Page::HomeName => {
                        let ruler = page == Page::Naming;
                        let panel = Panel::new(p.area(176., 164., 288., 151.), vec2(288., 151.));
                        picture(ui, &a.panels[&PanelArt::SystemName], panel.rect);
                        let title = panel.area(12., 9., 264., 30.);
                        a.fonts[2].paint(
                            ui.painter(),
                            title,
                            if ruler {
                                &a.ruler_prompt
                            } else {
                                &a.system_labels[257]
                            },
                            title.height() * 0.76,
                            Color32::WHITE,
                        );
                        let input = panel.area(28., 50., 232., 30.);
                        let field = ui.put(
                            input,
                            TextEdit::singleline(if ruler {
                                &mut self.founding.ruler
                            } else {
                                &mut self.founding.home
                            })
                            .id_salt(("founder name", ruler))
                            .text_color(Color32::WHITE)
                            .frame(false)
                            .font(FontId::proportional(input.height() * 0.65)),
                        );
                        if !ctx.wants_keyboard_input() {
                            field.request_focus();
                        }
                        let ok = panel.area(96., 103., 98., 28.);
                        if crate::console::face(ui, ok, ok, &a.name_key, "Accept name").activated()
                            || crate::endgame::fresh_key(ui, Key::Enter)
                        {
                            if ruler {
                                self.page = Page::Banner;
                            } else {
                                return Some(SetupAction::Start);
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    self.back();
                }
                if !self.error.is_empty() {
                    let r = p.area(99., 417., 445., 20.);
                    ui.painter().rect_filled(r, 2., Color32::BLACK);
                    caption(ui, a, r, &self.error, AMBER);
                }
                None
            })
            .inner
    }

    fn templates(&mut self, ui: &mut Ui, p: Panel, c: &ContentRegistry, a: &Art) {
        let mut races: Vec<_> = c.races().values().collect();
        races.sort_by_key(|r| r.original_index.unwrap_or(usize::MAX));
        let pages = races.len().div_ceil(13);
        let mut preview = c
            .races()
            .get(self.preview_race.as_deref().unwrap_or(&self.race))
            .unwrap_or(&c.races()[&self.race]);
        let mut choice = None;
        for (i, r) in races
            .iter()
            .skip(13 * self.template_page)
            .take(13)
            .enumerate()
        {
            let x = 351. + 126. * (i / 7) as f32;
            let y = 90. + 48. * (i % 7) as f32;
            let area = p.area(x, y, 123., 45.);
            let hit = if let Some(frames) = r.original_index.and_then(|j| a.race_buttons.get(j)) {
                picture(ui, &frames[0], area);
                let hit = plate(ui, area, ("race", &r.id), &r.name);
                if hit.hovered() || hit.has_focus() {
                    picture(ui, &frames[1], area);
                }
                hit
            } else {
                metal_action(ui, a, area, &r.name, true)
            };
            if hit.hovered() || hit.has_focus() {
                preview = r;
                self.preview_race = Some(r.id.clone());
            }
            if hit.activated() {
                choice = Some(*r);
            }
        }
        let r = p.area(485., 378., 123., 45.);
        picture(ui, &a.race_buttons[13][0], r);
        let custom = plate(ui, r, "arm custom", "Customize a race template");
        if self.custom_armed || custom.hovered() {
            picture(ui, &a.race_buttons[13][1], r);
        }
        if custom.activated() {
            self.custom_armed = !self.custom_armed;
        }
        let (kind, x, y) = if self.custom_armed {
            (PanelArt::TemplateHeading, 367., 48.)
        } else {
            (PanelArt::RaceHeading, 366., 52.)
        };
        let title = &a.panels[&kind];
        let size = title.size_vec2();
        picture(ui, title, p.area(x, y, size.x, size.y));
        let portrait = p.area(54., 63., 290., 253.);
        if let Some(t) = a.portrait(preview) {
            fitted(ui, t, portrait);
        }
        picture(
            ui,
            &a.panels[&PanelArt::PortraitFrame],
            p.area(48., 58., 300., 262.),
        );
        if !self.custom_armed {
            let mut traits = Vec::new();
            for (i, &level) in preview.trait_levels.iter().enumerate().skip(1) {
                if i < 10 && (1..=3).contains(&level) {
                    traits.push(format!(
                        "{} {}",
                        a.trait_names[i],
                        VALUES[i - 1][level as usize - 1]
                    ));
                } else if level == 1 {
                    traits.push(a.trait_names[i].clone());
                } else if i == 15 && level < 0 {
                    traits.push(a.trait_names[31].clone());
                }
            }
            let mut description = traits.join(", ");
            if !description.is_empty() {
                description.push_str(&a.trait_conjunction);
            }
            let government = usize::try_from(preview.trait_levels[0])
                .ok()
                .filter(|i| *i < 8)
                .unwrap_or(2);
            description.push_str(&a.officer_labels[636 + government]);
            let area = p.area(50., 391., 295., 86.);
            let h = 13. * p.rect.height() / 480.;
            if let Some(lines) = a.fonts[2].wrap(&description.replace('−', "-"), h, area.width())
            {
                for (i, line) in lines.iter().enumerate() {
                    let row = Rect::from_min_size(
                        area.min + vec2(0., h * i as f32),
                        vec2(area.width(), h),
                    );
                    a.fonts[2].paint_aligned(
                        ui.painter(),
                        row,
                        line,
                        h,
                        Color32::from_gray(187),
                        Align::Min,
                    );
                }
            }
        }
        if pages > 1
            && metal_action(
                ui,
                a,
                p.area(225., 439., 108., 21.),
                &format!("Races {}/{}", self.template_page + 1, pages),
                true,
            )
            .activated()
        {
            self.template_page = (self.template_page + 1) % pages;
        }
        custom.context_menu(|ui| {
            if ui
                .add_enabled(
                    Self::remembered_path().is_file(),
                    Button::new("Recall last custom race"),
                )
                .clicked()
            {
                if let Err(e) = self.recall(c) {
                    self.error = e;
                }
                ui.close_menu();
            }
        });
        if let Some(r) = choice {
            if self.race != r.id {
                self.founding = Founding {
                    age: self.founding.age,
                    initiative: self.founding.initiative,
                    ..Default::default()
                };
            }
            self.race.clone_from(&r.id);
            if self.founding.ruler.is_empty() {
                let choice = self
                    .seed
                    .trim()
                    .parse::<u64>()
                    .unwrap_or_else(|_| u64::from(getrandom::u32().unwrap_or(0)));
                let name = r
                    .original_index
                    .and_then(|i| a.ruler_names.get(i * 8 + (choice % 8) as usize));
                self.founding.ruler = name.unwrap_or(&r.name).clone();
            }
            self.founding.custom = self.custom_armed.then(|| RaceDraft::from_template(r));
            self.page = if self.custom_armed {
                Page::Custom
            } else {
                Page::Naming
            };
            self.error.clear();
        }
    }

    fn editor(&mut self, ui: &mut Ui, p: Panel, c: &ContentRegistry, a: &Art) {
        picture(ui, &a.panels[&PanelArt::CustomRace], p.rect);
        let draft = self
            .founding
            .custom
            .as_mut()
            .expect("editor owns a race draft");
        if let Some(t) = a.portrait(&c.races()[&self.race]) {
            fitted(ui, t, p.area(144., 1., 44., 44.));
        }
        caption(ui, a, p.area(187., 10., 88., 25.), "Species name", AMBER);
        ui.put(
            p.area(279., 10., 175., 26.),
            TextEdit::singleline(&mut draft.name),
        );
        if let Some(slot) = trait_grid(ui, p, c, a, |slot| {
            let mut after = draft.clone();
            let valid = after.edit(c, slot).is_ok();
            (draft.selected(slot), true, valid && after.remaining(c) >= 0)
        }) {
            self.error = draft
                .edit(c, slot)
                .err()
                .map_or(String::new(), |e| e.to_string());
        }
        let remaining = draft.remaining(c);
        caption(
            ui,
            a,
            p.area(269., 444., 38., 23.),
            &remaining.to_string(),
            if remaining < 0 {
                Color32::LIGHT_RED
            } else {
                ACCENT
            },
        );
        caption(
            ui,
            a,
            p.area(405., 444., 56., 23.),
            &format!("{}%", (100 + remaining * 10).max(0)),
            ACCENT,
        );
        if field(
            ui,
            p,
            [76., 448.],
            &a.custom_keys[1],
            "Clear traits",
            false,
            true,
        )
        .activated()
        {
            draft.clear();
            self.error.clear();
        }
        let validation = draft.validate(c);
        if let Err(e) = &validation {
            caption(ui, a, p.area(102., 418., 436., 20.), &e.to_string(), AMBER);
        }
        if field(
            ui,
            p,
            [506., 448.],
            &a.custom_keys[2],
            "Accept race",
            false,
            validation.is_ok(),
        )
        .activated()
        {
            self.page = Page::Naming;
            self.error.clear();
        }
    }

    fn banners(&mut self, ui: &mut Ui, p: Panel, c: &ContentRegistry, a: &Art) -> bool {
        let mut accepted = false;
        picture(
            ui,
            &a.panels[&PanelArt::Banner],
            p.area(55., 67., 534., 341.),
        );
        let race = &c.races()[&self.race];
        let selected = self.founding.banner.unwrap_or(race.color_rgb);
        for (i, color) in LIVERIES.iter().enumerate() {
            let area = p.area(
                96. + 124. * (i % 4) as f32,
                145. + 136. * (i / 4) as f32,
                84.,
                95.,
            );
            let label = [
                "Red", "Yellow", "Green", "White", "Blue", "Brown", "Purple", "Orange",
            ][i];
            if let Some(t) = race
                .original_index
                .and_then(|r| a.banner_faces.get(8 * r + i))
            {
                fitted(ui, t, area);
            } else {
                let [r, g, b] = *color;
                ui.painter()
                    .rect_filled(area, 4., Color32::from_rgb(r, g, b));
                if let Some(t) = a.portrait(race) {
                    fitted(ui, t, area.shrink(7.));
                }
            }
            let hit = plate(ui, area, ("banner", i), label).on_hover_text(label);
            if selected == *color {
                ui.painter()
                    .rect_stroke(area, 2., Stroke::new(3_f32, AMBER), StrokeKind::Outside);
            }
            if hit.activated() {
                self.founding.banner = Some(*color);
                accepted = true;
            }
        }
        let mut choices: Vec<_> = c
            .races()
            .values()
            .filter(|r| !LIVERIES.contains(&r.color_rgb))
            .collect();
        if choices.is_empty() {
            return accepted;
        }
        choices.sort_by_key(|r| &r.name);
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(p.area(120., 403., 396., 30.))
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.label("Empire color");
        ComboBox::from_id_salt("extra banner colors")
            .selected_text(
                choices
                    .iter()
                    .find(|r| r.color_rgb == selected)
                    .map_or("Banner color", |r| r.name.as_str()),
            )
            .show_ui(&mut row, |ui| {
                for r in choices {
                    if ui
                        .selectable_label(selected == r.color_rgb, &r.name)
                        .clicked()
                    {
                        self.founding.banner = Some(r.color_rgb);
                        accepted = true;
                    }
                }
            });
        accepted
    }
}

pub(crate) fn trait_grid(
    ui: &mut Ui,
    p: Panel,
    c: &ContentRegistry,
    a: &Art,
    state: impl Fn(usize) -> (bool, bool, bool),
) -> Option<usize> {
    let mut clicked = None;
    for group in 0..=10 {
        let (x, top, header) = if group == 10 {
            (422., 72., 41)
        } else {
            (
                if group < 5 { 60. } else { 234. },
                72. + 75. * (group % 5) as f32,
                group * 4,
            )
        };
        let heading = p.area(x - 2., top - 24., 163., 21.);
        a.fonts[2].paint_aligned(
            ui.painter(),
            heading,
            &a.trait_labels[header],
            heading.height() * 0.83,
            AMBER,
            Align::Min,
        );
        let count = match group {
            9 => 4,
            10 => 22,
            _ => 3,
        };
        for n in 0..count {
            let slot = if group == 10 { 31 + n } else { group * 3 + n };
            let label = &a.trait_labels[header + 1 + n];
            let y = top + n as f32 * if group == 10 { 16. } else { 13. };
            let area = p.area(x, y - 2., if group == 10 { 173. } else { 151. }, 13.);
            let cost = c.pick_cost(slot).unwrap_or_default();
            let (selected, enabled, affordable) = state(slot);
            let color = if selected {
                ACCENT
            } else if !enabled || !affordable {
                art::MUTED
            } else {
                Color32::WHITE
            };
            let mut child = ui.new_child(UiBuilder::new().max_rect(area));
            if !enabled {
                child.disable();
            }
            let hit = plate(&mut child, area, ("pick", slot), label);
            picture(
                ui,
                &a.custom_keys[if enabled || selected { 0 } else { 3 }][usize::from(selected)],
                p.area(x, y, 14., 9.),
            );
            a.fonts[1].paint_aligned(
                ui.painter(),
                p.area(x + 19., y - 2., if group == 10 { 134. } else { 112. }, 13.),
                label,
                area.height() * 0.94,
                color,
                Align::Min,
            );
            caption(
                ui,
                a,
                Rect::from_min_max(
                    pos2(area.right() - area.width() * 0.13, area.top()),
                    area.max,
                ),
                &format!("{cost:+}"),
                color,
            );
            let effect = if slot < 27 {
                pick_label(slot)
            } else {
                ABILITIES[slot - 27].1.to_string()
            };
            let hit = hit.on_hover_text(format!("{effect}. Pick cost {cost:+}."));
            if hit.activated() {
                clicked = Some(slot);
            }
        }
    }
    clicked
}
