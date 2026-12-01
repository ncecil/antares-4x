pub(crate) mod help;

use super::art::*;
use super::management::{PointerEnter, field, label, metal_action, page_modal};
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;
use std::collections::BTreeMap;

const DISCIPLINES: [&str; 8] = [
    "Construction",
    "Power",
    "Chemistry",
    "Sociology",
    "Computers",
    "Biology",
    "Physics",
    "Force Fields",
];

#[derive(Default)]
pub struct Selector {
    pub mandatory: bool,
    page: usize,
    category: Option<(Option<String>, usize, bool)>,
    help: Option<String>,
    evolution: Option<Vec<TraitChoice>>,
}

fn line(ui: &Ui, a: &Art, rect: Rect, text: &str, color: Color32) {
    a.text.body.paint_plain(
        ui.painter(),
        rect,
        text,
        rect.height() * 0.92,
        color,
        Align::Min,
    );
}

fn app_name(c: &ContentRegistry, e: &Empire, t: &Tech) -> String {
    if let Some(f) = c
        .research_field(&t.id)
        .filter(|f| f.kind == FieldKind::Repeatable)
    {
        format!(
            "{} {}",
            t.name,
            e.hyper_levels.get(&f.id).copied().unwrap_or(0) + 1
        )
    } else {
        t.name.clone()
    }
}

/// The mandatory choice owns the room even during the selector's initial layout pass.
pub fn scientist_room(ctx: &Context, g: &GameState, c: &ContentRegistry, a: &Art) {
    let race = g.empires()[&g.player_empire()].race(c);
    CentralPanel::default()
        .frame(Frame::NONE.fill(Color32::BLACK))
        .show(ctx, |ui| {
            let p = Panel::scene(ui);
            if let Some(img) = a.mod_portraits.get(&race.id) {
                fitted(ui, img, p.area(0., 40., 161., 400.));
            } else if let Some(img) = race.original_index.and_then(|i| a.scientists.get(i)) {
                picture(ui, img, p.rect);
            }
        });
}

impl Selector {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut super::audio::Audio,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let e = &g.empires()[&g.player_empire()];
        let race = e.race(c);

