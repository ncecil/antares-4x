use super::*;
use crate::art::{Panel, PanelArt, picture, plate};
use crate::management::{PointerEnter, field, metal_action};

impl Setup {
    pub(crate) fn enter_galaxy(&mut self) {
        self.page = Page::Galaxy;
    }

    pub(super) fn front(
        &mut self,
        ctx: &Context,
        c: &ContentRegistry,
        a: &Art,
        active: bool,
        failed: Option<&LoadFailure>,
    ) -> Option<SetupAction> {
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                a.backdrop(ui.painter(), ui.max_rect(), Vec2::ZERO);
                let p = Panel::scene(ui);
                if self.page == Page::Title {
                    picture(ui, &a.panels[&PanelArt::Title], p.rect);
                    let elapsed = ui.input(|i| i.time);
                    let first = (elapsed / 1.8) as usize % a.credits.len();
                    for row in 0..8 {
                        let (role, person) = &a.credits[(first + row) % a.credits.len()];
                        for (x, width, text, align) in [
                            (40., 132., role, Align::Max),
                            (180., 172., person, Align::Min),
                        ] {
                            let area = p.area(x, 235. + 19. * row as f32, width, 18.);
                            a.fonts[1].paint_aligned(
                                ui.painter(),
                                area,
                                text,
                                area.height() * 0.84,
                                AMBER,
                                align,
                            );
                        }
                    }
                    ctx.request_repaint_after(Duration::from_secs(1));
                    let mut action = None;
                    let resume = active || audio::profile_dir().join("continue.json").is_file();
                    for (i, (y, name, key, enabled)) in [
                        (172., "Continue", Key::C, resume),
                        (195., "Load Game", Key::L, crate::slots::can_load()),
                        (217., "New Game", Key::N, true),
                        (240., "Multiplayer", Key::M, false),
                        (262., "Hall of Fame", Key::H, true),
                        (285., "Quit Game", Key::Q, true),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let area = p.area(415., y, 153., a.title_faces[i * 3].size_vec2().y);
                        let mut row = ui.new_child(UiBuilder::new().max_rect(area));
                        if !enabled {
                            row.disable();
                        }
                        let hit = plate(&mut row, area, name, name);
                        let face = if !enabled {
                            2
                        } else {
                            usize::from(hit.hovered() || hit.has_focus())
                        };
                        picture(ui, &a.title_faces[i * 3 + face], area);
                        if enabled
                            && (hit.activated()
                                || (ui.ctx().memory(|m| m.top_modal_layer().is_none())
                                    && ui.input_mut(|v| v.consume_key(Modifiers::NONE, key))))
                        {
                            match i {
                                0 => action = Some(SetupAction::Resume),
                                1 => action = Some(SetupAction::Load),
                                2 => {
                                    *self = Setup::new(c);
                                    self.enter_galaxy();
                                }
                                4 => action = Some(SetupAction::Hall),
                                5 => ctx.send_viewport_cmd(ViewportCommand::Close),
                                _ => {}
                            }
                        }
                    }
                    for (x, label, choice) in [
                        (62., "Intro", SetupAction::Intro),
                        (148., "Packs", SetupAction::Packs),
                        (234., "Audio", SetupAction::Audio),
                    ] {
                        if metal_action(ui, a, p.area(x, 408., 80., 24.), label, true).activated() {
                            action = Some(choice);
                        }
                    }
                    if let Some(failure) = failed {
                        let rect = p.area(43., 238., 330., 148.);
                        ui.painter()
                            .rect_filled(rect, 4., Color32::from_rgb(19, 25, 31));
                        let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink(7.)));
                        let (_, head) = child.allocate_space(vec2(child.available_width(), 22.));
                        a.fonts[1].paint(
                            child.painter(),
                            head,
                            "Could not open campaign",
                            head.height(),
                            AMBER,
                        );
                        child
                            .add(Label::new(failure.path.display().to_string()).truncate())
                            .on_hover_text(failure.path.display().to_string());
                        ScrollArea::vertical()
                            .max_height(rect.height() * 0.40)
                            .show(&mut child, |ui| ui.colored_label(AMBER, &failure.message));
                        child.horizontal(|ui| {
                            if failure.mismatch
                                && crate::management::action_key(ui, a, "Change packs", true)
                                    .clicked()
                            {
                                action = Some(SetupAction::RepairPacks);
                            }
                            if crate::management::action_key(ui, a, "Retry save", true).clicked() {
                                action = Some(SetupAction::RetryLoad);
                            }
                        });
                    }
                    return action;
                }
                picture(ui, &a.panels[&PanelArt::SetupBase], p.rect);
                let p = Panel::new(p.area(15., 5., 640., 480.), vec2(640., 480.));
                picture(ui, &a.panels[&PanelArt::GalaxySetup], p.rect);
                let sizes = {
                    let mut values: Vec<_> = c.sizes().values().collect();
                    values.sort_by_key(|s| s.star_count);
                    values
                };
                let size_index = sizes.iter().position(|s| s.id == self.size).unwrap_or(0);
                let ages = [
                    GalaxyAge::Young,
                    GalaxyAge::Average,
                    GalaxyAge::Old,
                    GalaxyAge::Legacy,
                ];
                let levels = [
                    Difficulty::Tutor,
                    Difficulty::Easy,
                    Difficulty::Average,
                    Difficulty::Hard,
                    Difficulty::Impossible,
                ];
                let tech = [
                    Civilization::PreWarp,
                    Civilization::Average,
                    Civilization::Advanced,
                ];
                let age = ages
                    .iter()
                    .position(|v| *v == self.founding.age)
                    .unwrap_or(1);
                for (i, (name, label, entry)) in [
                    (
                        "Difficulty",
                        format!("{:?}", self.difficulty),
                        Some(4 + self.difficulty as usize),
                    ),
                    (
                        "Galaxy size",
                        title_case(&self.size),
                        ["small", "medium", "large", "huge"]
                            .iter()
                            .position(|id| *id == self.size)
                            .map(|v| v + 9),
                    ),
                    (
                        "Galaxy age",
                        format!("{:?}", self.founding.age),
                        (age < 3).then_some(1 + age),
                    ),
                    (
                        "Players",
                        format!("{} players", self.empires),
                        (2..=8)
                            .contains(&self.empires)
                            .then(|| 13 + self.empires - 2),
                    ),
                    (
                        "Tech level",
                        format!("{:?}", self.civilization),
                        Some(20 + self.civilization as usize),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 121. + 155. * (i % 3) as f32;
                    let y = 119. + 140. * (i / 3) as f32;
                    let icon = p.area(x, y, 65., 65.);
                    if let Some(entry) = entry {
                        picture(ui, &a.setup_icons[entry - 1], icon);
                    } else {
                        p.text(ui, icon, &label, 17., AMBER);
                    }
                    let caption = p.area(x - 21., y + 85., 108., 24.);
                    a.fonts[1].paint(
                        ui.painter(),
                        caption,
                        &label,
                        caption.height() * 0.7,
                        ACCENT,
                    );
                    let hit = plate(ui, icon.union(caption), name, name).on_hover_text(format!(
                        "{name}: {label}. Click to advance, right-click to go back."
                    ));
                    if hit.activated() || hit.secondary_clicked() {
                        let step = |current: usize, count: usize| {
                            if hit.secondary_clicked() {
                                (current + count - 1) % count
                            } else {
                                (current + 1) % count
                            }
                        };
                        match i {
                            0 => {
                                self.difficulty =
                                    levels[step(self.difficulty as usize, levels.len())]
                            }
                            1 => {
                                let next = sizes[step(size_index, sizes.len())];
                                self.size.clone_from(&next.id);
                                self.empires = next.default_empires;
                            }
                            2 => self.founding.age = ages[step(age, ages.len())],
                            3 => {
                                self.empires =
                                    1 + step(self.empires - 1, c.sizes()[&self.size].max_empires)
                            }
                            _ => {
                                self.civilization =
                                    tech[step(self.civilization as usize, tech.len())]
                            }
                        }
                    }
                }
                let tactical = self.ship_rules == ShipRules::Tactical;
                for (i, (y, label, on)) in [
                    (259., "Tactical combat", tactical),
                    (295., "Random events", self.options.random_events),
                    (330., "Antaran attacks", self.options.antaran_attacks),
                ]
                .into_iter()
                .enumerate()
                {
                    if field(ui, p, [380., y], &a.setup_keys[i], label, on, true).activated() {
                        match i {
                            0 => {
                                self.ship_rules = if tactical {
                                    ShipRules::Strategic
                                } else {
                                    ShipRules::Tactical
                                }
                            }
                            1 => self.options.random_events ^= true,
                            _ => self.options.antaran_attacks ^= true,
                        }
                    }
                }
                let extra = p.area(99., 423., 438., 35.);
                ui.painter()
                    .rect_filled(extra, 2., Color32::from_rgb(21, 29, 34));
                let seed = p.area(104., 428., 46., 24.);
                a.fonts[1].paint(ui.painter(), seed, "Seed", seed.height() * 0.78, AMBER);
                ui.put(
                    p.area(155., 428., 153., 24.),
                    TextEdit::singleline(&mut self.seed).hint_text("Random"),
                );
                let toggle = p.area(321., 428., 207., 24.);
                let mut row = ui.new_child(UiBuilder::new().max_rect(toggle));
                if !tactical {
                    row.disable();
                }
                let hit = plate(&mut row, toggle, "initiative", "Ship initiative");
                picture(
                    &row,
                    &a.session_keys[0][usize::from(self.founding.initiative && tactical)],
                    p.area(327., 433., 24., 14.),
                );
                let text = p.area(357., 429., 166., 22.);
                a.fonts[1].paint(
                    ui.painter(),
                    text,
                    "Ship initiative",
                    text.height() * 0.76,
                    if tactical { Color32::WHITE } else { art::MUTED },
                );
                if hit.clicked() {
                    self.founding.initiative ^= true;
                }
                if field(
                    ui,
                    p,
                    [418., 387.],
                    &a.setup_keys[4],
                    "Accept galaxy",
                    false,
                    true,
                )
                .activated()
                {
                    self.page = Page::Race;
                }
                if field(ui, p, [100., 386.], &a.setup_keys[3], "Cancel", false, true).activated()
                    || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                {
                    self.page = Page::Title;
                    if active {
                        return Some(SetupAction::Resume);
                    }
                }
                None
            })
            .inner
    }
}
