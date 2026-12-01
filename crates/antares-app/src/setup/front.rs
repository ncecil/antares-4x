use super::*;
use crate::art::{Panel, PanelArt, picture, plate};
use crate::management::{PointerEnter, field};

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
        title_shortcut: Option<Key>,
    ) -> Option<SetupAction> {
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                a.backdrop(ui.painter(), ui.max_rect(), Vec2::ZERO);
                let p = Panel::scene(ui);
                if self.page == Page::Title {
                    a.panel(ui, PanelArt::Title, p.rect);
                    let elapsed = ui.input(|i| i.time);
                    let clip = p.area(66., 179., 289., 244.);
                    let painter = ui.painter().with_clip_rect(clip);
                    let distance = (elapsed as f32 * 16.) % (244. + a.credits.len() as f32 * 14.);
                    for (i, (role, name)) in a.credits.iter().enumerate() {
                        let y = 422. - distance + 14. * i as f32;
                        if !(165. ..423.).contains(&y) {
                            continue;
                        }
                        let shade = ((y - 165.).min(423. - y) / 14.).clamp(0., 1.);
                        let ink = Color32::from_rgb(
                            (216. * shade) as u8,
                            (145. * shade) as u8,
                            (61. * shade) as u8,
                        );
                        for (x, width, text) in [(66., 140., role), (210., 145., name)] {
                            let line = p.area(x, y, width, 14.);
                            a.text.body.paint_aligned(
                                &painter,
                                line,
                                text,
                                line.height() * 0.82,
                                ink,
                                Align::Min,
                            );
                        }
                        if !role.is_empty() && !name.is_empty() {
                            let area = p.area(66., y, 140., 14.);
                            let start = area.left()
                                + a.text.body.width(ui.painter(), role, area.height() * 0.82)
                                + 4. * p.rect.height() / 480.;
                            if start < area.right() {
                                let dots = Rect::from_min_max(pos2(start, area.top()), area.max);
                                a.text.body.paint_aligned(
                                    &painter.with_clip_rect(dots.intersect(clip)),
                                    Rect::from_min_size(
                                        dots.min,
                                        vec2(clip.width(), dots.height()),
                                    ),
                                    "........................................................",
                                    area.height() * 0.82,
                                    ink,
                                    Align::Min,
                                );
                            }
                        }
                    }
                    ctx.request_repaint_after(Duration::from_millis(60));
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
                        crate::chrome::keys::response(ui.painter(), area, &hit, name, false);
                        let hit = match i {
                            0 => hit.on_disabled_hover_text(
                                "Start a campaign to create a game to continue.",
                            ),
                            1 => hit.on_disabled_hover_text(
                                "No saved campaigns are available to load.",
                            ),
                            3 => hit.on_disabled_hover_text(
                                "Multiplayer is unavailable in this version.",
                            ),
                            _ => hit,
                        };
                        if enabled
                            && (hit.activated()
                                || title_shortcut == Some(key)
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
                    let background = ui.interact(
                        p.area(0., 320., 640., 160.),
                        ui.id().with("title utilities"),
                        Sense::click(),
                    );
                    background.context_menu(|ui| {
                        for (label, choice) in [
                            ("Intro", SetupAction::Intro),
                            ("Packs", SetupAction::Packs),
                            ("Audio", SetupAction::Audio),
                        ] {
                            if crate::management::action_key(ui, a, label, true).clicked() {
                                action = Some(choice);
                                ui.close_menu();
                            }
                        }
                    });
                    if ctx.memory(|m| m.top_modal_layer().is_none()) {
                        for (key, choice) in [
                            (Key::I, SetupAction::Intro),
                            (Key::P, SetupAction::Packs),
                            (Key::A, SetupAction::Audio),
                        ] {
                            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                                action = Some(choice);
                            }
                        }
                    }
                    if let Some(failure) = failed {
                        let rect = p.area(43., 238., 330., 148.);
                        ui.painter()
                            .rect_filled(rect, 4., Color32::from_rgb(19, 25, 31));
                        let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink(7.)));
                        let (_, head) = child.allocate_space(vec2(child.available_width(), 22.));
                        a.text.body.paint(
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
                a.panel(ui, PanelArt::SetupBase, p.rect);
                let p = Panel::new(p.area(15., 5., 640., 480.), vec2(640., 480.));
                a.panel(ui, PanelArt::GalaxySetup, p.rect);
                let sizes = {
                    let mut values: Vec<_> = c.sizes().values().collect();
                    values
                        .sort_by_key(|s| s.classic_layout.map_or(s.star_count, |layout| layout[0]));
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
                        a.text.body.paint_plain(
                            ui.painter(),
                            icon,
                            &label,
                            icon.height() * 0.31,
                            AMBER,
                            Align::Center,
                        );
                    }
                    let caption = p.area(
                        105. + 156. * (i % 3) as f32,
                        if i < 3 { 206. } else { 351. },
                        100.,
                        18.,
                    );
                    a.text.body.paint(
                        ui.painter(),
                        caption,
                        &label,
                        caption.height() * 0.7,
                        Color32::from_rgb(71, 177, 67),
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
                                self.empires = self.empires.min(next.max_empires);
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
                let setup_title = p.area(84., 23., 468., 48.);
                let more = ui
                    .interact(setup_title, ui.id().with("advanced setup"), Sense::click())
                    .on_hover_text("Advanced setup (F2)");
                if more.clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2)) {
                    self.advanced ^= true;
                }
                if self.advanced {
                    let modal =
                        Modal::new("advanced setup".into())
                            .frame(Frame::NONE)
                            .show(ctx, |ui| {
                                let r = p.rect.height() / 480.;
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(288., 151.) * r, Sense::hover());
                                let p = Panel::new(rect, vec2(288., 151.));
                                a.panel(ui, PanelArt::SystemName, rect);
                                let title = p.area(14., 9., 260., 25.);
                                crate::lettering::header(
                                    ui.painter(),
                                    title,
                                    "Galaxy seed",
                                    title.height() * 0.8,
                                );
                                ui.put(
                                    p.area(28., 48., 232., 25.),
                                    TextEdit::singleline(&mut self.seed)
                                        .hint_text("Random")
                                        .font(FontId::proportional(15. * r)),
                                );
                                let rect = p.area(42., 78., 204., 21.);
                                if crate::management::metal_action(
                                    ui,
                                    a,
                                    rect,
                                    if self.founding.initiative {
                                        "Ship initiative: On"
                                    } else {
                                        "Ship initiative: Off"
                                    },
                                    tactical,
                                )
                                .clicked()
                                {
                                    self.founding.initiative ^= true;
                                }
                                let ok = p.area(96., 103., 98., 28.);
                                crate::console::face(ui, ok, ok, &a.name_key, "Accept").clicked()
                            });
                    if modal.inner || modal.should_close() {
                        self.advanced = false;
                    }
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
