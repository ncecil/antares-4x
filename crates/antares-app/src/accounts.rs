use super::art::*;
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;

pub fn purchase_hint(
    c: &ContentRegistry,
    colony: &Colony,
    funds: i32,
    quote: &Result<(BuildItem, i32), CommandError>,
) -> String {
    match quote {
        Ok((head, price)) => {
            let name = head.label(c);
            if funds < *price {
                format!("{name} costs {price} BC to finish. Treasury {funds} BC. Need {} more BC.", i64::from(*price) - i64::from(funds))
            } else {
                format!("Buy the remaining work on {name} for {price} BC. Click to review the purchase.")
            }
        }
        Err(CommandError::Blockaded) => "The blockade prevents buying production here.".into(),
        Err(_) if colony.paid_work > 0 => "The remaining work is already paid for.".into(),
        Err(_) if colony.build_queue.is_empty() => "Queue a project in Change Production before buying its remaining work.".into(),
        Err(_) if colony.build_queue.first().is_some_and(|item| crate::construction::ongoing(c, item)) => "This project runs continuously. Choose a project with a completion cost to buy production.".into(),
        Err(e) => e.to_string(),
    }
}

pub enum Account {
    Buy(ColonyId),
    Sale(ColonyId, String),
    Budget,
    Freighters(u32),
    FreightWarning { units: u32, free: u32 },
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
            let (head, price) = match g.buy_quote(c, *id) {
                Ok(quote) => quote,
                Err(e) => {
                    let text = if col.paid_work > 0 {
                        &art.officer_labels[586]
                    } else if col.blockaded {
                        &art.officer_labels[569]
                    } else if col.build_queue.is_empty() {
                        &art.officer_labels[587]
                    } else {
                        &e.to_string()
                    };
                    return crate::management::notice(
                        ctx,
                        art,
                        "order confirmation",
                        "Production",
                        text,
                    );
                }
            };
            if funds < price {
                let text = art.officer_labels[564].replace("%d", &(price - funds).to_string());
                return crate::management::notice(
                    ctx,
                    art,
                    "order confirmation",
                    "Production",
                    &text,
                );
            }
            let remaining =
                g.project_cost(c, col, &head).unwrap_or_default() - col.production_stored;
            let text = art.officer_labels[269]
                .replacen("%d", &price.to_string(), 1)
                .replacen("%d", &remaining.to_string(), 1);
            let answer = crate::management::confirmation(ctx, art, "order confirmation", &text);
            if answer == Some(true) {
                *command = Some(PlayerCommand::Buy {
                    colony_id: *id,
                    head,
                    price,
                });
            }
            return answer.is_some();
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
        if let Account::FreightWarning { units, free } = *self {
            let label = |n| &art.freight_labels[if n == 1 { 4 } else { 5 }];
            let body = art.freight_labels[2]
                .replacen("%d", &free.to_string(), 1)
                .replacen("%s", label(free), 1)
                .replacen("%d", &units.to_string(), 1)
                .replacen("%s", label(units), 1);
            match super::management::session_question(ctx, art, "Freighters", &body) {
                Some(true) => {
                    *command = Some(PlayerCommand::ScrapFreight { units });
                    return true;
                }
                Some(false) => {
                    *self = Self::Freighters(units);
                }
                None => {}
            }
            return false;
        }
        if let Account::Freighters(quantity) = self {
            let maximum = g.empires()[&owner]
                .freight
                .saturating_sub(g.reserved_freight(owner));
            if maximum == 0 {
                return super::news::strategic_notice(
                    ctx,
                    art,
                    "Freighters",
                    &art.freight_labels[0],
                );
            }
            let modal = Modal::new("freighter quantity".into())
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    let unit =
                        (ctx.screen_rect().height() / 480.).min(ctx.screen_rect().width() / 300.);
                    let size = vec2(290., 206.);
                    let (rect, _) = ui.allocate_exact_size(size * unit, Sense::hover());
                    let p = Panel::new(rect, size);
                    art.panel(ui, PanelArt::FreighterQuantity, rect);
                    let prompt = p.area(19., 18., 252., 92.);
                    let font = &art.text.emphasis;
                    let h = 15. * unit;
                    let lines = font
                        .wrap(ui.painter(), &art.freight_labels[1], h, prompt.width())
                        .unwrap_or_default();
                    for (i, line) in lines.iter().enumerate() {
                        font.paint_aligned(
                            ui.painter(),
                            Rect::from_min_size(
                                prompt.min + vec2(0., i as f32 * h),
                                vec2(prompt.width(), h),
                            ),
                            line,
                            h,
                            AMBER,
                            Align::Min,
                        );
                    }
                    let bar = p.area(37., 148., 211., 24.);
                    let slider =
                        ui.interact(bar, ui.id().with("quantity"), Sense::click_and_drag());
                    if let Some(pos) = slider.interact_pointer_pos() {
                        *quantity = (((pos.x - bar.left()) / bar.width()).clamp(0., 1.)
                            * maximum as f32)
                            .round() as u32;
                    }
                    for (i, (x, y)) in [(15., 154.), (256., 154.), (15., 174.), (208., 174.)]
                        .into_iter()
                        .enumerate()
                    {
                        let frames = &art.freighter_keys[i];
                        let size = frames[0].size_vec2();
                        let area = p.area(x, y, size.x, size.y);
                        if super::console::face(
                            ui,
                            area,
                            area,
                            frames,
                            ["Fewer", "More", "Cancel", "Accept"][i],
                        )
                        .clicked()
                        {
                            match i {
                                0 => *quantity = quantity.saturating_sub(1),
                                1 => *quantity = quantity.saturating_add(1).min(maximum),
                                2 => return true,
                                _ => {
                                    if *quantity > 0 {
                                        *command =
                                            Some(PlayerCommand::ScrapFreight { units: *quantity });
                                    }
                                    return true;
                                }
                            }
                        }
                    }
                    for (x, n) in [(32., 0), (145., *quantity), (257., maximum)] {
                        font.paint(
                            ui.painter(),
                            p.area(x - 24., 128., 48., 18.),
                            &n.to_string(),
                            15. * unit,
                            AMBER,
                        );
                    }
                    ui.painter().rect_filled(
                        p.area(
                            37. + 207. * (*quantity as f32 / maximum as f32),
                            153.,
                            5.,
                            12.,
                        ),
                        0.,
                        AMBER,
                    );
                    false
                });
            if let Some(PlayerCommand::ScrapFreight { units }) = command.as_ref()
                && let Ok(summary) = g.empire_summary(c, owner)
                && *units >= summary.freight_free
            {
                *self = Self::FreightWarning {
                    units: *units,
                    free: summary.freight_free,
                };
                *command = None;
                return false;
            }
            return modal.inner || modal.should_close();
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
                    art.text.emphasis.paint(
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
            .show(ctx, |ui| budget(ui, g, art, command));
        modal.inner
            || (modal.is_top_modal
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    }
}