        let mut groups = BTreeMap::new();
        for t in c.techs().values().filter(|t| e.can_research(c, t)) {
            let f = c.research_field(&t.id);
            groups
                .entry((
                    f.map_or(t.field.as_str(), |f| f.discipline.as_str()),
                    f.map_or(t.field.as_str(), |f| f.id.as_str()),
                ))
                .or_insert_with(Vec::new)
                .push(t);
        }
        let mut cells = vec![None; 8];
        for ((discipline, _), mut techs) in groups {
            let idx = DISCIPLINES.iter().position(|&d| d == discipline);
            let f = c.research_field(&techs[0].id);
            techs.sort_by_key(|t| {
                f.and_then(|f| f.members.iter().position(|k| k == &t.id))
                    .unwrap_or(usize::MAX)
            });
            for chunk in techs.chunks(4) {
                let cell = Some((discipline, f, chunk.to_vec()));
                if let Some(i) = idx.filter(|&i| cells[i].is_none()) {
                    cells[i] = cell;
                } else {
                    cells.push(cell);
                }
            }
        }
        let mut close = false;
        if self.mandatory && e.can_evolve() && self.evolution.is_none() {
            self.evolution = Some(Vec::new());
        }
        let child = self.help.is_some() || self.category.is_some();
        let mut page = page_modal("research selector");
        if self.mandatory {
            page = page.backdrop_color(Color32::TRANSPARENT);
        }
        page.frame(Frame::NONE).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(ctx.screen_rect().size(), Sense::hover());
            let p = Panel::scene_rect(if self.mandatory {
                rect
            } else {
                rect.shrink(8.)
            });
            if let Some(choices) = &mut self.evolution {
                if evolution_editor(ui, p, c, e, a, choices, self.mandatory, cmd) {
                    self.evolution = None;
                    close = self.mandatory
                        && (e.active_research.is_some() || cells.iter().all(Option::is_none));
                }
                return;
            }
            let origin = if self.mandatory { 161. } else { 80. };
            let base = if self.mandatory { 0 } else { 14 };
            a.panel(
                ui,
                if self.mandatory {
                    PanelArt::ResearchMandatory
                } else {
                    PanelArt::ResearchManual
                },
                p.area(origin, 0., 472., 480.),
            );
            // TECHSEL includes the resting stock buttons in its background.
            // On pack overflow pages only the actual offers have targets.
            if self.page > 0 {
                for i in 0..8 {
                    let x = origin + 21. + 227. * (i % 2) as f32;
                    let y = [30., 135., 240., 347.][i / 2] + f32::from(i == 1);
                    ui.painter().rect_filled(
                        p.area(x - 1., y - 1., 112., 17.),
                        0.,
                        Color32::from_rgb(6, 10, 9),
                    );
                }
            }
            let mut parent = ui.new_child(UiBuilder::new().max_rect(rect));
            if child {
                parent.disable();
            }
            let parent = &mut parent;
            for (i, cell) in cells.iter().skip(self.page * 8).take(8).enumerate() {
                let x = origin + 15. + (i % 2) as f32 * 227.;
                let y = [30., 135., 240., 347.][i / 2] + f32::from(i == 1);
                let discipline = cell.as_ref().map_or(DISCIPLINES[i], |c| c.0);
                let stock = DISCIPLINES.iter().position(|&d| d == discipline);
                let browse = format!("Browse the {discipline} research tree.");
                let hit = if let Some(n) = stock {
                    super::management::field_response(
                        parent,
                        p,
                        [x + 6., y],
                        &a.research_keys[&(base + 1 + n)],
                        discipline,
                        false,
                        true,
                    )
                } else {
                    metal_action(parent, a, p.area(x + 6., y, 118., 15.), discipline, true)
                };
                if hit.on_hover_text(browse).activated() {
                    if cell.is_some() {
                        audio.cue(40);
                    }
                    self.category = Some((Some(discipline.to_owned()), 0, i % 2 == 0));
                }
                let Some((_, f, techs)) = cell else { continue };
                let cost = e.research_cost(c, techs[0]);
                let current = techs
                    .iter()
                    .any(|t| e.active_research.as_ref() == Some(&t.id));
                let ink = &a.text.research[usize::from(self.mandatory)];
                let group_ink = &ink[if current { 2 } else { 0 }];
                let cost_rect = p.area(x + 122., y - 1., 94., 17.);
                parent.interact(cost_rect, parent.id().with(("research cost", &techs[0].id)), Sense::hover())
                    .hint(|| format!("Project cost {cost} research points. {} points already accumulated. A breakthrough becomes possible after research exceeds the cost.", e.research_progress));
                group_ink.body.paint_ink(
                    ui.painter(),
                    cost_rect,
                    &format!(
                        "{} RP",
                        if self.mandatory {
                            cost
                        } else {
                            (cost - e.research_progress).max(0)
                        }
                    ),
                    cost_rect.height() * 0.92,
                    None,
                    Align::Max,
                );
                let title_rect = p.area(x, y + 17., 218., 19.);
                group_ink.title.paint_ink(
                    ui.painter(),
                    title_rect,
                    f.map_or(&techs[0].field, |f| &f.name),
                    title_rect.height() * 0.92,
                    None,
                    Align::Min,
                );
                let together = race.creative || f.is_some_and(|f| f.starting);
                for (n, t) in techs.iter().enumerate() {
                    let r = p.area(x, y + 37. + 15. * n as f32, 218., 15.);
                    let name = app_name(c, e, t);
                    let hit = plate(parent, r, ("application", &t.id), &name).on_hover_ui(|ui| {
                        let action = if e.active_research.as_ref() == Some(&t.id) {
                            "Current project."
                        } else if e.active_research.is_some() {
                            "Click to switch and keep accumulated RP."
                        } else {
                            "Click to research."
                        };
                        let choice = if together && f.is_some() && techs.len() > 1 {
                            " Grants all eligible applications in this field."
                        } else if techs.len() > 1 {
                            " Choose one application in this field."
                        } else { "" };
                        help::card(ui, &format!("{name} · {} RP", e.research_cost(c, t)),
                            &help::description(c, &a.help_topics, t),
                            &format!("{action}{choice} Right-click for details."));
                    });
                    if hit.hovered() || hit.has_focus() {
                        ui.painter().rect_stroke(
                            r,
                            0.,
                            Stroke::new(0.7_f32, Color32::from_rgb(100, 153, 65)),
                            StrokeKind::Inside,
                        );
                        let range = if together { 0..techs.len() } else { n..n + 1 };
                        for j in range {
                            line(
                                ui,
                                a,
                                p.area(x, y + 37. + 15. * j as f32, 9., 15.),
                                ">",
                                AMBER,
                            );
                        }
                    }
                    let app_ink = &ink[if hit.hovered() || hit.has_focus() {
                        1
                    } else if current && (together || e.active_research.as_ref() == Some(&t.id)) {
                        2
                    } else {
                        0
                    }];
                    let app_rect = p.area(x + 10., y + 37. + 15. * n as f32, 207., 15.);
                    app_ink.body.paint_ink(
                        ui.painter(),
                        app_rect,
                        &name,
                        app_rect.height() * 0.92,
                        None,
                        Align::Min,
                    );
                    if hit.secondary_clicked()
                        || (hit.has_focus() && ui.input(|i| i.key_pressed(Key::F1)))
                    {
                        self.help = Some(t.id.clone());
                    } else if hit.activated() {
                        *cmd = Some(PlayerCommand::SelectResearch {
                            tech_id: t.id.clone(),
                        });
                        close = true;
                    }
                }
            }
            let pages = cells.len().div_ceil(8);
            if pages > 1
                && metal_action(
                    parent,
                    a,
                    p.area(origin + 96., 452., 83., 19.),
                    &format!("Page {}/{}", self.page + 1, pages),
                    true,
                )
                .activated()
            {
                self.page = (self.page + 1) % pages;
            }
            if !self.mandatory
                && super::management::field_response(
                    parent,
                    p,
                    [269., 452.],
                    &a.research_keys[&27],
                    "Cancel research",
                    false,
                    true,
                )
                .on_hover_text("Close the selector and keep the current research project.")
                .activated()
            {
                audio.cue(40);
                close = true;
            }
            if e.can_evolve()
                && metal_action(
                    parent,
                    a,
                    p.area(origin + 300., 452., 152., 19.),
                    "Evolutionary Mutation",
                    true,
                )
                .activated()
            {
                self.evolution = Some(Vec::new());
            }
            if !self.mandatory
                && !child
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                close = true;
            }
            if let Some((name, page, right)) = &mut self.category {
                let x = origin + if *right { 205. } else { 6. };
                let mut browser = ui.new_child(UiBuilder::new().max_rect(p.rect));
                if self.help.is_some() {
                    browser.disable();
                }
                if category(
                    &mut browser,
                    p,
                    a,
                    c,
                    e,
                    name.as_deref(),
                    page,
                    x,
                    base,
                    &mut self.help,
                ) {
                    self.category = None;
                }
            }
        });
        if let Some(t) = self.help.as_ref().and_then(|id| c.techs().get(id)) {
            let body = help::description(c, &a.help_topics, t);
            let text = format!("{body}\n\nResearch Cost: {} RP", e.research_cost(c, t));
            if crate::management::notice(ctx, a, "research help", &app_name(c, e, t), &text) {
                self.help = None;
            }
        }
        !close
    }
}

