use super::{
    art::*,
    management::{PointerEnter, frame_dialog, label, metal_action},
};
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;

/// Extra width goes into the two offer columns. The center instruments, outer
/// bevels, and right-hand switch bank retain their authored scale.
struct Workstation {
    panel: Panel,
    extra: f32,
}
impl Workstation {
    const CUTS: [(f32, f32); 6] = [
        (0., -1.),
        (15., -1.),
        (170., 0.),
        (485., 0.),
        (624., 1.),
        (640., 1.),
    ];

    fn new(available: Rect) -> Self {
        let panel = Panel::scene_rect(available);
        let unit = panel.rect.width() / 640.;
        let extra = ((available.width() - panel.rect.width()) * 0.5).clamp(0., 110. * unit);
        Self { panel, extra }
    }

    fn screen_x(&self, x: f32) -> f32 {
        let right = Self::CUTS[1..]
            .partition_point(|cut| cut.0 < x)
            .min(Self::CUTS.len() - 2)
            + 1;
        let (a, b) = (Self::CUTS[right - 1], Self::CUTS[right]);
        self.panel.rect.left()
            + self.panel.rect.width() * x / 640.
            + self.extra * remap_clamp(x, a.0..=b.0, a.1..=b.1)
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let row = self.panel.area(x, y, w, h);
        Rect::from_x_y_ranges(self.screen_x(x)..=self.screen_x(x + w), row.y_range())
    }