fn budget(ui: &mut Ui, g: &GameState, art: &Art, command: &mut Option<PlayerCommand>) -> bool {
    let owner = g.player_empire();
    let scale = (ui.ctx().screen_rect().height() / 480.).min(ui.ctx().screen_rect().width() / 300.);
    let (tax, _) = ui.allocate_exact_size(vec2(286., 145.) * scale, Sense::hover());
    let p = Panel::new(tax, vec2(286., 145.));
    ui.painter().image(
        art.panels[&PanelArt::Tax].id(),
        tax,
        Rect::from_min_max(
            pos2(132. / 640., 145. / 480.),
            pos2(418. / 640., 290. / 480.),
        ),
        Color32::WHITE,
    );
    let header = p.area(63., 14., 160., 23.);
    crate::chrome::inscriptions::glass(ui.painter(), header, "Set Tax Rate", header.height() * 0.9);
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
        crate::chrome::keys::response(ui.painter(), r, &resp, &format!("{n}%"), n == rate);
        if resp.clicked_by(PointerButton::Primary)
            || (enter && resp.contains_pointer())
            || ui.input(|i| i.key_pressed(shortcut))
        {
            *command = Some(PlayerCommand::SetTax { percent: n });
        }
    }
    let accept = p.area(105., 109., 73., 19.);
    let ok = super::console::face(ui, accept, accept, &art.tax_keys[6], "Accept");
    ok.clicked_by(PointerButton::Primary) || (enter && ok.contains_pointer())
}

pub fn food_summary(
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    summary: &EmpireSummary,
) -> String {
    let forecast = match g.forecast(c, g.player_empire()) {
        Ok(forecast) => forecast,
        Err(error) => return error.to_string(),
    };
    let demand: i64 = forecast
        .colonies
        .values()
        .map(|y| i64::from(y.food_demand))
        .sum();
    let mut lines = vec![
        format!("{}   {}", a.economy_labels[22], summary.food_produced),
        format!("{}   {demand}", a.economy_labels[25].trim()),
        a.officer_labels[102]
            .replace("%s", "")
            .replace("%+d", &format!("{:+}", summary.food_net)),
        format!("Available freighters: {}", summary.freight_free),
        String::new(),
    ];
    for (id, yields) in &forecast.colonies {
        let colony = &g.colonies()[id];
        let status = if colony.blockaded { " (blockaded)" } else { "" };
        lines.push(format!(
            "{}   {} produced, {} needed, {} imported, {} exported{status}",
            colony.name, yields.food_produced, yields.food_demand, yields.imports, yields.exports
        ));
    }
    lines.join("\n")
}