#[allow(clippy::too_many_arguments)]
fn category(
    ui: &mut Ui,
    p: Panel,
    a: &Art,
    c: &ContentRegistry,
    e: &Empire,
    name: Option<&str>,
    page: &mut usize,
    x: f32,
    base: usize,
    help: &mut Option<String>,
) -> bool {
    let mut rows = Vec::new();
    let mut fields: Vec<_> = c
        .fields()
        .values()
        .filter(|f| Some(f.discipline.as_str()) == name && f.kind != FieldKind::External)
        .collect();
    fields.sort_by_key(|f| (f.rank, f.cost, f.original));
    for f in fields {
        rows.push((f.name.as_str(), None));
        for t in f
            .members
            .iter()
            .chain(&f.grants)
            .filter_map(|id| c.techs().get(id))
        {
            rows.push((t.name.as_str(), Some(t)));
        }
    }
    for t in c.techs().values().filter(|t| {
        if let Some(discipline) = name {
            c.research_field(&t.id).is_none() && t.field == discipline
        } else {
            e.known_techs.contains(&t.id)
        }
    }) {
        rows.push((&t.name, Some(t)));
    }
    let r = p.area(x, 31., 275., 434.);
    ui.painter().rect_filled(r, 0., Color32::BLACK);
    a.panel(
        ui,
        if base == 0 {
            PanelArt::CategoryMandatory
        } else {
            PanelArt::CategoryManual
        },
        r,
    );
    label(
        ui,
        a,
        p.area(x + 8., 43., 256., 22.),
        name.map_or_else(
            || "Known applications".into(),
            |name| format!("{name} research"),
        ),
        r.height(),
        AMBER,
    );
    let pages = rows.len().div_ceil(20).max(1);
    for (i, (text, t)) in rows.iter().skip(*page * 20).take(20).enumerate() {
        let y = 68. + i as f32 * 17.;
        if let Some(t) = t {
            let rect = p.area(x + 21., y, 225., 16.);
            let hit = plate(ui, rect, ("browse", i), text).on_hover_ui(|ui| {
                let status = if e.known_techs.contains(&t.id) {
                    "Already researched".to_owned()
                } else if e.can_research(c, t) {
                    "Available in the project selector".into()
                } else if let Some(required) =
                    t.requires.iter().find(|id| !e.known_techs.contains(*id))
                {
                    format!(
                        "Requires {}",
                        c.techs()
                            .get(required)
                            .map_or(required.as_str(), |t| &t.name)
                    )
                } else {
                    "Currently unavailable for research".into()
                };
                help::card(
                    ui,
                    text,
                    &help::description(c, &a.help_topics, t),
                    &format!("{status}. Click for details."),
                );
            });
            line(
                ui,
                a,
                rect,
                text,
                if e.known_techs.contains(&t.id) {
                    ACCENT
                } else if e.can_research(c, t) {
                    Color32::WHITE
                } else {
                    MUTED
                },
            );
            if hit.activated() || hit.secondary_clicked() {
                *help = Some(t.id.clone());
            }
        } else {
            line(ui, a, p.area(x + 10., y, 240., 17.), text, AMBER);
        }
    }
    if field(
        ui,
        p,
        [x + 247., 77.],
        &a.research_keys[&(base + 11)],
        "Previous page",
        false,
        *page > 0,
    )
    .on_disabled_hover_text("This is the first page.")
    .activated()
    {
        *page -= 1;
    }
    if field(
        ui,
        p,
        [x + 248., 398.],
        &a.research_keys[&(base + 12)],
        "Next page",
        false,
        *page + 1 < pages,
    )
    .on_disabled_hover_text("This is the last page.")
    .activated()
    {
        *page += 1;
    }
    field(
        ui,
        p,
        [x + 187., 434.],
        &a.research_keys[&(base + 10)],
        "Close discipline",
        false,
        true,
    )
    .activated()
        || (help.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
}

#[allow(clippy::too_many_arguments)]
fn evolution_editor(
    ui: &mut Ui,
    p: Panel,
    c: &ContentRegistry,
    e: &Empire,
    a: &Art,
    choices: &mut Vec<TraitChoice>,
    mandatory: bool,
    cmd: &mut Option<PlayerCommand>,
) -> bool {
    let Ok(mut draft) = EvolutionDraft::begin(e, c) else {
        return true;
    };
    for &choice in choices.iter() {
        if draft.edit(c, choice).is_err() {
            return true;
        }
    }
    a.panel(ui, PanelArt::CustomRace, p.rect);
    a.panel(ui, PanelArt::EvolutionTitle, p.area(131., 0., 377., 46.));
    label(
        ui,
        a,
        p.area(239., 9., 161., 24.),
        "Evolutionary Mutation",
        p.rect.height(),
        AMBER,
    );
    let choice = |slot: usize| match slot {
        0..27 => Some(TraitChoice::Rating {
            group: (slot / 3) as u8,
            level: (1 + slot % 3) as u8,
        }),
        31..53 => Some(TraitChoice::Toggle((slot - 31) as u8)),
        _ => None,
    };
    let gov = e.race(c).trait_levels[0] as usize / 2;
    if let Some(edit) = crate::setup::trait_grid(ui, p, c, a, |slot| {
        let selected = match choice(slot) {
            Some(TraitChoice::Rating { group, level }) => draft.ratings[group as usize] == level,
            Some(TraitChoice::Toggle(i)) => draft.toggles[i as usize],
            None => slot == 27 + gov,
        };
        let mut after = draft.clone();
        let legal = choice(slot).is_some_and(|ch| after.edit(c, ch).is_ok());
        (selected, legal, legal && after.picks >= 0)
    })
    .and_then(choice)
    {
        choices.push(edit);
    }
    label(
        ui,
        a,
        p.area(268., 444., 40., 24.),
        draft.picks.to_string(),
        p.rect.height(),
        if draft.picks < 0 {
            Color32::LIGHT_RED
        } else {
            ACCENT
        },
    );
    label(
        ui,
        a,
        p.area(405., 444., 56., 24.),
        format!("{}%", (100 + 10 * draft.picks).max(0)),
        p.rect.height(),
        ACCENT,
    );
    if !mandatory && metal_action(ui, a, p.area(4., 448., 65., 21.), "Cancel", true).activated() {
        return true;
    }
    if metal_action(
        ui,
        a,
        p.area(76., 448., 68., 21.),
        "Undo",
        !choices.is_empty(),
    )
    .activated()
    {
        choices.pop();
    }
    if field(
        ui,
        p,
        [506., 448.],
        &a.custom_keys[2],
        "Accept traits",
        false,
        draft.picks >= 0,
    )
    .disabled_hint(|| {
        format!(
            "Free up {} trait picks to accept these choices.",
            -draft.picks
        )
    })
    .activated()
    {
        *cmd = Some(PlayerCommand::Evolve {
            choices: choices.clone(),
        });
        return true;
    }
    !mandatory && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}