    fn draw(&self, ui: &Ui, a: &Art, terrain: usize, colony: &Colony) {
        let bounds = self.panel.rect.expand2(vec2(self.extra, 0.));
        let painter = ui
            .painter()
            .with_clip_rect(bounds.intersect(ui.clip_rect()));
        let landscape =
            Rect::from_center_size(bounds.center(), vec2(bounds.width(), bounds.width() * 0.75));
        for texture in [&a.panels[&PanelArt::ColonySky], &a.landscapes[terrain]] {
            painter.image(texture.id(), landscape, UV, Color32::WHITE);
        }
        if super::colony::river::RiverBasin::applies(terrain) {
            a.river.paint(&painter, bounds, self.panel, colony);
        }
        painter.rect_filled(bounds, 0., Color32::from_rgba_unmultiplied(12, 14, 31, 227));
        for pair in Self::CUTS.windows(2) {
            let dest = self.area(pair[0].0, 0., pair[1].0 - pair[0].0, 480.);
            let uv = Rect::from_x_y_ranges(pair[0].0 / 640.0..=pair[1].0 / 640., 0.0..=1.);
            painter.image(
                a.panels[&PanelArt::Construction].id(),
                dest,
                uv,
                Color32::WHITE,
            );
        }
        a.chrome
            .workstation_plate(&painter, self.area(481., 319., 153., 154.));
    }
    fn switch(&self, rect: Rect) -> Rect {
        rect.translate(vec2(self.extra * 0.5, 0.))
    }
}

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
    warning: Option<String>,
    pub confirming: bool,
    pub choosing_design: bool,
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
            row: None,
            warning: None,
            confirming: false,
            choosing_design: false,
        }
    }
    pub fn published(&mut self, offer: DesignOffer) {
        // Only offers in this uncommitted queue follow the edited library entry.
        // A reservation already contains the exact fit the shipyard accepted.
        for item in &mut self.queue {
            if matches!(item, BuildItem::Design(old) if old.id == offer.id) {
                *item = BuildItem::Design(offer.clone());
            }
        }
        self.selected = Some(BuildItem::Design(offer));
    }
    fn pick_design(&mut self, ctx: &Context, c: &ContentRegistry, e: &Empire, a: &Art) {
        let modal = frame_dialog(ctx, a, "choose design", vec2(420., 365.), |ui, p| {
            label(
                ui,
                a,
                p.area(30., 23., 253., 21.),
                "Choose a blueprint",
                p.rect.height(),
                AMBER,
            );
            let mut rows = ui.new_child(UiBuilder::new().max_rect(p.area(35., 54., 243., 115.)));
            ScrollArea::vertical()
                .id_salt("blueprints")
                .show(&mut rows, |ui| {
                    for d in e.library.values().filter(|d| !d.retired) {
                        let fit = &d.current.fit;
                        let hull_name = &c.hulls()[&fit.hull].name;
                        let name = if fit.name == *hull_name {
                            fit.name.clone()
                        } else {
                            format!("{}  /  {hull_name}", fit.name)
                        };
                        let (row, hit) = ui.allocate_exact_size(
                            vec2(ui.available_width(), p.rect.height() / 16.),
                            Sense::click(),
                        );
                        if hit.hovered() || hit.has_focus() {
                            ui.painter()
                                .rect_filled(row, 0., Color32::from_white_alpha(25));
                        }
                        let hull = &c.hulls()[&fit.hull];
                        let livery = Art::livery(e.color_rgb);
                        let width = row.height() * 1.4;
                        fitted(
                            ui,
                            a.ship_variant(hull, livery, livery, fit.picture_variant),
                            Rect::from_min_size(row.min, vec2(width, row.height())),
                        );
                        a.text.body.paint_aligned(
                            ui.painter(),
                            Rect::from_min_max(row.min + vec2(width + 3., 0.), row.max),
                            &name,
                            row.height() * 0.84,
                            AMBER,
                            Align::Min,
                        );
                        if hit.activated() {
                            self.designer =
                                Some(super::designer::Designer::new(c, e, Some(d.current.id)));
                        }
                    }
                });
            if metal_action(ui, a, p.area(40., 177., 123., 24.), "New design", true).activated() {
                self.designer = Some(super::designer::Designer::new(c, e, None));
            }
            metal_action(ui, a, p.area(179., 177., 93., 24.), "Cancel", true).activated()
        });
        self.choosing_design = !(self.designer.is_some() || modal.inner || modal.should_close());
    }
    pub fn refresh_after_fleet_order(&mut self, colony: &Colony) {
        if self.original_queue != colony.build_queue {
            *self = Self::new(colony);
        }
    }
    pub fn cancel(&mut self) -> bool {
        self.warning = None;
        self.row.take().is_none()
    }
    fn remove(&mut self, index: usize, paid: bool) {
        if paid && index == 0 {
            self.warning = Some("The purchased project must stay at the head.".into());
        } else if let BuildItem::Reserved(r) = &self.queue[index]
            && r.veteran.is_some()
        {
            self.remove_refit = Some(r.ship);
            self.show_fleet_ops = true;
        } else {
            self.queue.remove(index);
            self.row = None;
        }
    }
    fn offer(&mut self, item: BuildItem, c: &ContentRegistry, paid: bool) {
        self.warning = None;
        self.selected = Some(item.clone());
        if let Some(i) = self.toggle_row(&item, c) {
            self.remove(i, paid);
        } else {
            let at = self.row.unwrap_or(self.queue.len());
            if paid && at == 0 {
                self.warning = Some("Insert after the purchased head.".into());
                return;
            }
            self.queue.insert(at, item);
            self.row = None;
        }
    }

    fn toggle_row(&self, item: &BuildItem, c: &ContentRegistry) -> Option<usize> {
        let toggle = match item {
            BuildItem::Building(_) | BuildItem::Site(..) => true,
            BuildItem::Project(id) => matches!(
                c.projects()[id].kind,
                ProjectKind::Housing | ProjectKind::TradeGoods
            ),
            _ => false,
        };
        self.queue.iter().position(|v| v == item).filter(|_| toggle)
    }
    fn slot(&mut self, index: usize, paid: bool) {
        self.warning = None;
        if paid && index == 0 {
            self.warning = Some("The purchased project must stay at the head.".into());
            return;
        }
        if let Some(from) = self.row {
            if from == index {
                self.remove(index, paid);
            } else {
                let item = self.queue.remove(from);
                // The original inserts at the destination's pre-removal index.
                self.queue.insert(index, item);
                self.row = None;
            }
        } else {
            self.selected = Some(self.queue[index].clone());
            self.row = Some(index);
        }
    }
    fn blocking(&self, c: &ContentRegistry) -> Option<&BuildItem> {
        self.queue
            .iter()
            .take(self.queue.len().saturating_sub(1))
            .find(|item| ongoing(c, item))
    }
    fn remove_blocking_pass(&mut self, c: &ContentRegistry) {
        let mut index = 0;
        while index < self.queue.len() && self.blocking(c).is_some() {
            if ongoing(c, &self.queue[index]) {
                self.queue.remove(index);
            }
            index += 1;
        }
        self.row = None;
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        command: &mut Option<PlayerCommand>,
        auto_delete: bool,
    ) -> bool {
        let colony = &g.colonies()[&self.colony];
        let e = &g.empires()[&colony.owner];
        if let Some(d) = &mut self.designer {
            if d.show(ui, c, e, a, self.colony, command) {
                self.designer = None;
            }
            return false;
        }
        let mut parent = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
        if self.choosing_design {
            parent.disable();
        }
        let ui = &mut parent;
        let planet = &g.planets()[&colony.planet_id];
        let station = Workstation::new(ui.max_rect());
        station.draw(
            ui,
            a,
            planet.climate as usize * 3 + planet.variant as usize % 3,
            colony,
        );
        let p = &station.panel;
        let (ships, mut buildings): (Vec<_>, Vec<_>) =
            g.offers(c, colony)
                .into_iter()
                .partition(|item| match item {
                    BuildItem::Ship(_) | BuildItem::Design(_) => true,
                    BuildItem::Project(k) => matches!(
                        c.projects()[k].kind,
                        ProjectKind::Freight | ProjectKind::Spy
                    ),
                    _ => false,
                });
        buildings.sort_by_key(|item| match item {
            BuildItem::Project(k) if c.projects()[k].kind == ProjectKind::TradeGoods => 0,
            BuildItem::Project(k) if c.projects()[k].kind == ProjectKind::Housing => 1,
            _ => 2,
        });
        let paid = colony.paid_work > 0;
        let row_height = p.area(0., 0., 1., 19.).height();
        let mut hovered = None;
        for (x, width, height, title, list) in [
            (12., 173., 449., "Buildings", buildings),
            (485., 139., 303., "Ships", ships),
        ] {
            let area = station.area(x, 18., width, height);
            ui.scope_builder(UiBuilder::new().id_salt(title).max_rect(area), |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        for item in list {
                            let name = match &item {
                                BuildItem::Site(_, site) => format!(
                                    "{} · orbit {}",
                                    item.label(c),
                                    g.planets()[site].orbit + 1
                                ),
                                _ => item.label(c).to_owned(),
                            };
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_height),
                                Sense::click(),
                            );
                            resp.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, &name)
                            });
                            if resp.hovered() || resp.has_focus() {
                                hovered = Some(item.clone());
                                ui.painter()
                                    .rect_filled(rect, 2., Color32::from_white_alpha(30));
                            }
                            a.text.emphasis.paint_aligned(
                                ui.painter(),
                                rect,
                                &name,
                                row_height * 0.83,
                                if self.queue.contains(&item) {
                                    Color32::LIGHT_YELLOW
                                } else {
                                    AMBER
                                },
                                Align::Min,
                            );
                            let resp = resp.hint(|| {
                                let toggle = self.toggle_row(&item, c);
                                let action = if paid && (toggle == Some(0) || self.row == Some(0)) {
                                    "The purchased project must stay first.".into()
                                } else if toggle.is_some() {
                                    "Click to remove it from the queue.".into()
                                } else if let Some(row) = self.row {
                                    format!("Click to insert at position {}.", row + 1)
                                } else {
                                    "Click to add it to the end of the queue.".into()
                                };
                                let cost = if ongoing(c, &item) {
                                    "Ongoing project".into()
                                } else {
                                    g.project_cost(c, colony, &item).map_or_else(
                                        |e| e.to_string(),
                                        |pp| format!("{pp} production points"),
                                    )
                                };
                                let design = if matches!(item, BuildItem::Design(_)) {
                                    " Right-click to edit its design."
                                } else {
                                    ""
                                };
                                format!("{name} · {cost}. {action}{design}")
                            });
                            if resp.secondary_clicked()
                                && let BuildItem::Design(o) = &item
                            {
                                self.selected = Some(item.clone());
                                self.designer =
                                    Some(super::designer::Designer::new(c, e, Some(o.id)));
                            } else if resp.clicked() {
                                self.offer(item, c, paid);
                            }
                        }
                    });
            });
        }
        let design = match &self.selected {
            Some(BuildItem::Design(o)) => Some(o.id),
            Some(BuildItem::Reserved(r)) => r.fitted.as_ref().and_then(|f| f.origin.map(|v| v.0)),
            _ => None,
        }
        .filter(|id| e.library.contains_key(id));
        if e.ship_rules == ShipRules::Tactical
            && let Some(id) = design
            && metal_action(ui, a, p.area(343., 265., 115., 23.), "Retire design", true).clicked()
        {
            *command = Some(PlayerCommand::RetireDesign {
                colony: colony.id,
                id,
                revision: e.library[&id].current.revision,
            });
        }
        let yields = match g.colony_yields(c, colony.id) {
            Ok(yields) => yields,
            Err(error) => {
                ui.colored_label(AMBER, error.to_string());
                return true;
            }
        };
        let production = yields.production;
        if let Some(item) = hovered.or_else(|| self.selected.clone()) {
            let name = item.label(c);
            let cost = g.project_cost(c, colony, &item).unwrap_or(0);
            if let Some(tex) = a.project(c, &item, e) {
                let size = tex.size_vec2();
                let bounds = p.area(203., 9., 82., 94.);
                let native = p.area(0., 0., size.x, size.y).size();
                let scale = (bounds.size() / native).min_elem().min(1.);
                picture(
                    ui,
                    tex,
                    Rect::from_center_size(p.area(244., 56., 0., 0.).min, native * scale),
                );
            }
            let line = |rect: Rect, text: &str| {
                a.text.emphasis.paint_aligned(
                    ui.painter(),
                    rect,
                    text,
                    rect.height() * 0.9,
                    AMBER,
                    Align::Min,
                )
            };
            line(p.area(306., 17., 157., 20.), name);
            line(p.area(306., 43., 156., 16.), &format!("Cost Here: {cost}"));
            let queued_row = self
                .row
                .filter(|&i| self.queue.get(i) == Some(&item))
                .or_else(|| self.queue.iter().position(|entry| entry == &item));
            let before = queued_row.unwrap_or(self.queue.len());
            let costs_ahead = self
                .queue
                .iter()
                .take(before)
                .map(|item| g.project_cost(c, colony, item).unwrap_or(0));
            let cost_ahead: i64 = costs_ahead.clone().map(i64::from).sum();
            let credited = (i64::from(colony.production_stored + colony.paid_work) - cost_ahead)
                .clamp(0, i64::from(cost));
            let eta = if self
                .queue
                .iter()
                .take(before)
                .any(|entry| ongoing(c, entry))
            {
                "Behind ongoing project".into()
            } else if ongoing(c, &item) {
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
            line(p.area(306., 60., 156., 16.), &format!("Build Time: {eta}"));
            if credited > 0 {
                line(
                    p.area(306., 77., 156., 16.),
                    &format!("Work completed: {credited}"),
                );
            }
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
                            yields.added_upkeep(g.effective_climate(colony), b)
                        )
                    })
                    .unwrap_or_default(),
                BuildItem::Design(_) => String::new(),
                BuildItem::Reserved(r) => r.veteran.as_ref().map_or_else(
                    || "Under construction".into(),
                    |ship| format!("Refitting {}", ship.name),
                ),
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
            let application = match &item {
                BuildItem::Building(k) | BuildItem::Site(k, _) => c.buildings()[k]
                    .requires_tech
                    .as_ref()
                    .and_then(|k| c.techs().get(k))
                    .and_then(|t| t.application),
                BuildItem::Project(k) => match c.projects()[k].kind {
                    ProjectKind::Spy => Some(166),
                    ProjectKind::Freight => Some(69),
                    _ => None,
                },
                _ => None,
            };
            let body = application
                .and_then(|i| a.help_topics.get(i as usize))
                .map_or(info.as_str(), String::as_str);
            let rect = p.area(207., 116., 251., 144.);
            let mut details = ui.new_child(UiBuilder::new().max_rect(rect));
            details.set_clip_rect(rect);
            details.style_mut().override_font_id =
                Some(FontId::proportional(p.area(0., 0., 1., 14.).height()));
            ScrollArea::vertical()
                .id_salt(("build description", name))
                .show(&mut details, |ui| super::management::reading(ui, a, body));
            if let Some(text) = &self.warning {
                let row = p.area(208., 237., 249., 20.);
                a.text.body.paint(
                    ui.painter(),
                    row,
                    text,
                    row.height() * 0.82,
                    Color32::LIGHT_RED,
                );
            } else if self.row.is_some() {
                let row = p.area(208., 237., 249., 20.);
                a.text.body.paint_plain(
                    ui.painter(),
                    row,
                    "Choose an offer or a queue slot.",
                    row.height() * 0.68,
                    MUTED,
                    Align::Center,
                );
            }
        }
        let heading = p.area(232., 308., 201., 16.);
        crate::lettering::header(
            ui.painter(),
            heading,
            &a.officer_labels[210].replace("%s", &colony.name),
            heading.height() * 0.87,
        );
        let mut chosen = None;
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("draft queue")
                .max_rect(p.area(207., 329., 251., 140.)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, item) in self.queue.iter().enumerate() {
                            let label = item.label(c);
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), p.area(0., 0., 1., 20.).height()),
                                Sense::click(),
                            );
                            resp.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, label)
                            });
                            if self.row == Some(i) || resp.has_focus() {
                                ui.painter().rect_stroke(
                                    rect,
                                    2.,
                                    Stroke::new(1_f32, AMBER),
                                    StrokeKind::Inside,
                                );
                            }
                            a.text.emphasis.paint(
                                ui.painter(),
                                rect,
                                label,
                                rect.height() * 0.76,
                                AMBER,
                            );
                            let help = match self.row {
                                _ if paid && i == 0 => "Purchased project. It must stay first.",
                                Some(from) if from == i => "Click again to remove this project.",
                                Some(_) => "Move the selected project to this position.",
                                None => "Click to select. Click again to remove, or click another slot to move it.",
                            };
                            if resp.on_hover_text(help).clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
            },
        );
        if let Some(i) = chosen {
            self.slot(i, paid);
        }
        let keyboard = ui.is_enabled() && !self.confirming && !ui.ctx().wants_keyboard_input();
        let mut accept = keyboard
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && !ui.memory(|m| m.focused().is_some());
        if keyboard && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::E)) {
            self.repeat = !self.repeat;
        }
        for (i, (x, y, label)) in [
            (493., 447., "Cancel"),
            (490., 342., "Auto Build"),
            (560., 447., "Accept"),
            (492., 379., "Refit"),
            (561., 379., "Design"),
            (503., 411., "Repeat Build"),
        ]
        .into_iter()
        .enumerate()
        {
            let size = a.yard_key_sizes[i];
            let rect = station.switch(p.area(x, y, size.x, size.y));
            if i == 3 && e.ship_rules == ShipRules::Strategic {
                continue;
            }
            let active = (i == 1 && self.auto_build) || (i == 5 && self.repeat);
            let help = match i {
                0 if self.row.is_some() => "Clear the selected queue slot.",
                0 => "Leave construction and discard these queue edits.",
                1 => auto_build_hint(self.auto_build),
                2 => "Apply this queue and its production settings to the colony.",
                3 => "Open the shipyard to review refits.",
                4 => "Review or create a ship design.",
                _ if self.repeat => "Stop adding completed projects back to the queue.",
                _ => "Add each completed project to the end of the queue if it can be built again.",
            };
            let resp = a.chrome.blank_key(ui, rect, help, label, active);
            if crate::chrome::released(&resp) {
                match i {
                    0 => return self.cancel(),
                    1 => self.auto_build = !self.auto_build,
                    2 => accept = true,
                    3 => self.show_fleet_ops = true,
                    4 if e.ship_rules == ShipRules::Tactical => self.choosing_design = true,
                    4 => {
                        self.designer = Some(super::designer::Designer::new(
                            c,
                            e,
                            design.or_else(|| {
                                e.library
                                    .values()
                                    .find(|d| !d.retired)
                                    .map(|d| d.current.id)
                            }),
                        ))
                    }
                    _ => self.repeat = !self.repeat,
                }
            }
        }
        if self.choosing_design {
            self.pick_design(ui.ctx(), c, e, a);
        }
        while accept && auto_delete && self.blocking(c).is_some() {
            self.remove_blocking_pass(c);
        }
        if accept && self.blocking(c).is_some() {
            self.confirming = true;
            accept = false;
        }
        if self.confirming
            && let Some(project) = self.blocking(c)
        {
            let lines = vec![
                project.label(c).to_owned(),
                "Later projects will wait indefinitely.".into(),
                "Remove blocking projects?".into(),
                "No keeps this queue.".into(),
            ];
            let (answer, dismissed) = super::accounts::quote(ui.ctx(), a, &lines, true);
            if let Some(remove) = answer {
                if remove {
                    self.remove_blocking_pass(c);
                }
                self.confirming = remove && self.blocking(c).is_some();
                accept = !self.confirming;
            } else if dismissed {
                self.confirming = false;
            }
        }
        if accept {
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

pub fn auto_build_hint(enabled: bool) -> &'static str {
    if enabled {
        "Turn off Auto Build. Queued projects stay in order. Choose the next project yourself when the queue is empty."
    } else {
        "Turn on Auto Build. The colony finishes queued projects, then chooses new work when the queue is empty."
    }
}

