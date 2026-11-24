use super::art::*;
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeMap;

pub fn show(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    art: &Art,
    command: &mut Option<PlayerCommand>,
    evolution: &mut Option<Vec<TraitChoice>>,
) -> bool {
    let empire = &g.empires()[&g.player_empire()];
    let race = empire.race(c);
    if let Some(choices) = evolution {
        if evolution_editor(ctx, c, empire, choices, command) {
            *evolution = None;
        }
        return true;
    }
    let disciplines = [
        "Construction",
        "Power",
        "Chemistry",
        "Sociology",
        "Computers",
        "Biology",
        "Physics",
        "Force Fields",
    ];
    let rate = g
        .empire_summary(c, empire.id)
        .map_or(0, |s| s.research_per_turn);
    let mut groups = BTreeMap::new();
    for tech in c.techs().values().filter(|t| empire.can_research(c, t)) {
        let field = c.research_field(&tech.id);
        let heading = field.map_or(tech.field.as_str(), |f| f.name.as_str());
        let discipline = field.map_or("", |f| f.discipline.as_str());
        groups
            .entry((
                disciplines
                    .iter()
                    .position(|d| *d == discipline)
                    .unwrap_or(usize::MAX),
                discipline,
                heading,
                empire.research_cost(c, tech),
                field.map(|f| f.id.as_str()),
            ))
            .or_insert_with(Vec::new)
            .push(tech);
    }
    let response = Modal::new("research".into())
        .frame(Frame::window(&ctx.style()).inner_margin(16))
        .show(ctx, |ui| {
            ui.set_width(790.0_f32.min(ctx.screen_rect().width() - 48.));
            let mut close = false;
            ui.horizontal(|ui| {
                ui.heading("Research");
                ui.label(format!(
                    "{} RP stored · {rate} RP/turn",
                    empire.research_progress
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button("Close").clicked()
                });
            });
            ui.label(if race.creative {
                "Creative · Discover every eligible application in the chosen field."
            } else if race.uncreative {
                "Uncreative · Each field offers a predetermined application."
            } else {
                "Choose an application. Foundational fields grant every eligible application."
            });
            if empire.can_evolve() && ui.button("Evolutionary Mutation · Choose traits").clicked()
            {
                *evolution = Some(Vec::new());
            }
            ui.separator();
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.66)
                .show(ui, |ui| {
                    let mut fields = groups.into_iter().peekable();
                    while fields.peek().is_some() {
                        ui.columns(2, |columns| {
                            for ui in columns {
                                let Some(((index, discipline, field, cost, _), choices)) =
                                    fields.next()
                                else {
                                    break;
                                };
                                if let Some(header) = art.research_headers.get(index) {
                                    ui.image((header.id(), header.size_vec2() * 1.5))
                                        .on_hover_text(discipline);
                                } else {
                                    ui.strong(discipline);
                                }
                                ui.heading(field);
                                let chance =
                                    breakthrough_chance(cost, empire.research_progress, rate);
                                let forecast = if chance > 0 {
                                    format!("{chance}% chance next turn")
                                } else if let Some(t) =
                                    first_research_chance_in(cost, empire.research_progress, rate)
                                {
                                    format!("first chance in {t} turns")
                                } else {
                                    "awaiting research output".into()
                                };
                                ui.small(format!("{cost} RP · {forecast}"));
                                if !race.creative
                                    && choices
                                        .first()
                                        .and_then(|t| c.research_field(&t.id))
                                        .is_some_and(|f| f.starting)
                                {
                                    ui.colored_label(
                                        ACCENT,
                                        "All eligible applications granted together",
                                    );
                                }
                                for tech in choices {
                                    let active = empire.active_research.as_ref() == Some(&tech.id);
                                    let label = c
                                        .research_field(&tech.id)
                                        .filter(|f| f.kind == FieldKind::Repeatable)
                                        .map(|f| {
                                            format!(
                                                "{} · Level {}",
                                                tech.name,
                                                empire
                                                    .hyper_levels
                                                    .get(&f.id)
                                                    .copied()
                                                    .unwrap_or(0)
                                                    + 1
                                            )
                                        })
                                        .unwrap_or_else(|| tech.name.clone());
                                    let (rect, choice) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 22.),
                                        Sense::click(),
                                    );
                                    if active || choice.hovered() || choice.has_focus() {
                                        ui.painter().rect_filled(
                                            rect,
                                            2.,
                                            Color32::from_rgb(39, 62, 69),
                                        );
                                    }
                                    art.fonts[2].paint(
                                        ui.painter(),
                                        rect,
                                        &label,
                                        16.,
                                        if active { ACCENT } else { Color32::WHITE },
                                    );
                                    choice.widget_info(|| {
                                        WidgetInfo::labeled(WidgetType::Button, true, &label)
                                    });
                                    if choice.clicked() {
                                        *command = Some(PlayerCommand::SelectResearch {
                                            tech_id: tech.id.clone(),
                                        });
                                        close = true;
                                    }
                                    let mut effects = tech
                                        .effects
                                        .unlocks
                                        .iter()
                                        .filter_map(|id| c.buildings().get(id))
                                        .map(|b| format!("Unlocks {}", b.name))
                                        .collect::<Vec<_>>();
                                    if tech.effects.unlimited_fuel {
                                        effects.push("Unlimited fuel range".into());
                                    }
                                    if tech.effects.fuel_range_bonus > 0. {
                                        effects.push(format!(
                                            "{} pc fuel cells",
                                            4.0 + tech.effects.fuel_range_bonus
                                        ));
                                    }
                                    if tech.effects.fleet_speed_bonus > 0. {
                                        effects.push(format!(
                                            "{} pc/turn drive",
                                            2.0 + tech.effects.fleet_speed_bonus
                                        ));
                                    }
                                    if !effects.is_empty() {
                                        ui.colored_label(MUTED, effects.join(" · "));
                                    }
                                }
                            }
                        });
                        ui.separator();
                    }
                    ui.collapsing("Future fields", |ui| {
                        let mut fields: Vec<_> = c
                            .fields()
                            .values()
                            .filter(|f| {
                                f.kind != FieldKind::External
                                    && empire.research_fields.as_ref().is_some_and(|done| {
                                        !done.contains(&f.id)
                                            && f.previous
                                                .as_ref()
                                                .is_some_and(|p| !done.contains(p))
                                    })
                            })
                            .collect();
                        fields.sort_by_key(|f| (&f.discipline, f.cost, f.original));
                        for field in fields {
                            ui.label(format!(
                                "{} · {} · {} RP",
                                field.discipline, field.name, field.cost
                            ));
                        }
                    });
                    ui.collapsing(
                        format!("Known applications ({})", empire.known_techs.len()),
                        |ui| {
                            for key in &empire.known_techs {
                                if let Some(tech) = c.techs().get(key) {
                                    ui.colored_label(ACCENT, &tech.name);
                                }
                            }
                        },
                    );
                });
            close
        });
    !response.inner && !response.should_close()
}

