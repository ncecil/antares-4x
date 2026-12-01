use crate::hints::HoverHint;
use crate::{
    art::*,
    designer::{Designer, bank_summary, tech_name},
    management::{PointerEnter, field, label, metal_action, page_modal, session_question, track},
};
use antares_sim::*;
use eframe::egui::*;

#[derive(Default)]
pub struct Bay {
    first: usize,
    selected: Option<ShipId>,
    templates: bool,
    revision: Option<DesignId>,
    designer: Option<Designer>,
    question: Option<(String, String, PlayerCommand)>,
    error: Option<String>,
    pub orders: bool,
}

fn equipment(c: &ContentRegistry, fit: &Blueprint) -> String {
    let mut names: Vec<_> = fit.banks.iter().map(|b| bank_summary(c, b)).collect();
    names.extend(fit.specials.iter().map(|k| tech_name(c, k).to_owned()));
    names.join(" · ")
}
fn details(ui: &mut Ui, p: Panel, lines: &[(String, Color32)]) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(p.area(168., 245., 283., 173.)));
    ScrollArea::vertical()
        .id_salt("refit comparison")
        .show(&mut child, |ui| {
            for (s, color) in lines {
                if s.is_empty() {
                    continue;
                }
                ui.add(
                    Label::new(
                        RichText::new(s)
                            .size((p.rect.height() / 39.).clamp(13., 24.))
                            .color(*color),
                    )
                    .wrap(),
                );
            }
        });
}
fn price_lines(
    g: &GameState,
    c: &ContentRegistry,
    y: &Colony,
    replacement: i32,
    price: i32,
    displaced: Option<&BuildItem>,
) -> String {
    let rate = g.colony_yields(c, y.id).map_or(0, |s| s.production);
    let eta = construction_turns([price], y.production_stored, rate)
        .map_or_else(|| "stalled".into(), |n| format!("{n} turns"));
    format!(
        "Replacement {replacement} PP · Refit {price} PP · {eta}{}",
        displaced.map_or(String::new(), |item| format!(
            " · Replaces {}",
            item.label(c)
        ))
    )
}
impl Bay {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        yard: ColonyId,
        cmd: &mut Option<PlayerCommand>,
    ) -> bool {
        let y = &g.colonies()[&yard];
        let e = &g.empires()[&y.owner];
        let mut open = true;
        page_modal("physical ship refit")
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(ctx.screen_rect().size(), Sense::hover());
                let p = Panel::scene_rect(r);
                if let Some(d) = &mut self.designer {
                    let mut full = ui.new_child(UiBuilder::new().max_rect(r));
                    if d.show(&mut full, c, e, a, yard, cmd) {
                        if d.accepted
                            && let Some(ship) = self.selected
                        {
                            match g.custom_refit_offer(c, e.id, yard, ship, d.blueprint()) {
                                Ok(q) => {
                                    self.question = Some((
                                        format!("Refit {}?", g.ships()[&ship].name),
                                        price_lines(
                                            g,
                                            c,
                                            y,
                                            q.fitted.quote.price,
                                            q.price,
                                            q.displaced.as_ref(),
                                        ),
                                        PlayerCommand::BeginCustomRefit { quote: Box::new(q) },
                                    ))
                                }
                                Err(err) => self.error = Some(err.to_string()),
                            }
                        }
                        self.designer = None;
                    }
                    return;
                }
                let mut parent = ui.new_child(UiBuilder::new().max_rect(r));
                if self.question.is_some() || self.error.is_some() {
                    parent.disable();
                }
                let ui = &mut parent;
                let head = y.build_queue.first().and_then(|i| {
                    if let BuildItem::Reserved(r) = i {
                        r.veteran.as_deref().map(|v| (r, v))
                    } else {
                        None
                    }
                });
                if self.selected.is_some_and(|id| !g.ships().contains_key(&id)) {
                    self.templates = false;
                }
                let panel = if self.templates {
                    PanelArt::RefitTemplates
                } else {
                    PanelArt::RefitBay
                };
                a.panel(ui, panel, p.area(147., 6., 348., 470.));
                if let Some((r, v)) = head {
                    self.templates = false;
                    for rect in [
                        p.area(162., 46., 297., 181.),
                        p.area(165., 244., 294., 180.),
                    ] {
                        ui.painter()
                            .rect_filled(rect, 0., Color32::from_rgb(14, 16, 23));
                    }
                    label(
                        ui,
                        a,
                        p.area(171., 56., 277., 33.),
                        v.name.clone(),
                        p.rect.height(),
                        AMBER,
                    );
                    label(
                        ui,
                        a,
                        p.area(173., 99., 274., 24.),
                        format!("{} shipyard · {} PP", y.name, r.price),
                        p.rect.height(),
                        ACCENT,
                    );
                    if let Some(f) = &r.fitted {
                        details(
                            ui,
                            p,
                            &[
                                ("Reserved fit".into(), AMBER),
                                (equipment(c, &f.fit), Color32::WHITE),
                                (
                                    format!(
                                        "{} space free · {} crew XP",
                                        f.quote.free_space(),
                                        v.crew_experience
                                    ),
                                    MUTED,
                                ),
                            ],
                        );
                    }
                    let quote = g.buy_quote(c, yard);
                    let name = quote.as_ref().map_or_else(
                        |_| {
                            if y.paid_work > 0 {
                                "Purchase funded".into()
                            } else {
                                "No remaining purchase".into()
                            }
                        },
                        |(_, price)| format!("Buy for {price} BC"),
                    );
                    if metal_action(
                        ui,
                        a,
                        p.area(197., 151., 223., 27.),
                        &name,
                        quote.as_ref().is_ok_and(|(_, price)| e.treasury >= *price),
                    )
                    .disabled_hint(|| crate::accounts::purchase_hint(c, y, e.treasury, &quote))
                    .activated()
                        && let Ok((head, price)) = quote
                    {
                        self.question = Some((
                            format!("Buy {}?", r.name),
                            format!("Pay {price} BC at {}. Treasury {} BC.", y.name, e.treasury),
                            PlayerCommand::Buy {
                                colony_id: yard,
                                head,
                                price,
                            },
                        ));
                    }
                } else if self.templates
                    && let Some(s) = self.selected.and_then(|id| g.ships().get(&id))
                {
                    label(
                        ui,
                        a,
                        p.area(161., 15., 318., 24.),
                        format!("Pick design for {}", s.name),
                        p.rect.height(),
                        AMBER,
                    );
                    let rect = p.area(169., 51., 285., 138.);
                    let mut list = ui.new_child(UiBuilder::new().max_rect(rect));
                    let fit = s.fitted.as_ref().expect("bay lists fitted ships");
                    ScrollArea::vertical()
                        .id_salt("refit templates")
                        .show(&mut list, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            for entry in e.library.values().filter(|d| !d.retired) {
                                let id = entry.current.id;
                                let q = g.refit_offer(c, e.id, yard, s.id, id);
                                let (rect, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), p.area(0., 0., 0., 20.).height()),
                                    Sense::hover(),
                                );
                                let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
                                if q.is_err() {
                                    child.disable();
                                }
                                let name = format!(
                                    "{} · {}",
                                    entry.current.fit.name,
                                    c.hulls()[&entry.current.fit.hull].name
                                );
                                let hit = plate(&mut child, rect, id.0, &name);
                                if q.is_ok()
                                    && ((hit.hovered()
                                        && ui.input(|i| i.pointer.delta() != Vec2::ZERO))
                                        || hit.has_focus())
                                {
                                    self.revision = Some(id);
                                }
                                let color = if q.is_err() {
                                    MUTED
                                } else if self.revision == Some(id) {
                                    ACCENT
                                } else {
                                    Color32::WHITE
                                };
                                a.text.body.paint_aligned(
                                    ui.painter(),
                                    rect,
                                    &name,
                                    rect.height() * 0.83,
                                    color,
                                    Align::Min,
                                );
                                let hit = match &q {
                                    Err(reason) => hit.disabled_hint(|| reason.to_string()),
                                    Ok(offer) => hit.hint(|| {
                                        format!(
                                            "Refit {} for {} production points. Click to review.",
                                            s.name, offer.price
                                        )
                                    }),
                                };
                                if hit.activated()
                                    && let Ok(q) = q
                                {
                                    self.revision = Some(id);
                                    self.question = Some((
                                        format!("Refit {}?", s.name),
                                        price_lines(
                                            g,
                                            c,
                                            y,
                                            q.design.price,
                                            q.price,
                                            q.displaced.as_ref(),
                                        ),
                                        PlayerCommand::BeginRefit { quote: Box::new(q) },
                                    ));
                                }
                            }
                        });
                    if metal_action(
                        ui,
                        a,
                        p.area(202., 197., 233., 24.),
                        "Go to design screen",
                        e.ship_rules == ShipRules::Tactical,
                    )
                    .activated()
                    {
                        self.designer = Some(Designer::physical(&fit.fit));
                    }
                    let mut lines = vec![
                        (format!("Installed fit · {} PP", s.recorded_price), AMBER),
                        (equipment(c, &fit.fit), Color32::WHITE),
                    ];
                    if let Some(id) = self.revision
                        && let Ok(q) = g.refit_offer(c, e.id, yard, s.id, id)
                    {
                        let next = &e.library[&id].current.fit;
                        lines.extend([
                            (format!("Proposed · {}", next.name), ACCENT),
                            (equipment(c, next), Color32::WHITE),
                            (
                                price_lines(g, c, y, q.design.price, q.price, q.displaced.as_ref()),
                                AMBER,
                            ),
                        ]);
                    }
                    details(ui, p, &lines);
                } else {
                    let ships: Vec<_> = g
                        .fleets()
                        .values()
                        .filter(|f| {
                            f.owner == e.id && f.location == FleetLocation::Orbiting(y.star_id)
                        })
                        .flat_map(|f| &f.ships)
                        .filter_map(|id| g.ships().get(id))
                        .filter(|s| s.fitted.is_some() && s.builder.unwrap_or(s.owner) == e.id)
                        .collect();
                    let rows = ships.len().div_ceil(5);
                    let mut first_row = self.first;
                    for (i, (x, ypos)) in [(468., 46.), (469., 407.)].into_iter().enumerate() {
                        if field(
                            ui,
                            p,
                            [x, ypos],
                            &a.refit_keys[i],
                            ["Previous ship row", "Next ship row"][i],
                            false,
                            if i == 0 {
                                first_row > 0
                            } else {
                                first_row + 3 < rows
                            },
                        )
                        .activated()
                        {
                            first_row = if i == 0 { first_row - 1 } else { first_row + 1 };
                        }
                    }
                    track(ui, p.area(468., 69., 10., 335.), rows, 3, &mut first_row);
                    self.first = first_row;
                    for (i, s) in ships.iter().skip(self.first * 5).take(15).enumerate() {
                        let rect = p.area(
                            161. + (i % 5) as f32 * 60.,
                            49. + (i / 5) as f32 * 61.,
                            55.,
                            56.,
                        );
                        let color = Art::livery(e.color_rgb);
                        fitted(
                            ui,
                            a.ship_variant(
                                &c.hulls()[&s.hull_id],
                                color,
                                color,
                                s.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
                            ),
                            rect.shrink(rect.height() * 0.18),
                        );
                        let hit = plate(ui, rect, s.id.0, &s.name);
                        if hit.hovered() || hit.has_focus() {
                            self.selected = Some(s.id);
                        }
                        if self.selected == Some(s.id) {
                            ui.painter().rect_stroke(
                                rect,
                                0.,
                                Stroke::new(1_f32, ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                        if hit.activated() {
                            self.selected = Some(s.id);
                            self.templates = true;
                            self.revision = s
                                .fitted
                                .as_ref()
                                .and_then(|f| f.origin.map(|v| v.0))
                                .filter(|&id| g.refit_offer(c, e.id, yard, s.id, id).is_ok());
                        }
                    }
                    if let Some(s) = self
                        .selected
                        .and_then(|id| ships.iter().find(|s| s.id == id))
                        && let Some(f) = &s.fitted
                    {
                        details(
                            ui,
                            p,
                            &[
                                (s.name.clone(), AMBER),
                                (
                                    format!(
                                        "{} · {} PP · {} crew XP",
                                        c.hulls()[&s.hull_id].name,
                                        s.recorded_price,
                                        s.crew_experience
                                    ),
                                    ACCENT,
                                ),
                                (equipment(c, &f.fit), Color32::WHITE),
                            ],
                        );
                    } else {
                        details(
                            ui,
                            p,
                            &[
                                (y.name.clone(), AMBER),
                                (
                                    if ships.is_empty() {
                                        "No local combat ships available"
                                    } else {
                                        "Select an orbiting ship"
                                    }
                                    .into(),
                                    MUTED,
                                ),
                            ],
                        );
                    }
                }
                if metal_action(ui, a, p.area(14., 439., 121., 24.), "Fleet orders", true)
                    .activated()
                {
                    self.orders = true;
                }
                let leave = if head.is_some() {
                    metal_action(ui, a, p.area(272., 438., 94., 25.), "Return to yard", true)
                        .activated()
                } else {
                    field(ui, p, [274., 440.], &a.refit_keys[2], "Cancel", false, true).activated()
                };
                if leave
                    || (ui.is_enabled()
                        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
                {
                    if self.templates {
                        self.templates = false;
                    } else {
                        open = false;
                    }
                }
            });
        if let Some((title, body, _)) = &self.question
            && let Some(yes) = session_question(ctx, a, title, body)
        {
            let (_, _, order) = self.question.take().unwrap();
            if yes {
                *cmd = Some(order);
            }
        }
        if let Some(err) = &self.error
            && crate::management::notice(ctx, a, "refit error", "Refit unavailable", err)
        {
            self.error = None;
        }
        open
    }
}
