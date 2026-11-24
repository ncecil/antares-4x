use super::art::*;
use antares_sim::*;
use eframe::egui::*;

pub enum Account {
    Buy(ColonyId),
    Sale(ColonyId, String),
    Budget,
    Detail(String),
}
impl Account {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        art: &Art,
        command: &mut Option<PlayerCommand>,
    ) -> bool {
        let owner = g.player_empire();
        if let Account::Buy(id) = self {
            let col = &g.colonies()[id];
            let funds = g.empires()[&owner].treasury;
            let mut lines = vec![
                col.build_queue
                    .first()
                    .map_or("Idle", |item| item.label(c))
                    .to_owned(),
            ];
            let order = match g.buy_quote(c, *id) {
                Ok((head, price)) => {
                    let remaining =
                        g.project_cost(c, col, &head).unwrap_or_default() - col.production_stored;
                    lines.push(format!("Buy {remaining} PP for {price} BC?"));
                    lines.push(format!("Treasury {funds} BC"));
                    if price > funds {
                        lines.push("Insufficient treasury".into());
                    }
                    (price <= funds).then_some(PlayerCommand::Buy {
                        colony_id: *id,
                        head,
                        price,
                    })
                }
                Err(e) => {
                    lines.push(if col.paid_work > 0 {
                        format!("Paid · {} PP purchased", col.paid_work)
                    } else {
                        e.to_string()
                    });
                    None
                }
            };
            let (answer, dismissed) = quote(ctx, art, &lines, order.is_some());
            if answer == Some(true) {
                *command = order;
            }
            return dismissed || answer.is_some();
        }
        if let Account::Sale(id, key) = self {
            let col = &g.colonies()[id];
            let cmd = PlayerCommand::Sell {
                colony_id: *id,
                building: key.clone(),
            };
            let mut lines = vec![c.buildings()[key].name.clone()];
            let mut preview = g.clone();
            let allowed = match g.sale_quote(c, col, key) {
                Ok(refund) => {
                    lines.push(format!("Sell for {refund} BC?"));
                    match preview.apply_command(c, owner, cmd.clone()).and_then(|_| {
                        Ok((
                            preview.empire_summary(c, owner)?,
                            preview.colony_yields(c, *id)?,
                        ))
                    }) {
                        Ok((next, y)) => {
                            lines.push(format!(
                                "After sale: {:+} BC/turn, {} CP capacity",
                                next.net_income, next.command_capacity
                            ));
                            lines.push(format!(
                                "Food {:+}   Industry {}   Research {}",
                                y.food_net, y.production, y.research
                            ));
                            true
                        }
                        Err(e) => {
                            lines.push(e.to_string());
                            false
                        }
                    }
                }
                Err(e) => {
                    lines.push(e.to_string());
                    false
                }
            };
            let (answer, dismissed) = quote(ctx, art, &lines, allowed);
            if answer == Some(true) {
                *command = Some(cmd);
            }
            return dismissed || answer.is_some();
        }
        if let Account::Detail(message) = self {
            let (title, body) = message.split_once('\n').unwrap_or((message, ""));
            let modal = Modal::new("colony detail".into())
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    let scale = (ctx.screen_rect().height() / 560.).clamp(1., 1.65);
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(372., 194.) * scale, Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 0., Color32::from_rgb(20, 24, 33));
                    art.bezel(ui.painter(), rect);
                    let dismiss = ui.interact(rect, ui.id().with("dismiss"), Sense::click());
                    let p = Panel::new(rect, vec2(372., 194.));
                    art.fonts[2].paint(
                        ui.painter(),
                        p.area(22., 20., 328., 23.),
                        title,
                        20. * scale,
                        AMBER,
                    );
                    ui.scope_builder(
                        UiBuilder::new().max_rect(p.area(25., 53., 322., 92.)),
                        |ui| {
                            ScrollArea::vertical().show(ui, |ui| {
                                ui.add(
                                    Label::new(RichText::new(body).size(16. * scale))
                                        .selectable(false),
                                );
                            });
                        },
                    );
                    let key = p.area(153., 153., 66., 19.);
                    super::console::face(ui, key, key, &art.surface_keys[2], "Return").clicked()
                        || dismiss.clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter))
                });
            return modal.inner || modal.should_close();
        }
        let modal = Modal::new("empire accounts".into())
            .frame(Frame::NONE)
            .show(ctx, |ui| budget(ui, g, c, art, command));
        modal.inner
            || (modal.is_top_modal
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    }
}