fn evolution_editor(
    ctx: &Context,
    c: &ContentRegistry,
    e: &Empire,
    choices: &mut Vec<TraitChoice>,
    command: &mut Option<PlayerCommand>,
) -> bool {
    let Ok(mut draft) = EvolutionDraft::begin(e, c) else {
        return true;
    };
    for &choice in choices.iter() {
        if draft.edit(c, choice).is_err() {
            return true;
        }
    }
    let modal = Modal::new("evolution".into()).show(ctx, |ui| {
        ui.set_width(540.0_f32.min(ctx.screen_rect().width() - 48.));
        ui.heading("Evolutionary Mutation");
        ui.label(format!("{} · {} picks remaining", e.name, draft.picks));
        let mut edit = None;
        ScrollArea::vertical()
            .max_height(ctx.screen_rect().height() * 0.63)
            .show(ui, |ui| {
                for (i, (group, labels)) in [
                    ("Growth", ["−50%", "+50%", "+100%"]),
                    ("Food per farmer", ["−0.5", "+1", "+2"]),
                    ("Industry per worker", ["−1", "+1", "+2"]),
                    ("Research per scientist", ["−1", "+1", "+2"]),
                    ("Income per resident", ["−0.5", "+0.5", "+1"]),
                    ("Ship defense", ["−20", "+25", "+50"]),
                    ("Ship attack", ["−20", "+20", "+50"]),
                    ("Ground combat", ["−10", "+10", "+20"]),
                    ("Spying", ["−10", "+10", "+20"]),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.horizontal(|ui| {
                        ui.label(group);
                        for (n, label) in labels.into_iter().enumerate() {
                            let choice = TraitChoice::Rating {
                                group: i as u8,
                                level: n as u8 + 1,
                            };
                            if ui
                                .add_enabled(
                                    draft.permitted(c, choice),
                                    Button::new(label).selected(draft.ratings[i] == n as u8 + 1),
                                )
                                .clicked()
                            {
                                edit = Some(choice);
                            }
                        }
                    });
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in [
                        "Low gravity",
                        "High gravity",
                        "Aquatic",
                        "Subterranean",
                        "Large homeworld",
                        "Rich homeworld",
                        "Poor homeworld",
                        "Artifact homeworld",
                        "Cybernetic",
                        "Lithovore",
                        "Repulsive",
                        "Charismatic",
                        "Uncreative",
                        "Creative",
                        "Tolerant",
                        "Traders",
                        "Telepathic",
                        "Lucky",
                        "Omniscient",
                        "Stealthy ships",
                        "Trans-Dimensional",
                        "Warlord",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let choice = TraitChoice::Toggle(i as u8);
                        if ui
                            .add_enabled(
                                draft.permitted(c, choice),
                                Button::new(label).selected(draft.toggles[i]),
                            )
                            .clicked()
                        {
                            edit = Some(choice);
                        }
                    }
                });
            });
        if let Some(choice) = edit {
            match draft.edit(c, choice) {
                Ok(()) => choices.push(choice),
                Err(err) => {
                    ui.colored_label(AMBER, err.to_string());
                }
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                return true;
            }
            if ui
                .add_enabled(!choices.is_empty(), Button::new("Undo"))
                .clicked()
            {
                choices.pop();
            }
            if ui
                .add_enabled(draft.picks >= 0, Button::new("Accept traits"))
                .clicked()
            {
                *command = Some(PlayerCommand::Evolve {
                    choices: choices.clone(),
                });
                return true;
            }
            false
        })
        .inner
    });
    modal.inner || modal.should_close()
}
