use super::{art::*, colony::details};
use antares_sim::*;
use eframe::egui::*;

pub struct Construction {
    pub colony: ColonyId,
    pub show_fleet_ops: bool,
    pub remove_refit: Option<ShipId>,
    pub designer: Option<super::designer::Designer>,
    auto_build: bool,
    repeat: bool,
    original_queue: Vec<BuildItem>,
    queue: Vec<BuildItem>,
    selected: Option<BuildItem>,
    row: Option<usize>,
}
impl Construction {
    pub fn new(colony: &Colony) -> Self {
        Self {
            colony: colony.id,
            show_fleet_ops: false,
            remove_refit: None,
            designer: None,
            auto_build: colony.auto_build,
            repeat: colony.repeat,
            selected: colony.build_queue.first().cloned(),
            original_queue: colony.build_queue.clone(),
            queue: colony.build_queue.clone(),
            row: (!colony.build_queue.is_empty()).then_some(0),
        }
    }
    pub fn refresh_after_fleet_order(&mut self, colony: &Colony) {
        if self.original_queue != colony.build_queue {
            *self = Self::new(colony);
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        command: &mut Option<PlayerCommand>,
    ) -> bool {
        let colony = &g.colonies()[&self.colony];
        let e = &g.empires()[&colony.owner];
        if let Some(d) = &mut self.designer {
            if d.show(ui, c, e, a, self.colony, command) {
                self.designer = None;
            }
            return false;
        }
        let planet = &g.planets()[&colony.planet_id];
        let p = Panel::scene(ui);
        picture(ui, &a.panels[&PanelArt::ColonySky], p.rect);
        picture(
            ui,
            &a.landscapes[planet.climate as usize * 3 + planet.variant as usize % 3],
            p.rect,
        );
        ui.painter()
            .rect_filled(p.rect, 0., Color32::from_rgba_unmultiplied(12, 14, 31, 227));
        picture(ui, &a.panels[&PanelArt::Construction], p.rect);
        let (ships, buildings): (Vec<_>, Vec<_>) = g
            .offers(c, colony)
            .into_iter()
            .partition(|item| matches!(item, BuildItem::Ship(_) | BuildItem::Design(_)));
        for (x, width, height, title, list) in [
            (7., 178., 447., "Buildings", buildings),
            (480., 150., 283., "Ships", ships),
        ] {
            p.text(ui, p.area(x, 6., width, 22.), title, 15., AMBER);
            let area = p.area(x, 32., width, height - 28.);
            ui.scope_builder(UiBuilder::new().id_salt(title).max_rect(area), |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    if list.is_empty() {
                        ui.weak("No available projects");
                    }
                    for item in list {
                        let name = match &item {
                            BuildItem::Site(_, site) => {
                                format!("{} · orbit {}", item.label(c), g.planets()[site].orbit + 1)
                            }
                            _ => item.label(c).to_owned(),
                        };
                        if ui
                            .selectable_label(
                                self.selected.as_ref() == Some(&item),
                                RichText::new(name)
                                    .color(AMBER)
                                    .size((p.rect.height() / 35.).clamp(15., 25.)),
                            )
                            .clicked()
                        {
                            self.selected = Some(item);
                            self.row = None;
                        }
                    }
                });
            });
        }
        let design = match &self.selected {
            Some(BuildItem::Design(o)) => Some(o.id),
            Some(BuildItem::Reserved(r)) => r.fitted.as_ref().and_then(|f| f.origin.map(|v| v.0)),
            _ => None,
        };
        if ui
            .put(
                p.area(482., 288., 145., 24.),
                Button::new(if e.ship_rules == ShipRules::Strategic {
                    "Inspect standard design"
                } else {
                    "Design ship"
                }),
            )
            .clicked()
        {
            self.designer = Some(super::designer::Designer::new(
                c,
                e,
                design.or_else(|| e.library.keys().next().copied()),
            ));
        }
        if e.ship_rules == ShipRules::Tactical {
            if ui
                .put(p.area(482., 313., 68., 22.), Button::new("New"))
                .clicked()
            {
                self.designer = Some(super::designer::Designer::new(c, e, None));
            }
            if let Some(id) = design
                && ui
                    .put(p.area(554., 313., 74., 22.), Button::new("Retire"))
                    .clicked()
            {
                *command = Some(PlayerCommand::RetireDesign {
                    colony: colony.id,
                    id,
                    revision: e.library[&id].current.revision,
                });
            }
        }
        let control_size = (p.rect.height() / 54.).clamp(13., 23.);
        let yields = match g.colony_yields(c, colony.id) {
            Ok(yields) => yields,
            Err(error) => {
                ui.colored_label(AMBER, error.to_string());
                return true;
            }
        };
        let production = yields.production;
        if let Some(item) = self.selected.clone() {
            let name = item.label(c);
            let cost = g.project_cost(c, colony, &item).unwrap_or(0);
            if let Some(tex) =
                a.project(c, &item, g.empires()[&colony.owner].race(c).original_index)
            {
                fitted(ui, tex, p.area(206., 13., 78., 81.));
            }
            p.text(ui, p.area(299., 13., 163., 26.), name, 14., AMBER);
            p.text(
                ui,
                p.area(299., 41., 163., 21.),
                format!("Cost    {cost} PP"),
                13.,
                Color32::WHITE,
            );
            let queued_row = self.row.or_else(|| match &item {
                BuildItem::Building(_) => self.queue.iter().position(|entry| entry == &item),
                _ => None,
            });
            let before = queued_row.unwrap_or(self.queue.len());
            let costs_ahead = self
                .queue
                .iter()
                .take(before)
                .map(|item| g.project_cost(c, colony, item).unwrap_or(0));
            let cost_ahead: i64 = costs_ahead.clone().map(i64::from).sum();
            let credited = (i64::from(colony.production_stored + colony.paid_work) - cost_ahead)
                .clamp(0, i64::from(cost));
            let eta = if cost == 0 {
                "Ongoing".into()
            } else {
                match construction_turns(
                    costs_ahead.chain([cost]),
                    colony.production_stored + colony.paid_work,
                    production,
                ) {
                    Some(1) => "1 turn".into(),
                    Some(n) => format!("{n} turns"),
                    None => "Awaiting industry".into(),
                }
            };
            p.text(ui, p.area(299., 65., 163., 25.), eta, 13., Color32::WHITE);
            p.text(
                ui,
                p.area(202., 112., 261., 24.),
                format!("Work credited   {credited} / {cost} PP"),
                13.,
                Color32::WHITE,
            );
            let info = match &item {
                BuildItem::Project(id) => match c.projects()[id].kind {
                    ProjectKind::Android(job) => format!("Fixed {job:?} · 1 PP upkeep"),
                    ProjectKind::Spy => {
                        "One agent for home defense or foreign assignment · 1 BC/turn".into()
                    }
                    ProjectKind::TradeGoods => "Industry earns treasury income".into(),
                    ProjectKind::Freight => format!("Adds {} freighters", c.projects()[id].units),
                    ProjectKind::Housing => "Industry accelerates population growth".into(),
                },
                BuildItem::Site(_, site) => format!("Target orbit {}", g.planets()[site].orbit + 1),
                BuildItem::Building(id) => c
                    .buildings()
                    .get(id)
                    .map(|b| {
                        format!(
                            "Added upkeep   {} BC / turn",
                            yields.added_upkeep(planet.climate, b)
                        )
                    })
                    .unwrap_or_default(),
                BuildItem::Design(o) => format!("Blueprint revision {}", o.revision),
                BuildItem::Reserved(r) => format!("Reserved ship {}", r.ship.0),
                BuildItem::Ship(id) => c
                    .hulls()
                    .get(id)
                    .and_then(|h| g.hull_movement(c, colony.owner, h).ok())
                    .map(|(speed, range)| {
                        let fuel = if range.is_infinite() {
                            "unlimited".into()
                        } else {
                            format!("{range} pc")
                        };
                        format!("Speed   {speed} pc / turn     ·     Range   {fuel}")
                    })
                    .unwrap_or_default(),
            };
            p.text(ui, p.area(202., 138., 261., 30.), info, 12., MUTED);
            p.text(
                ui,
                p.area(202., 172., 261., 25.),
                format!("Colony industry   {production} PP / turn"),
                12.,
                MUTED,
            );
            if let Ok((_, Some(key))) = item.definition(c) {
                p.text(
                    ui,
                    p.area(202., 193., 261., 18.),
                    format!("Requires {}", c.techs()[key].name),
                    10.,
                    MUTED,
                );
            }
            let duplicate = matches!(&item, BuildItem::Building(_)) && self.queue.contains(&item);
            if !duplicate
                && ui
                    .put(
                        p.area(233., 212., 196., 32.),
                        Button::new(RichText::new("Add to build list").size(control_size)),
                    )
                    .clicked()
            {
                self.queue.push(item);
                self.row = Some(self.queue.len() - 1);
            }
            if let Some(i) = queued_row
                && ui
                    .put(
                        p.area(233., 254., 196., 28.),
                        Button::new(RichText::new("Remove from build list").size(control_size)),
                    )
                    .clicked()
            {
                if let BuildItem::Reserved(r) = &self.queue[i]
                    && r.veteran.is_some()
                {
                    self.remove_refit = Some(r.ship);
                    self.show_fleet_ops = true;
                } else {
                    self.queue.remove(i);
                    self.row = None;
                }
            }
        } else {
            p.text(
                ui,
                p.area(204., 120., 256., 70.),
                "Choose a project",
                16.,
                MUTED,
            );
        }
        p.text(
            ui,
            p.area(203., 305., 260., 23.),
            format!("Build list for {}", colony.name),
            13.,
            AMBER,
        );
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("draft queue")
                .max_rect(p.area(209., 333., 249., 130.)),
            |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for (i, item) in self.queue.iter().enumerate() {
                        if ui
                            .selectable_label(
                                self.row == Some(i),
                                RichText::new(format!("{}.  {}", i + 1, details(c, item).0))
                                    .size(control_size),
                            )
                            .clicked()
                        {
                            self.row = Some(i);
                            self.selected = Some(item.clone());
                        }
                    }
                });
            },
        );
        ui.painter().rect_filled(
            p.area(482., 338., 145., 96.),
            1.,
            Color32::from_black_alpha(170),
        );
        ui.put(
            p.area(490., 350., 130., 26.),
            Checkbox::new(&mut self.auto_build, "Auto Build"),
        );
        ui.put(
            p.area(490., 381., 130., 26.),
            Checkbox::new(&mut self.repeat, "Repeat"),
        );
        if ui
            .put(
                p.area(482., 410., 145., 22.),
                Button::new("Refit / fleet operations"),
            )
            .clicked()
        {
            self.show_fleet_ops = true;
        }
        if plate(ui, p.area(491., 443., 65., 25.), "cancel", "Cancel").clicked() {
            return true;
        }
        if plate(ui, p.area(560., 443., 65., 25.), "ok", "Confirm build list").clicked() {
            *command = Some(PlayerCommand::ConfigureQueue {
                auto_build: self.auto_build,
                repeat: self.repeat,
                colony_id: colony.id,
                queue: self.queue.clone(),
            });
            // The caller leaves this screen only after simulation validation succeeds.
        }
        false
    }
}