fn budget(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    art: &Art,
    command: &mut Option<PlayerCommand>,
) -> bool {
    let owner = g.player_empire();
    let scale = (ui.ctx().screen_rect().height() / 560.).clamp(1., 1.65);
    let (rect, _) = ui.allocate_exact_size(vec2(459., 332.) * scale, Sense::hover());
    let p = Panel::new(rect, vec2(459., 332.));
    let ledger_rect = p.area(0., 142., 459., 190.);
    ui.painter()
        .rect_filled(ledger_rect, 0., Color32::from_rgb(20, 24, 33));
    art.bezel(ui.painter(), ledger_rect);
    let tax = p.area(86., 0., 286., 145.);
    ui.painter().image(
        art.panels[&PanelArt::Tax].id(),
        tax,
        Rect::from_min_max(
            pos2(132. / 640., 145. / 480.),
            pos2(418. / 640., 290. / 480.),
        ),
        Color32::WHITE,
    );
    let rate = g.empires()[&owner].tax_percent;
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    for (i, (x, shortcut)) in [
        (147., Key::Num0),
        (193., Key::Num1),
        (234., Key::Num2),
        (275., Key::Num3),
        (316., Key::Num4),
        (357., Key::Num5),
    ]
    .into_iter()
    .enumerate()
    {
        let n = i as u8 * 10;
        let frames = &art.tax_keys[i];
        let r = Rect::from_min_size(
            tax.min + vec2(x - 132., 53.) * scale,
            frames[0].size_vec2() * scale,
        );
        let resp = ui.interact(r, ui.id().with(("tax", n)), Sense::click());
        resp.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::RadioButton,
                true,
                n == rate,
                format!("{n}% industry tax"),
            )
        });
        picture(
            ui,
            &frames[usize::from(n == rate || resp.is_pointer_button_down_on())],
            r,
        );
        if resp.clicked_by(PointerButton::Primary)
            || (enter && resp.contains_pointer())
            || ui.input(|i| i.key_pressed(shortcut))
        {
            *command = Some(PlayerCommand::SetTax { percent: n });
        }
    }
    let accept = p.area(191., 109., 73., 19.);
    let ok = super::console::face(ui, accept, accept, &art.tax_keys[6], "Accept");
    ui.scope_builder(
        UiBuilder::new().max_rect(p.area(20., 158., 419., 154.)),
        |ui| {
            ScrollArea::vertical().show(ui, |ui| ledger(ui, g, c, scale));
        },
    );
    ok.clicked_by(PointerButton::Primary) || (enter && ok.contains_pointer())
}

fn ledger(ui: &mut Ui, g: &GameState, c: &ContentRegistry, scale: f32) {
    let owner = g.player_empire();
    if let (Ok(s), Ok(f)) = (g.empire_summary(c, owner), g.forecast(c, owner)) {
        let line = |ui: &mut Ui, text: String| {
            ui.label(RichText::new(text).size(14. * scale));
        };
        ui.label(
            RichText::new(format!(
                "Treasury {} BC     {:+} BC / turn",
                s.treasury, s.net_income
            ))
            .size(18. * scale)
            .color(AMBER),
        );
        for (id, y) in f.colonies {
            line(
                ui,
                format!(
                    "{}    {:+} BC − {} upkeep    {} PP tax    {} PP available",
                    g.colonies()[&id].name,
                    y.gross_income,
                    y.maintenance,
                    y.tax,
                    y.production
                ),
            );
        }
        ui.separator();
        line(
            ui,
            format!(
                "Agreements {:+} BC · {:+} RP · tribute {:+} BC",
                s.treaty_bc, s.treaty_rp, s.tribute_net
            ),
        );
        line(
            ui,
            format!(
                "Officer salaries {} BC · spy maintenance {} BC",
                s.officer_upkeep, s.spy_upkeep
            ),
        );
        line(
            ui,
            format!(
                "Command {} / {} · {} BC excess · {} BC freight",
                s.command_used, s.command_capacity, s.command_cost, s.freight_upkeep
            ),
        );
        line(
            ui,
            format!(
                "Food sales {} BC · {} delivered · {} unmet · {} free freight",
                s.food_sale, s.freight_used, s.unmet_food, s.freight_free
            ),
        );
    }
}

/// Shared installed confirmation. The caller owns the colony and the quoted command.
pub fn quote(ctx: &Context, art: &Art, lines: &[String], allowed: bool) -> (Option<bool>, bool) {
    let long = lines.iter().any(|s| s.chars().count() > 48) || lines.len() > 5;
    let size = if long {
        vec2(510., 310.)
    } else {
        vec2(340., 246.)
    };
    let modal = crate::management::frame_dialog(ctx, art, "order confirmation", size, |ui, p| {
        let area = p.area(38., 32., 237., 126.);
        if long {
            let mut body = ui.new_child(UiBuilder::new().max_rect(area));
            body.set_clip_rect(area);
            ScrollArea::vertical().show(&mut body, |ui| {
                ui.vertical_centered(|ui| {
                    for line in lines {
                        ui.add(Label::new(RichText::new(line).color(AMBER)).wrap());
                    }
                });
            });
        } else {
            let h = area.height() / lines.len().max(1) as f32;
            for (i, line) in lines.iter().enumerate() {
                let rect =
                    Rect::from_min_size(area.min + vec2(0., i as f32 * h), vec2(area.width(), h));
                art.fonts[2].paint(ui.painter(), rect, line, p.rect.height() * 0.071, AMBER);
            }
        }
        let mut answer = None;
        for (i, (x, label)) in [(74., "Yes"), (184., "No")].into_iter().enumerate() {
            let rect = p.area(x, 185., 54., 24.);
            let response = ui
                .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                    if i == 0 && !allowed {
                        ui.disable();
                    }
                    super::console::face(ui, rect, rect, &art.answer_keys[i], label)
                })
                .inner;
            if response.clicked() && (i == 1 || allowed) {
                answer = Some(i == 0);
            }
        }
        if ui.input(|i| i.key_pressed(Key::N)) {
            return Some(false);
        }
        if allowed
            && ui.input(|i| i.key_pressed(Key::Y) || i.key_pressed(Key::Enter))
            && answer.is_none()
        {
            return Some(true);
        }
        answer
    });
    (modal.inner, modal.should_close())
}
