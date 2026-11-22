use super::{art::*, colony::details};
use antares_sim::*;
use eframe::egui::*;

pub struct Construction {
    pub colony: ColonyId,
    queue: Vec<BuildItem>,
    selected: Option<BuildItem>,
    row: Option<usize>,
}
impl Construction {
    pub fn new(colony: &Colony) -> Self {
        Self {
            colony: colony.id,
            selected: colony.build_queue.first().cloned(),
            queue: colony.build_queue.clone(),
            row: (!colony.build_queue.is_empty()).then_some(0),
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
        let known = &g.empires()[&colony.owner].known_techs;
        let unlocked = |tech: &Option<String>| tech.as_ref().is_none_or(|id| known.contains(id));
        let buildings = c
            .buildings()
            .values()
            .filter(|b| unlocked(&b.requires_tech) && !colony.buildings.contains(&b.id))
            .map(|b| BuildItem::Building(b.id.clone()))
            .chain(
                c.projects()
                    .values()
                    .map(|p| BuildItem::Project(p.id.clone())),
            );
        let ships = c
            .hulls()
            .values()
            .filter(|h| unlocked(&h.requires_tech))
            .map(|h| BuildItem::Ship(h.id.clone()));
        for (x, width, height, title, list) in [
            (7., 178., 447., "Buildings", buildings.collect::<Vec<_>>()),
            (480., 150., 283., "Ships", ships.collect()),
        ] {
            p.text(ui, p.area(x, 6., width, 22.), title, 15., AMBER);
            let area = p.area(x, 32., width, height - 28.);
            ui.scope_builder(UiBuilder::new().id_salt(title).max_rect(area), |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    if list.is_empty() {
                        ui.weak("No available projects");
                    }
                    for item in list {
                        let name = details(c, &item).0;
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
            let (name, cost) = details(c, &item);
            if let Some(tex) = a.project(c, &item) {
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
                BuildItem::Ship(_) | BuildItem::Project(_) => None,
            });
            let before = queued_row.unwrap_or(self.queue.len());
            let costs_ahead = self
                .queue
                .iter()
                .take(before)
                .map(|item| details(c, item).1);
            let cost_ahead: i64 = costs_ahead.clone().map(i64::from).sum();
            let credited =
                (i64::from(colony.production_stored) - cost_ahead).clamp(0, i64::from(cost));
            let eta = if cost == 0 {
                "Ongoing".into()
            } else {
                match construction_turns(
                    costs_ahead.chain([cost]),
                    colony.production_stored,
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
                    ProjectKind::Freight => format!("Adds {} freighters", c.projects()[id].units),
                    ProjectKind::Housing => "Industry accelerates population growth".into(),
                },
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
                BuildItem::Ship(id) => c
                    .hulls()
                    .get(id)
                    .and_then(|h| g.hull_movement(c, colony.owner, h).ok())
                    .map(|(speed, range)| {
                        format!("Speed   {} pc / turn     ·     Range   {} pc", speed, range)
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
                self.queue.remove(i);
                self.row = None;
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
        if plate(ui, p.area(491., 443., 65., 25.), "cancel", "Cancel").clicked() {
            return true;
        }
        if plate(ui, p.area(560., 443., 65., 25.), "ok", "Confirm build list").clicked() {
            *command = Some(PlayerCommand::SetBuildQueue {
                colony_id: colony.id,
                queue: self.queue.clone(),
            });
            // The caller leaves this screen only after simulation validation succeeds.
        }
        false
    }
}