pub(crate) fn ongoing(c: &ContentRegistry, item: &BuildItem) -> bool {
    matches!(item,BuildItem::Project(id) if matches!(c.projects()[id].kind,ProjectKind::Housing|ProjectKind::TradeGoods))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widescreen_adds_offer_space_without_widening_switches_or_queue() {
        let station = Workstation::new(Rect::from_min_size(Pos2::ZERO, vec2(1600., 900.)));
        for (x, w) in [(12., 173.), (485., 139.)] {
            let native = station.panel.area(x, 18., w, 200.);
            assert!(
                (station.area(x, 18., w, 200.).width() - native.width() - station.extra).abs()
                    < 0.01
            );
        }
        let queue = station.panel.area(207., 329., 251., 140.);
        assert_eq!(station.area(207., 329., 251., 140.), queue);
        let accept = station.panel.area(560., 447., 60., 24.);
        assert_eq!(
            station.switch(accept).center().x - accept.center().x,
            station.extra * 0.5
        );
        assert_eq!(station.switch(accept).size(), accept.size());
    }
    #[test]
    fn destination_and_paid_head_survive_real_queue_gestures() {
        let c = ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
            .unwrap();
        let g = GameState::new_game(
            &c,
            GalaxyConfig {
                seed: 9,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let mut draft = Construction::new(&g.colonies()[&ColonyId(0)]);
        draft.queue.clear();
        let farm = BuildItem::Building("hydroponic_farm".into());
        let lab = BuildItem::Building("research_lab".into());
        let factory = BuildItem::Building("automated_factory".into());
        draft.offer(farm.clone(), &c, false);
        draft.offer(lab.clone(), &c, false);
        draft.slot(1, false);
        draft.offer(factory.clone(), &c, false);
        assert_eq!(draft.queue, [farm.clone(), factory.clone(), lab.clone()]);
        draft.slot(0, false);
        draft.slot(2, false);
        assert_eq!(draft.queue, [factory.clone(), lab.clone(), farm.clone()]);
        draft.slot(1, true);
        assert!(!draft.cancel());
        draft.offer(factory.clone(), &c, true);
        assert!(draft.warning.is_some());
        assert_eq!(draft.queue, [factory.clone(), lab.clone(), farm.clone()]);
        draft.offer(lab, &c, true);
        draft.offer(BuildItem::Project("housing".into()), &c, true);
        draft.slot(1, true);
        draft.slot(2, true);
        assert!(draft.blocking(&c).is_some());
        draft.remove_blocking_pass(&c);
        assert_eq!(draft.queue, [factory, farm]);
    }
}