/// Shared installed confirmation. The caller owns the colony and the quoted command.
pub fn command_summary(
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    summary: &EmpireSummary,
) -> String {
    let owner = g.player_empire();
    let labels = &a.command_labels;
    let mut rows = vec![format!("5 {}", labels[0])];
    let mut station_points = 0;
    for (key, building) in c
        .buildings()
        .iter()
        .filter(|(_, b)| b.effects.command_points > 0)
    {
        let count = g
            .colonies()
            .values()
            .filter(|col| col.owner == owner && !col.outpost && col.buildings.contains(key))
            .count();
        if count == 0 {
            continue;
        }
        let points = count as i32 * building.effects.command_points;
        station_points += points;
        let base = match key.as_str() {
            "star_base" => Some(1),
            "battlestation" => Some(3),
            "star_fortress" => Some(5),
            _ => None,
        };
        rows.push(if let Some(index) = base {
            labels[index + usize::from(count == 1)]
                .trim()
                .replacen("%d", &points.to_string(), 1)
                .replacen("%d", &count.to_string(), 1)
        } else {
            format!("{points} from {count} {}", building.name)
        });
    }
    let additional = summary.command_capacity - 5 - station_points;
    if additional != 0 {
        rows.push(format!("{additional} from empire bonuses"));
    }
    rows.push(format!("{} {}", summary.command_capacity, labels[9]));
    rows.push(String::new());
    let mut demands = std::collections::BTreeMap::new();
    for ship in g.ships().values().filter(|s| s.owner == owner) {
        let hull = &c.hulls()[&ship.hull_id];
        if hull.command_points > 0 {
            let class = match hull.hull_class.as_str() {
                "Colony" | "Outpost" | "Transport" => None,
                class => Some(class),
            };
            let (count, points) = demands.entry(class).or_insert((0, 0));
            *count += 1;
            *points += hull.command_points;
        }
    }
    for (class, (count, points)) in demands {
        let bank = if class.is_some() { 10 } else { 12 };
        let name = class.map_or("", |class| {
            if count == 1 {
                class
            } else {
                a.hull_plurals.get(class).map_or(class, String::as_str)
            }
        });
        rows.push(
            labels[bank + usize::from(count != 1)]
                .trim()
                .replacen("%d", &points.to_string(), 1)
                .replacen("%d", &count.to_string(), 1)
                .replacen("%s", name, 1),
        );
    }
    rows.push(format!(
        "{} {}",
        summary.command_used,
        labels[if summary.command_used == 1 { 14 } else { 15 }]
    ));
    rows.push(format!("{}: {} BC", labels[16], summary.command_cost));
    rows.join("\n")
}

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
                art.text
                    .emphasis
                    .paint(ui.painter(), rect, line, p.rect.height() * 0.071, AMBER);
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
            let response = if i == 0 && !allowed {
                response.disabled_hint(|| lines.last().cloned().unwrap_or_default())
            } else {
                response
            };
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

#[cfg(test)]
mod purchase_hint_tests {
    use super::*;
    #[test]
    fn purchase_help_tracks_the_queue_and_the_affordability_boundary() {
        let c = ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
            .unwrap();
        let mut g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 4,
                size_id: "small".into(),
                empire_count: 4,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let owner = g.player_empire();
        let id = g
            .colonies()
            .values()
            .find(|col| col.owner == owner)
            .unwrap()
            .id;
        let help = |g: &GameState, funds| {
            purchase_hint(&c, &g.colonies()[&id], funds, &g.buy_quote(&c, id))
        };
        assert!(help(&g, 0).contains("Queue a project"));
        g.apply_command(
            &c,
            owner,
            PlayerCommand::SetBuildQueue {
                colony_id: id,
                queue: vec![BuildItem::Project("housing".into())],
            },
        )
        .unwrap();
        assert!(help(&g, 0).contains("runs continuously"));
        g.apply_command(
            &c,
            owner,
            PlayerCommand::SetBuildQueue {
                colony_id: id,
                queue: vec![BuildItem::Ship("colony_ship".into())],
            },
        )
        .unwrap();
        let (_, price) = g.buy_quote(&c, id).unwrap();
        let short = help(&g, price - 1);
        assert!(short.contains(&format!("{price} BC")));
        assert!(short.contains("Need 1 more BC"));
        assert!(help(&g, price).contains("review the purchase"));
    }
}
