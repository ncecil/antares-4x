use super::art::*;
use crate::hints::HoverHint;
use antares_sim::*;
use eframe::egui::*;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Sort {
    #[default]
    World,
    Population,
    Food,
    Production,
    Science,
    Project,
    Income,
    Shortage,
}
#[derive(Default)]
pub struct Colonies {
    sort: Sort,
    pub selected: Option<ColonyId>,
    hand: Vec<(ColonyId, ResidentId)>,
    first: usize,
    order: Vec<ColonyId>,
    reveal: bool,
    pub dialog: Option<FreightDialog>,
    scrap: u32,
}
pub enum FreightDialog {
    Transfer {
        source: ColonyId,
        resident: ResidentId,
        destination: Option<ColonyId>,
        job: Option<Job>,
    },
    Scrap(u32),
}
pub enum Action {
    Back,
    Surface(ColonyId),
    Queue(ColonyId),
    Accounts(ColonyId),
}
const SORTS: [(Sort, &str, f32); 7] = [
    (Sort::World, "Name", 89.),
    (Sort::Population, "Population", 140.),
    (Sort::Food, "Food", 219.),
    (Sort::Production, "Industry", 262.),
    (Sort::Science, "Science", 326.),
    (Sort::Project, "Producing", 393.),
    (Sort::Income, "BC", 480.),
];
fn key(
    ui: &mut Ui,
    a: &Art,
    p: Panel,
    entry: usize,
    xy: [f32; 2],
    label: &str,
    selected: bool,
) -> Response {
    let art = &a.summary_keys[entry - 1];
    let [w, h] = art[0].size();
    let rect = p.area(xy[0], xy[1], w as f32, h as f32);
    let hit = plate(ui, rect, entry, label);
    if matches!(entry, 2 | 3) {
        crate::chrome::keys::pictogram(
            ui.painter(),
            rect,
            &hit,
            &art[usize::from(hit.is_pointer_button_down_on())],
            Color32::WHITE,
            false,
        );
    } else {
        crate::chrome::keys::response(ui.painter(), rect, &hit, label, selected);
    }
    if hit.has_focus() {
        ui.painter()
            .rect_stroke(rect, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    hit.on_hover_text(label)
}
fn product_key<'a>(col: &'a Colony, c: &'a ContentRegistry) -> (i64, &'a str) {
    let Some(item) = col.build_queue.first() else {
        return (-1, "");
    };
    let hull_rank = |hull: &str| {
        10000
            + c.equipment
                .classes
                .iter()
                .position(|class| class.id == hull)
                .map_or(0, |n| n as i64)
    };
    let rank = match item {
        BuildItem::Building(k) => 10 + i64::from(c.buildings()[k].cost),
        BuildItem::Reserved(r) => hull_rank(&r.hull),
        BuildItem::Design(d) => hull_rank(&d.hull),
        BuildItem::Ship(k) => hull_rank(&c.hulls()[k].hull_class),
        BuildItem::Project(k) => match c.projects()[k].kind {
            ProjectKind::Freight => 9999,
            ProjectKind::Housing | ProjectKind::TradeGoods => -2,
            _ => -1,
        },
        BuildItem::Site(_, _) => 0,
    };
    (rank, item.label(c))
}
impl Colonies {
    pub fn cancel_hand(&mut self) -> bool {
        !std::mem::take(&mut self.hand).is_empty()
    }
    pub fn focus_food(&mut self) {
        self.sort = Sort::Shortage;
        self.first = 0;
        self.selected = None;
        self.reveal = true;
    }
    pub fn focus_row(&mut self, id: ColonyId) {
        self.selected = Some(id);
        self.reveal = true;
    }
    pub fn transport(
        &mut self,
        source: ColonyId,
        resident: ResidentId,
        destination: Option<ColonyId>,
    ) {
        self.dialog = Some(FreightDialog::Transfer {
            source,
            resident,
            destination,
            job: None,
        });
    }
    fn rows(&mut self, g: &GameState, c: &ContentRegistry, f: &EmpireForecast) -> Vec<ColonyId> {
        self.order.retain(|id| f.colonies.contains_key(id));
        let existing: std::collections::BTreeSet<_> = self.order.iter().copied().collect();
        self.order.extend(
            f.colonies
                .keys()
                .filter(|id| !existing.contains(*id))
                .copied(),
        );
        self.order.sort_by(|a, b| {
            let (ca, cb) = (&g.colonies()[a], &g.colonies()[b]);
            let (ya, yb) = (&f.colonies[a], &f.colonies[b]);
            match self.sort {
                Sort::World => ca
                    .name
                    .to_ascii_lowercase()
                    .cmp(&cb.name.to_ascii_lowercase()),
                Sort::Population => cb.population().cmp(&ca.population()),
                Sort::Food => yb.food_net.cmp(&ya.food_net),
                Sort::Shortage => ya.food_net.cmp(&yb.food_net),
                Sort::Production => yb.production.cmp(&ya.production),
                Sort::Science => yb.research.cmp(&ya.research),
                Sort::Income => {
                    (yb.gross_income - yb.maintenance).cmp(&(ya.gross_income - ya.maintenance))
                }
                Sort::Project => product_key(cb, c).cmp(&product_key(ca, c)).then_with(|| {
                    ya.turns_to_build_front
                        .unwrap_or(u32::MAX)
                        .cmp(&yb.turns_to_build_front.unwrap_or(u32::MAX))
                }),
            }
        });
        self.order.clone()
    }
    fn send_selected(&mut self, destination: ColonyId, job: Option<Job>) {
        if let Some(&(source, resident)) = self.hand.first() {
            self.dialog = Some(FreightDialog::Transfer {
                source,
                resident,
                destination: Some(destination),
                job,
            });
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        command: &mut Option<PlayerCommand>,
    ) -> Option<Action> {
        let owner = g.player_empire();
        let Ok(f) = g.forecast(c, owner) else {
            ui.label("Colony accounts unavailable");
            return None;
        };
        let p = Panel::scene(ui);
        a.panel(ui, PanelArt::ColonySummary, p.rect);
        let pale = Color32::from_rgb(197, 201, 243);
        let mut action = None;
        let rows = self.rows(g, c, &f);
        let max = rows.len().saturating_sub(10);
        if self.reveal {
            if self.selected.is_none() {
                self.selected = rows.first().copied();
            }
            if let Some(i) = rows.iter().position(|id| Some(*id) == self.selected)
                && !(self.first..self.first + 10).contains(&i)
            {
                self.first = i;
            }
            self.reveal = false;
        }
        self.first = self.first.min(max);
        self.hand.retain(|(id, r)| {
            g.colonies()
                .get(id)
                .is_some_and(|col| col.residents.iter().any(|person| person.id == *r))
        });
        if ui.input(|i| i.pointer.secondary_clicked()) {
            self.hand.clear();
        }
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        let vertical = if wheel > 0. || ui.input(|i| i.key_pressed(Key::ArrowUp)) {
            -1
        } else if wheel < 0. || ui.input(|i| i.key_pressed(Key::ArrowDown)) {
            1
        } else {
            0
        };
        if self.dialog.is_none() {
            self.first = self.first.saturating_add_signed(vertical).min(max);
        }
        let paint = ui.painter().clone();
        let text = |x, y, w, h, s: &str, color| {
            let r = p.area(x, y, w, h);
            a.text
                .body
                .paint_aligned(&paint, r, s, r.height() * 0.84, color, Align::Min);
        };
        if key(ui, a, p, 2, [619., 15.], "Previous row", false).clicked() {
            self.first = self.first.saturating_sub(1);
        }
        if key(ui, a, p, 3, [619., 316.], "Next row", false).clicked() {
            self.first = (self.first + 1).min(max);
        }
        if rows.len() >= 10 {
            let track = p.area(619., 38., 10., 276.);
            let hit = ui.interact(
                track,
                ui.id().with("colony scroll"),
                Sense::click_and_drag(),
            );
            let height = track.height() * 10. / rows.len() as f32;
            if let Some(pos) = hit.interact_pointer_pos()
                && max > 0
                && (hit.dragged() || hit.clicked())
            {
                self.first = (((pos.y - track.top() - height / 2.) / (track.height() - height))
                    .clamp(0., 1.)
                    * max as f32)
                    .round() as usize;
            }
            let y = track.top() + self.first as f32 / rows.len() as f32 * track.height();
            paint.rect_filled(
                Rect::from_min_size(pos2(track.left() + 2., y), vec2(track.width() - 4., height)),
                2.,
                Color32::GRAY,
            );
        }
        for (i, (sort, label, x)) in SORTS.into_iter().enumerate() {
            if key(ui, a, p, 4 + i, [x, 446.], label, self.sort == sort).clicked() {
                self.sort = sort;
                self.first = 0;
            }
        }
        if key(ui, a, p, 1, [531., 445.], "Return", false).clicked() {
            self.hand.clear();
            action = Some(Action::Back);
        }
        let held = self.hand.clone();
        let released =
            ui.input(|i| i.pointer.primary_released()) && ui.ctx().drag_stopped_id().is_some();
        let dropped = |r: Rect| released && pointer.is_some_and(|pos| r.contains(pos));
        let mut scanned = None;
        let mut landed = false;
        for (row, &id) in rows.iter().skip(self.first).take(10).enumerate() {
            let col = &g.colonies()[&id];
            let y = &f.colonies[&id];
            let top = 35. + row as f32 * 31.;
            if pointer.is_some_and(|q| p.area(10., top, 607., 30.).contains(q)) {
                scanned = Some(id);
            }
            let name = p.area(10., top, 89., 29.);
            let hit = plate(ui, name, ("name", id), &col.name)
                .hint(|| format!("Click to visit {} and manage its workforce.", col.name));
            text(
                12.,
                top + 1.,
                85.,
                13.,
                &if col.name == g.planet_name(col.planet_id, true) {
                    g.planet_name(col.planet_id, false)
                } else {
                    col.name.clone()
                },
                if self.selected == Some(id) {
                    AMBER
                } else {
                    pale
                },
            );
            let incoming = g.incoming_eta(c, owner, col.star_id);
            let status = if let Some(eta) = incoming {
                format!("Incoming {eta}t")
            } else if col.blockaded {
                "Blockade".into()
            } else {
                String::new()
            };
            text(
                12.,
                top + 15.,
                85.,
                11.,
                &status,
                if incoming.is_some() || col.blockaded {
                    AMBER
                } else {
                    pale
                },
            );
            if hit.clicked() || dropped(name) {
                landed = true;
                self.selected = Some(id);
                match held.first() {
                    Some((source, _)) if *source == id => self.hand.clear(),
                    Some(_) => self.send_selected(id, None),
                    None => action = Some(Action::Surface(id)),
                }
            }
            for (i, (x, w)) in [(101., 133.), (236., 140.), (378., 131.)]
                .into_iter()
                .enumerate()
            {
                let job = Job::ALL[i];
                let field = p.area(x, top, w, 29.);
                let people: Vec<_> = col.residents.iter().filter(|r| r.job == job).collect();
                let portrait = p.area(x, top, 21., 22.).height().min(field.width());
                let step = if people.len() <= 1 {
                    portrait
                } else {
                    portrait.min((field.width() - portrait) / (people.len() - 1) as f32)
                };
                for (n, r) in people.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        pos2(
                            field.left() + n as f32 * step,
                            field.center().y - portrait / 2.,
                        ),
                        Vec2::splat(portrait),
                    );
                    if let Some(t) = Art::citizen(&a.citizens, &a.mod_portraits, c, &r.species, i) {
                        fitted(ui, t, rect);
                    } else {
                        a.text.body.paint_plain(
                            ui.painter(),
                            rect,
                            who(r),
                            rect.height() * 0.74,
                            pale,
                            Align::Center,
                        );
                    }
                    if held.contains(&(id, r.id)) {
                        paint.rect_stroke(rect, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
                    }
                }
                if people.is_empty() && job == Job::Farmer && !g.farmland(c, col).unwrap_or(false) {
                    text(x + 3., top + 2., w - 6., 14., "No farming", pale);
                }
                let value = match job {
                    Job::Farmer => format!("{:+} food", y.food_net),
                    Job::Worker => format!("{} PP", y.production),
                    Job::Scientist => format!("{} RP", y.research),
                };
                let label = format!(
                    "{} · {job:?} · {} residents · {value}",
                    col.name,
                    people.len()
                );
                let hit = ui
                    .interact(field, ui.id().with((id, i)), Sense::click_and_drag())
                    .on_hover_text(&label);
                hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
                if hit.has_focus() {
                    paint.rect_stroke(field, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
                }
                if held.is_empty() {
                    if (hit.clicked() || hit.drag_started()) && !people.is_empty() {
                        let pos = ui
                            .input(|i| i.pointer.press_origin())
                            .or(hit.interact_pointer_pos())
                            .unwrap_or(field.min);
                        let n = (((pos.x - field.left()) / step.max(0.01)).floor() as usize)
                            .min(people.len() - 1);
                        let end = if ui.input(|i| i.modifiers.shift) {
                            n + 1
                        } else {
                            people.len()
                        };
                        self.hand = people[n..end]
                            .iter()
                            .filter(|r| {
                                r.species == people[n].species
                                    && r.conquered == people[n].conquered
                                    && r.specialty == people[n].specialty
                            })
                            .map(|r| (id, r.id))
                            .collect();
                        self.selected = Some(id);
                    }
                } else if hit.clicked() || dropped(field) {
                    landed = true;
                    self.selected = Some(id);
                    if held[0].0 == id {
                        *command = Some(PlayerCommand::AssignResidents {
                            colony_id: id,
                            residents: held.iter().map(|(_, r)| *r).collect(),
                            job,
                        });
                        if held.iter().all(|(_, pid)| {
                            col.residents
                                .iter()
                                .find(|r| r.id == *pid)
                                .is_some_and(|r| g.check_assignment(c, col, r, job).is_ok())
                        }) {
                            self.hand.clear();
                        }
                    } else {
                        self.send_selected(id, Some(job));
                    }
                }
            }
            let item = col.build_queue.first().map_or("Idle", |v| v.label(c));
            let eta = y
                .turns_to_build_front
                .map_or_else(|| "—".into(), |e| format!("{e}t"));
            text(513., top + 1., 84., 14., item, pale);
            text(
                513.,
                top + 15.,
                84.,
                11.,
                &format!("{}{}", if col.paid_work > 0 { "Paid · " } else { "" }, eta),
                pale,
            );
            if plate(ui, p.area(511., top, 87., 29.), ("queue", id), item)
                .on_hover_text(format!(
                    "Open the construction queue for {}. Current project: {item}.",
                    col.name
                ))
                .clicked()
            {
                self.selected = Some(id);
                self.hand.clear();
                action = Some(Action::Queue(id));
            }
            let coin = p.area(599., top, 18., 28.);
            let hit = plate(ui, coin, ("buy", id), "Buy production");
            let quote = g.buy_quote(c, id);
            if quote
                .as_ref()
                .is_ok_and(|(_, price)| *price <= g.empires()[&owner].treasury)
                || col.paid_work > 0
            {
                crate::chrome::keys::pictogram(
                    ui.painter(),
                    coin,
                    &hit,
                    &a.summary_keys[10 + row]
                        [usize::from(col.paid_work > 0 || hit.is_pointer_button_down_on())],
                    Color32::WHITE,
                    col.paid_work > 0,
                );
            }
            if hit
                .hint(|| {
                    super::accounts::purchase_hint(c, col, g.empires()[&owner].treasury, &quote)
                })
                .clicked()
            {
                self.selected = Some(id);
                self.hand.clear();
                action = Some(Action::Accounts(id));
            }
        }
        if released && !landed && !held.is_empty() {
            self.hand.clear();
        }
        if let Some(id) = scanned
            .or(self.selected)
            .filter(|id| f.colonies.contains_key(id))
            .or_else(|| rows.first().copied())
        {
            let col = &g.colonies()[&id];
            let y = &f.colonies[&id];
            let planet = &g.planets()[&col.planet_id];
            for (i, s) in [
                col.name.clone(),
                format!("{:?} {:?}", planet.size, g.effective_climate(col)),
                format!("{:?} gravity", planet.gravity),
                format!(
                    "{} minerals",
                    super::inspector::mineral_label(planet.richness)
                ),
                format!("Pop {} / {}", col.population(), y.max_population),
                format!("Growth {:+}k", y.growth.values().sum::<i32>()),
            ]
            .into_iter()
            .enumerate()
            {
                text(11., 349. + 14. * i as f32, 84., 13., &s, pale);
            }
            for kind in 0..4 {
                let field = p.area(106., 349. + kind as f32 * 18., 260., 17.);
                super::colony::resource_icons(ui, a, field, kind, y);
            }
            let map = p.area(380., 349., 128., 91.).shrink(5.);
            let extent = Vec2::from(g.galaxy_dimensions()).max(Vec2::splat(1.));
            for s in g.stars().values() {
                let q = map.min + Vec2::from(s.position) / extent * map.size();
                let here = s.id == col.star_id;
                paint.circle_filled(
                    q,
                    if here { 3.5 } else { 1.3 },
                    if here { AMBER } else { Color32::GRAY },
                );
            }
            text(382., 426., 124., 13., &g.stars()[&col.star_id].name, AMBER);
            if let Some(&(src, r)) = held.first() {
                text(
                    104.,
                    402.,
                    267.,
                    17.,
                    &format!(
                        "Holding {} · {} #{}",
                        held.len(),
                        g.colonies()[&src].name,
                        r.0
                    ),
                    AMBER,
                );
            }
        }
        let pop: u32 = rows.iter().map(|id| g.colonies()[id].population()).sum();
        if let Ok(s) = g.empire_summary(c, owner) {
            for (i, v) in [
                format!("Reserve {} BC", s.treasury),
                format!("Income {:+}", s.net_income),
                format!("Population {pop}"),
                format!("Freighters {} / {}", f.free, g.empires()[&owner].freight),
                format!("Food {:+}", s.food_net),
                format!("Research {}", s.research_per_turn),
            ]
            .iter()
            .enumerate()
            {
                text(517., 349. + 14. * i as f32, 105., 13., v, pale);
            }
        }
        let spare = g.empires()[&owner].freight.saturating_sub(f.reserved);
        // Remaster shortcuts live on the accounts field so the installed sort strip stays clear.
        ui.interact(
            p.area(101., 346., 273., 96.),
            ui.id().with("colony accounts menu"),
            Sense::click(),
        )
        .context_menu(|ui| {
            if crate::management::button(ui, "Show food shortages", true).clicked() {
                self.focus_food();
                ui.close_menu();
            }
            self.scrap = self.scrap.clamp(1, spare.max(1));
            ui.add_enabled(
                spare > 0,
                DragValue::new(&mut self.scrap)
                    .range(1..=spare.max(1))
                    .prefix("Freighters: "),
            );
            if crate::management::button(ui, "Scrap freight", spare > 0).clicked() {
                self.dialog = Some(FreightDialog::Scrap(self.scrap));
                ui.close_menu();
            }
            if crate::management::button(ui, "End turn", true).clicked() {
                self.hand.clear();
                *command = Some(PlayerCommand::EndTurn);
                ui.close_menu();
            }
        });
        if self.dialog.is_none()
            && let Some(&(src, id)) = self.hand.first()
            && let Some(pos) = pointer
            && let Some(r) = g.colonies()[&src].residents.iter().find(|r| r.id == id)
            && let Some(t) =
                Art::citizen(&a.citizens, &a.mod_portraits, c, &r.species, r.job as usize)
        {
            let rect = Rect::from_min_size(pos + vec2(10., 12.), vec2(24., 24.));
            fitted(ui, t, rect);
        }
        action
    }
    pub fn confirm(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        art: &Art,
        command: &mut Option<PlayerCommand>,
    ) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let opened = crate::management::frame_dialog(
            ctx,
            art,
            "freight order",
            vec2(600., 390.),
            |ui, p| {
                let (title, prompt) = match dialog {
                    FreightDialog::Scrap(units) => {
                        ("Scrap freight", format!("Remove {units} freight units?"))
                    }
                    FreightDialog::Transfer {
                        source,
                        destination,
                        ..
                    } => (
                        "Transport resident",
                        format!(
                            "Send from {} to {}?",
                            g.colonies()[source].name,
                            destination
                                .map_or("another colony", |id| g.colonies()[&id].name.as_str())
                        ),
                    ),
                };
                art.text.emphasis.paint(
                    ui.painter(),
                    p.area(37., 30., 239., 18.),
                    title,
                    p.rect.height() * 0.057,
                    AMBER,
                );
                art.text.emphasis.paint(
                    ui.painter(),
                    p.area(36., 50., 241., 17.),
                    &prompt,
                    p.rect.height() * 0.046,
                    Color32::WHITE,
                );
                let area = p.area(37., 70., 239., 99.);
                let mut panel = ui.new_child(UiBuilder::new().max_rect(area));
                panel.set_clip_rect(area);
                let order = ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(&mut panel, |ui| {
                        ui.vertical_centered(|ui| {
                            freight_quote(ui, art, g, c, dialog, self.hand.is_empty())
                        })
                        .inner
                    })
                    .inner;
                let mut yes = false;
                let mut no = false;
                for (i, x) in [74., 184.].into_iter().enumerate() {
                    let r = p.area(x, 185., 54., 24.);
                    let mut button =
                        ui.new_child(UiBuilder::new().id_salt(("freight answer", i)).max_rect(r));
                    if i == 0 && order.is_none() {
                        button.disable();
                    }
                    if crate::console::face(
                        &mut button,
                        r,
                        r,
                        &art.answer_keys[i],
                        if i == 0 { "Yes" } else { "No" },
                    )
                    .clicked()
                    {
                        if i == 0 {
                            yes = true;
                        } else {
                            no = true;
                        }
                    }
                }
                if order.is_some() && (yes || ui.input(|i| i.key_pressed(Key::Y))) {
                    *command = order;
                    true
                } else {
                    no || ui.input(|i| i.key_pressed(Key::N))
                }
            },
        );
        if opened.inner || opened.should_close() {
            let mut next = None;
            if command.is_some()
                && let FreightDialog::Transfer {
                    source,
                    resident,
                    destination,
                    job,
                } = dialog
                && self.hand.first() == Some(&(*source, *resident))
            {
                self.hand.remove(0);
                if let Some(&(source, resident)) = self.hand.first() {
                    next = Some(FreightDialog::Transfer {
                        source,
                        resident,
                        destination: *destination,
                        job: *job,
                    });
                }
            }
            self.dialog = next;
        }
    }
}
fn freight_quote(
    ui: &mut Ui,
    a: &Art,
    g: &GameState,
    c: &ContentRegistry,
    dialog: &mut FreightDialog,
    choose_target: bool,
) -> Option<PlayerCommand> {
    let owner = g.player_empire();
    let order = match dialog {
        FreightDialog::Scrap(units) => PlayerCommand::ScrapFreight { units: *units },
        FreightDialog::Transfer {
            source,
            resident,
            destination,
            job,
        } => {
            let from = &g.colonies()[source];
            let Some(person) = from.residents.iter().find(|r| r.id == *resident) else {
                ui.label("This resident has left the source colony.");
                return None;
            };
            let caption = format!("{} · {:?}", who(person), job.unwrap_or(person.job));
            crate::management::reading(ui, a, &caption);
            if choose_target {
                let current =
                    destination.map_or("Choose a colony", |id| g.colonies()[&id].name.as_str());
                crate::management::choice_menu(ui, a, "transfer destination", current, |ui| {
                    for d in g.colonies().values().filter(|d| {
                        d.owner == owner && d.id != *source && !d.outpost && !d.residents.is_empty()
                    }) {
                        if crate::management::action_key(ui, a, &d.name, true).clicked() {
                            *destination = Some(d.id);
                        }
                    }
                });
            }
            let target = (*destination)?;
            let terms = match g.transfer_terms(c, owner, *source, *resident, target) {
                Ok(terms) => terms,
                Err(e) => {
                    ui.colored_label(AMBER, e.to_string());
                    return None;
                }
            };
            let travel = if terms.eta == 0 {
                "Same system · immediate employment".into()
            } else {
                format!("{} turns in transit · 5 freight reserved", terms.eta)
            };
            crate::management::reading(ui, a, &travel);
            for (risk, warning) in [
                (
                    terms.over_capacity,
                    "At capacity · the settler may be lost.",
                ),
                (
                    terms.time_anomaly,
                    "The time anomaly must clear before landing.",
                ),
                (terms.blockaded, "A blockade could prevent arrival."),
            ] {
                if risk {
                    crate::management::reading(ui, a, warning);
                }
            }
            match *job {
                Some(job) => PlayerCommand::TransferToJob {
                    source: *source,
                    resident: *resident,
                    destination: target,
                    job,
                    accept_loss: terms.at_risk,
                },
                None => PlayerCommand::Transfer {
                    source: *source,
                    resident: *resident,
                    destination: target,
                    accept_loss: terms.at_risk,
                },
            }
        }
    };
    let mut preview = g.clone();
    let projected = preview
        .apply_command(c, owner, order.clone())
        .and_then(|_| Ok((g.forecast(c, owner)?, preview.forecast(c, owner)?)));
    match projected {
        Ok((before, after)) => {
            ui.separator();
            crate::management::reading(
                ui,
                a,
                &format!(
                    "Food deliveries: {} to {}. Available freight: {} to {}.",
                    before.shipped, after.shipped, before.free, after.free
                ),
            );
            for (id, y) in &after.colonies {
                let old = &before.colonies[id];
                if (y.imports, y.food_net, y.production, y.research)
                    != (old.imports, old.food_net, old.production, old.research)
                {
                    let unmet = (-y.food_net).max(0);
                    let growth = y.growth.values().sum::<i32>();
                    crate::management::reading(
                        ui,
                        a,
                        &format!(
                            "{}: {} to {} imports, {unmet} unmet food, {} production, {} research, growth {growth:+}k",
                            g.colonies()[id].name,
                            old.imports,
                            y.imports,
                            y.production,
                            y.research
                        ),
                    );
                }
            }
            Some(order)
        }
        Err(e) => {
            ui.colored_label(AMBER, e.to_string());
            None
        }
    }
}
fn who(r: &Resident) -> &str {
    match &r.species {
        Species::Stock(id) => id,
        Species::Native => "Native",
        Species::Android => "Android",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorting_after_pick_keeps_resident_and_destination() {
        let content =
            ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
                .unwrap();
        let mut g = GameState::found_empire(
            &content,
            GalaxyConfig {
                seed: 4,
                size_id: "small".into(),
                empire_count: 4,
                player_race_id: "human".into(),
            },
            Civilization::Average,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap();
        let owner = g.player_empire();
        let source = ColonyId(0);
        let home = g.colonies()[&source].star_id;
        let p = g
            .planets()
            .values()
            .find(|p| {
                p.star_id != home
                    && p.colony_id.is_none()
                    && p.body == Body::Planet
                    && g.is_star_in_fuel_range(&content, owner, FleetId(1), p.star_id)
            })
            .unwrap()
            .clone();
        let order = |g: &mut GameState, cmd| g.apply_command(&content, owner, cmd).unwrap();
        order(
            &mut g,
            PlayerCommand::SetBuildQueue {
                colony_id: source,
                queue: vec![BuildItem::Project("freighter_fleet".into())],
            },
        );
        order(
            &mut g,
            PlayerCommand::MoveFleet {
                fleet_id: FleetId(1),
                destination: p.star_id,
            },
        );
        while g.fleets()[&FleetId(1)].location != FleetLocation::Orbiting(p.star_id) {
            order(&mut g, PlayerCommand::EndTurn);
        }
        order(
            &mut g,
            PlayerCommand::ColonizePlanet {
                fleet_id: FleetId(1),
                planet_id: p.id,
            },
        );
        let destination = g.planets()[&p.id].colony_id.unwrap();
        while g.empires()[&owner].freight < 5 {
            order(&mut g, PlayerCommand::EndTurn);
        }
        let n = g.colonies()[&source].population();
        order(
            &mut g,
            PlayerCommand::SetPopulationJobs {
                colony_id: source,
                farmers: 0,
                workers: 0,
                scientists: n,
            },
        );
        let local = g.colonies()[&destination].residents[0].id;
        order(
            &mut g,
            PlayerCommand::AssignResident {
                colony_id: destination,
                resident_id: local,
                job: Job::Worker,
            },
        );
        let resident = g.colonies()[&source].residents[0].id;
        let mut list = Colonies {
            hand: vec![(source, resident)],
            ..Default::default()
        };
        let forecast = g.forecast(&content, owner).unwrap();
        let by_name = list.rows(&g, &content, &forecast);
        list.sort = Sort::Production;
        let by_rate = list.rows(&g, &content, &forecast);
        assert_ne!(by_name, by_rate);
        list.send_selected(destination, Some(Job::Worker));
        let Some(FreightDialog::Transfer {
            source: from,
            resident: person,
            destination: Some(to),
            job: Some(job),
        }) = list.dialog
        else {
            panic!("missing order")
        };
        order(
            &mut g,
            PlayerCommand::TransferToJob {
                job,
                source: from,
                resident: person,
                destination: to,
                accept_loss: true,
            },
        );
        let passenger = &g.settlers()[0];
        assert_eq!(passenger.resident.job, Job::Worker);
        assert_eq!(
            (
                passenger.source,
                passenger.resident.id,
                passenger.destination
            ),
            (source, resident, destination)
        );
    }
}
