use crate::{art::*, hints::HoverHint, info_library::Library, management::*};
use antares_sim::*;
use eframe::egui::*;
use std::collections::VecDeque;

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Statistics,
    History,
    Summary,
    Reference,
    Technology,
}
#[derive(Default)]
pub struct Info {
    pub open: bool,
    tab: Tab,
    mask: u8,
    table: bool,
    library: Library,
    help: Option<usize>,
    stats_page: usize,
}
const METRICS: [&str; 4] = ["Population", "Buildings", "Fleet", "Technology"];
fn date(turn: u32) -> String {
    let n = turn.saturating_sub(1);
    format!("{}.{:01}", 3500 + n / 10, n % 10)
}
impl Info {
    pub fn enter(&mut self) {
        self.open = true;
        self.stats_page = 0;
        self.library.landing();
        self.library.reset_tech_pages();
        if self.mask == 0 {
            self.mask = 15;
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        reports: &VecDeque<Report>,
    ) -> Option<Destination> {
        let mut jump = None;
        let mut close = false;
        let child = self.help.is_some();
        let actor = g.player_empire();
        let modal = page_modal("empire information")
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = page(ui, a, PanelArt::Information);
                if child {
                    ui.disable();
                }
                let screen = p.area(212., 23., 408., 432.);
                ui.painter()
                    .rect_filled(screen, 5., Color32::from_rgb(4, 26, 15));
                for i in (25..455).step_by(3) {
                    let line = p.area(215., i as f32, 403., 0.6);
                    ui.painter()
                        .rect_filled(line, 0., Color32::from_rgb(5, 38, 18));
                }
                let tabs = [
                    (Tab::History, 50., "History Graph"),
                    (Tab::Technology, 77., "Tech Review"),
                    (Tab::Statistics, 102., "Race Statistics"),
                    (Tab::Summary, 128., "Turn Summary"),
                    (Tab::Reference, 154., "Reference"),
                ];
                for (i, (tab, y, title)) in tabs.iter().enumerate() {
                    if field(
                        ui,
                        p,
                        [21., *y],
                        &a.info_keys[&(3 + i)],
                        title,
                        self.tab == *tab,
                        true,
                    )
                    .activated()
                    {
                        if self.tab != Tab::History && *tab == Tab::History && self.mask == 0 {
                            self.mask = 15;
                        }
                        if self.tab != Tab::Technology && *tab == Tab::Technology {
                            self.library.reset_tech_pages();
                        }
                        self.tab = *tab;
                        if *tab == Tab::Reference {
                            self.library.landing();
                        }
                    }
                }
                close = field(
                    ui,
                    p,
                    [535., 434.],
                    &a.info_keys[&2],
                    "Return to galaxy",
                    false,
                    true,
                )
                .activated();
                label(
                    ui,
                    a,
                    p.area(116., 20., 67., 26.),
                    date(g.turn()),
                    p.rect.height() * 0.035,
                    Color32::LIGHT_GREEN,
                );
                ledger(ui, p, a, g, c);
                let title = tabs.iter().find(|t| t.0 == self.tab).unwrap().2;
                crate::lettering::header(
                    ui.painter(),
                    p.area(220., 25., 390., 32.),
                    title,
                    p.rect.height() * 0.05,
                );
                let pane = p.area(222., 61., 383., 352.);
                let mut content = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("info content", self.tab as u8))
                        .max_rect(pane),
                );
                content.set_clip_rect(pane);
                content.style_mut().override_font_id =
                    Some(FontId::proportional((p.rect.height() * 0.024).max(13.)));
                match self.tab {
                    Tab::Technology => {
                        self.library
                            .tech(ui, p, a, &g.empires()[&g.player_empire()], c)
                    }
                    Tab::Reference => self.library.reference(ui, p, a),
                    Tab::Statistics => statistics(ui, p, a, g, c, &mut self.stats_page),
                    Tab::History => {
                        for (i, x) in [233., 323., 404., 457.].into_iter().enumerate() {
                            if field(
                                ui,
                                p,
                                [x, 427.],
                                &a.info_keys[&(8 + i)],
                                METRICS[i],
                                self.mask & (1 << i) != 0,
                                true,
                            )
                            .activated()
                            {
                                self.mask ^= 1 << i;
                            }
                        }
                        ScrollArea::vertical()
                            .id_salt("history contents")
                            .show(&mut content, |ui| self.history(ui, a, g, c));
                    }
                    Tab::Summary => {
                        ScrollArea::vertical()
                            .id_salt("incident list")
                            .show(&mut content, |ui| {
                                for crisis in g.galactic_events().active.values().filter(|e| {
                                    e.owner == Some(actor)
                                        || e.star.is_some_and(|s| {
                                            g.colonies()
                                                .values()
                                                .any(|col| col.owner == actor && col.star_id == s)
                                        })
                                        || e.star.is_none() && e.owner.is_none()
                                }) {
                                    if let Some(rule) = c.events.iter().find(|r| r.id == crisis.id)
                                        && let Ok(terms) = g.crisis_forecast(c, crisis)
                                    {
                                        ui.strong(format!(
                                            "{} · {}",
                                            rule.name,
                                            crisis.star.map_or("Galaxy", |s| &g.stars()[&s].name)
                                        ));
                                        ui.label(terms);
                                        for col in g.colonies().values().filter(|col| {
                                            col.owner == actor && Some(col.star_id) == crisis.star
                                        }) {
                                            if ui.link(format!("Inspect {}", col.name)).clicked() {
                                                jump = Some(Destination::Colony(col.id));
                                            }
                                        }
                                    }
                                }
                                if reports.is_empty() {
                                    ui.weak("No reports yet.");
                                }
                                for report in reports.iter().rev() {
                                    let text = format!(
                                        "{}    {}",
                                        date(report.turn),
                                        report.display_message(c)
                                    );
                                    if g.actionable(c, actor, report.target) {
                                        if ui.add(Link::new(text)).clicked() {
                                            jump = Some(report.target);
                                        }
                                    } else {
                                        ui.label(text);
                                    }
                                }
                            });
                    }
                }
                if !child
                    && ui.input(|i| i.pointer.secondary_clicked())
                    && let Some(at) = ui.input(|i| i.pointer.hover_pos())
                {
                    self.help = if p.area(20., 50., 167., 131.).contains(at) {
                        Some(242)
                    } else if p.area(15., 188., 177., 273.).contains(at) {
                        Some(243)
                    } else if screen.contains(at) {
                        Some(match self.tab {
                            Tab::History => 250,
                            Tab::Technology => 249,
                            Tab::Statistics => 248,
                            Tab::Summary => 247,
                            Tab::Reference => self.library.help(),
                        })
                    } else {
                        None
                    };
                }
            });
        if let Some(topic) = self.help {
            if notice(
                ctx,
                a,
                "info help",
                &a.help_titles[topic],
                &a.help_topics[topic],
            ) {
                self.help = None;
            }
        } else if !child && (close || jump.is_some() || modal.should_close()) {
            self.open = false;
        }
        jump
    }
    fn history(&mut self, ui: &mut Ui, a: &Art, g: &GameState, c: &ContentRegistry) {
        crate::management::switch(ui, a, "Data table", &mut self.table);
        let actor = g.player_empire();
        let roster = g.history_roster(c, actor);
        let samples = &g.empires()[&actor].intel.history;
        if samples.is_empty() {
            crate::management::reading(ui, a, "History begins after the first completed turn.");
            return;
        }
        let first = samples.front().unwrap().turn;
        let last = samples.back().unwrap().turn;
        crate::management::reading(
            ui,
            a,
            &format!(
                "{} to {}   ·   {} recorded turns",
                date(first),
                date(last),
                samples.len()
            ),
        );
        let (rect, _) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.ctx().screen_rect().height() * 0.28).clamp(120., 235.),
            ),
            Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(rect, 4., Color32::from_rgb(5, 30, 18));
        let plot = rect.shrink2(vec2(18., 13.));
        for n in 0..=4 {
            let y = lerp(plot.bottom()..=plot.top(), n as f32 / 4.);
            p.hline(
                plot.x_range(),
                y,
                Stroke::new(1_f32, Color32::from_rgb(28, 67, 41)),
            );
        }
        let mut curves = Vec::new();
        let mut peak = 1u64;
        for &id in &roster {
            let e = &g.empires()[&id];
            let mut values: Vec<_> = e
                .intel
                .history
                .iter()
                .map(|s| {
                    s.values
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.mask & (1 << i) != 0)
                        .map(|(_, v)| v)
                        .sum::<u64>()
                })
                .collect();
            for _ in 0..10 {
                for i in 0..values.len().saturating_sub(1) {
                    values[i + 1] = (values[i]
                        + values[i + 1]
                        + values.get(i + 2).copied().unwrap_or(values[i]))
                        / 3;
                }
            }
            peak = peak.max(values.iter().copied().max().unwrap_or(0));
            curves.push((id, values));
        }
        if self.mask != 0 {
            ui.painter().text(
                plot.left_top(),
                Align2::LEFT_TOP,
                peak.to_string(),
                FontId::monospace(11.),
                Color32::LIGHT_GRAY,
            );
            ui.painter().text(
                plot.left_bottom(),
                Align2::LEFT_BOTTOM,
                "0",
                FontId::monospace(11.),
                Color32::GRAY,
            );
        }
        for (id, values) in curves {
            let e = &g.empires()[&id];
            let rgb = e.color_rgb;
            let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            if self.mask != 0 {
                let points: Vec<_> = values
                    .iter()
                    .zip(&e.intel.history)
                    .map(|(v, s)| {
                        pos2(
                            lerp(
                                plot.x_range(),
                                s.turn.saturating_sub(first) as f32
                                    / last.saturating_sub(first).max(1) as f32,
                            ),
                            lerp(plot.bottom()..=plot.top(), *v as f32 / peak as f32),
                        )
                    })
                    .collect();
                if let Some(point) = points.last() {
                    painter_marker(ui.painter(), *point, color, id.0);
                }
                ui.painter()
                    .add(Shape::line(points, Stroke::new(2_f32, color)));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for &id in &roster {
                let e = &g.empires()[&id];
                let [r, g, b] = e.color_rgb;
                ui.colored_label(
                    Color32::from_rgb(r, g, b),
                    format!("{} {} · #{}", marker(id.0), e.name, id.0),
                );
            }
        });
        if self.table {
            ui.separator();
            ScrollArea::horizontal().show(ui, |ui| {
                history_row(
                    ui,
                    [
                        "Date",
                        "Empire",
                        "Population",
                        "Building PP",
                        "Fleet",
                        "Tech RP",
                    ],
                );
                let row_height = ui.text_style_height(&TextStyle::Body);
                ScrollArea::vertical()
                    .id_salt("history data")
                    .max_height(190.)
                    .show_rows(ui, row_height, samples.len() * roster.len(), |ui, rows| {
                        for row in rows {
                            let turn = samples[samples.len() - 1 - row / roster.len()].turn;
                            let empire = &g.empires()[&roster[row % roster.len()]];
                            let values = empire
                                .intel
                                .history
                                .binary_search_by_key(&turn, |s| s.turn)
                                .ok()
                                .map(|index| empire.intel.history[index].values);
                            let [pop, buildings, fleet, tech] = values
                                .map(|v| v.map(|n| n.to_string()))
                                .unwrap_or_else(|| std::array::from_fn(|_| "—".into()));
                            history_row(
                                ui,
                                [&date(turn), &empire.name, &pop, &buildings, &fleet, &tech],
                            );
                        }
                    });
            });
        }
    }
}
fn history_row(ui: &mut Ui, labels: [&str; 6]) {
    ui.horizontal(|ui| {
        for (label, width) in labels.into_iter().zip([63., 100., 72., 80., 56., 72.]) {
            ui.add_sized(
                [width, ui.text_style_height(&TextStyle::Body)],
                Label::new(label).halign(Align::LEFT).truncate(),
            );
        }
    });
}
fn ledger(ui: &Ui, p: Panel, a: &Art, g: &GameState, c: &ContentRegistry) {
    let owner = g.player_empire();
    let (Ok(s), Ok(f)) = (g.empire_summary(c, owner), g.forecast(c, owner)) else {
        return;
    };
    let upkeep = f.colonies.values().map(|w| w.maintenance).sum::<i32>();
    let expenses = [
        upkeep,
        s.freight_upkeep,
        s.command_cost,
        s.spy_upkeep,
        (-s.tribute_net).max(0),
        s.officer_upkeep,
    ];
    let total = expenses.iter().sum::<i32>();
    let income = s.net_income + total;
    label(
        ui,
        a,
        p.area(23., 190., 162., 22.),
        format!("Net income {:+} BC", s.net_income),
        p.rect.height() * 0.028,
        Color32::LIGHT_GREEN,
    );
    let values = [
        income,
        expenses[0],
        expenses[1],
        expenses[2],
        expenses[3],
        expenses[4],
        expenses[5],
    ];
    let names = [
        "Income",
        "Buildings",
        "Freighters",
        "Ships",
        "Spies",
        "Tribute",
        "Leaders",
    ];
    let colors = [
        Color32::GOLD,
        Color32::LIGHT_GRAY,
        Color32::LIGHT_RED,
        Color32::LIGHT_BLUE,
        Color32::YELLOW,
        Color32::from_rgb(190, 134, 249),
        Color32::LIGHT_GREEN,
    ];
    let maximum = i64::from(values.iter().copied().max().unwrap_or(0).max(1));
    let categories = expenses.iter().filter(|v| **v > 0).count();
    let mut x = 108. - 9. * categories.saturating_sub(1) as f32;
    for (i, &v) in values.iter().enumerate() {
        let percent = ((i64::from(v) * 1000 / maximum + 5) / 10).clamp(0, 100);
        if i == 0 || percent > 0 {
            let start = if i == 0 {
                30.
            } else {
                let start = x;
                x += 18.;
                start
            };
            let h = percent as f32 + 6.;
            ui.painter().image(
                a.info_chart[0].id(),
                p.area(start, 319. - h, 24., h),
                Rect::from_min_max(pos2(0., 0.), pos2(1., (h / 108.).min(1.))),
                colors[i],
            );
            ui.painter().image(
                a.info_chart[3].id(),
                p.area(start, 313., 24., 6.),
                UV,
                colors[i],
            );
        }
        let r = p.area(25., 344. + 16. * i as f32, 157., 17.);
        ui.painter().image(a.info_chart[2].id(), r, UV, colors[i]);
        let line = if i == 0 {
            format!("{v} BC income")
        } else {
            format!("{percent}%  {}  {v} BC", names[i])
        };
        label(ui, a, r, line, r.height() * 0.75, Color32::WHITE);
    }
    for (x, name) in [(21., "Income"), (74., "Maintenance")] {
        label(
            ui,
            a,
            p.area(x, 322., if x < 25. { 48. } else { 100. }, 14.),
            name,
            p.rect.height() * 0.023,
            Color32::LIGHT_GREEN,
        );
    }
}
fn statistics(
    ui: &mut Ui,
    p: Panel,
    a: &Art,
    g: &GameState,
    c: &ContentRegistry,
    page: &mut usize,
) {
    let owner = g.player_empire();
    let roster = g.statistics_roster(c, owner);
    let pages = roster.len().div_ceil(4).max(1);
    *page = (*page).min(pages.saturating_sub(1));
    if pages > 1
        && field(
            ui,
            p,
            [385., 427.],
            &a.info_keys[&20],
            "Next four governments",
            false,
            true,
        )
        .activated()
    {
        *page = (*page + 1) % pages;
    }
    for i in 0..4 {
        let index = *page * 4 + i;
        let rect = p.area(
            222. + 197. * (i % 2) as f32,
            60. + 180. * (i / 2) as f32,
            185.,
            165.,
        );
        let mut content = ui.new_child(
            UiBuilder::new()
                .id_salt(("government", index))
                .max_rect(rect),
        );
        content.set_clip_rect(rect);
        content.style_mut().override_font_id = Some(FontId::proportional(
            (p.rect.height() * 0.025).clamp(13., 22.),
        ));
        if let Some(id) = roster.get(index) {
            let e = &g.empires()[id];
            let race = e.race(c);
            let [r, green, b] = e.color_rgb;
            let status = if *id == owner {
                "Your empire"
            } else if e.eliminated {
                "Eliminated"
            } else if g.empires()[&owner].visible_empires.contains(id) {
                "Contact"
            } else {
                "Known empire"
            };
            ScrollArea::vertical().show(&mut content, |ui| {
                let h = (p.rect.height() * 0.025).clamp(12., 21.);
                let read = |ui: &mut Ui, text: &str, ink| {
                    crate::management::read_lines(ui, &a.text.large, text, h, ink, Align::Min)
                };
                read(
                    ui,
                    &e.name,
                    Color32::from_rgb(r.max(75), green.max(90), b.max(84)),
                );
                let shade = Color32::from_rgb(143, 185, 149);
                let term = |ui: &mut Ui, name: &str, effect: &str| {
                    read(ui, name, shade).hint(|| format!("{name}\n{effect}"));
                };
                let government = match race.government {
                    Government::Feudal => "Ships cost less to build, but scientists generate fewer research points.",
                    Government::Dictatorship => "Barracks help maintain morale, and the government gives defending spies a bonus.",
                    Government::Democracy => "Scientists generate more research and residents generate more income.",
                    Government::Unification => "Farmers and workers produce more. Their output is unaffected by morale.",
                };
                term(ui, &format!("{:?} · {status}", race.government), government);
                let diet = match race.diet {
                    Diet::Organic => "Organic residents consume food each turn.",
                    Diet::Cybernetic => "Cybernetic residents consume both food and industrial production.",
                    Diet::Lithovore => "Lithovores consume minerals. They need no farmed food and cannot work as farmers.",
                };
                let gravity = match race.gravity {
                    Gravity::Normal => "Normal-gravity residents lose output on low- and high-gravity worlds.",
                    Gravity::Low => "Low-gravity residents lose output on heavier worlds and fight at −10 in ground combat.",
                    Gravity::High => "High-gravity residents work heavy worlds without a gravity penalty, and their troops can take an extra hit.",
                };
                read(ui, &format!("{:?} diet · {:?} gravity", race.diet, race.gravity), shade)
                    .hint(|| format!("{diet}\n{gravity}"));
                for (name, bonus, effect) in [
                    ("Population growth", race.growth_bonus_pct, "Percentage modifier to this species’ population growth."),
                    ("Research", race.research_bonus, "Changes the research points each scientist produces per turn."),
                    ("Industry", race.production_bonus, "Changes the production points each worker produces per turn."),
                    ("Ship defense", race.rating(c, 6), "Changes how easily enemy beam weapons can hit this empire’s ships."),
                    ("Ship attack", race.rating(c, 7), "Changes how accurately this empire’s ships fire beam weapons."),
                    ("Ground combat", race.rating(c, 8), "Changes troop strength when attacking or defending a colony."),
                    ("Spying", race.rating(c, 9), "Modifies the effectiveness of agents on espionage missions and on defense."),
                ] {
                    if bonus != 0 {
                        term(ui, &format!("{name} {bonus:+}"), effect);
                    }
                }
                for (on, name, effect) in [
                    (race.trait_levels[19] > 0, "Repulsive", "Other empires restrict diplomatic audiences and the agreements they will consider."),
                    (race.trait_levels[20] > 0, "Charismatic", "Other empires are more receptive to diplomacy, and officers are easier to recruit."),
                    (race.trait_levels[25] > 0, "Telepathic", "A fleet with a cruiser or larger warship can take control of an eligible colony by mind control."),
                    (race.trait_levels[26] > 0, "Lucky", "Luck affects which empires are targeted by random events and Antaran raids."),
                    (race.trait_levels[27] > 0, "Omniscient", "Reveals distant systems and fleets beyond ordinary scanner range."),
                    (race.trait_levels[28] > 0, "Stealthy ships", "Enemy scanners have more difficulty detecting this empire’s ships."),
                    (race.trait_levels[29] > 0, "Trans-Dimensional", "Ships travel faster between stars and maneuver faster in combat."),
                    (race.aquatic, "Aquatic", "Wet climates can support more residents and yield more food for these farmers."),
                    (race.tolerant, "Tolerant", "Colonies can support more residents in harsh climates and spend less production on pollution cleanup."),
                    (race.subterranean, "Subterranean", "Underground settlements add 2 million to a tiny world’s capacity, up to 10 million on a huge world. Ground troops gain +10 when defending a colony."),
                    (race.creative, "Creative", "Completing a research field grants every eligible technology in that field. Choosing one project also earns its alternatives."),
                    (race.uncreative, "Uncreative", "In most research fields, only one eligible technology is offered to this empire."),
                    (race.warlord, "Warlord", "Colonies provide extra command points to support a larger fleet."),
                    (race.fantastic_traders, "Fantastic Traders", "Trade brings in more income for the empire."),
                    (race.rich_home, "Rich Home World", "The empire starts on a mineral-rich planet, where each worker produces more industry."),
                    (race.large_home, "Large Home World", "The empire starts on a larger planet with room for more residents."),
                    (race.trait_levels[15] < 0, "Poor Home World", "The empire starts on a mineral-poor planet, where each worker produces less industry."),
                    (race.artifact_home, "Artifacts Home World", "Ancient artifacts increase the research output of scientists on the home world."),
                ] {
                    if on {
                        term(ui, name, effect);
                    }
                }
            });
        } else {
            let r = rect.shrink2(vec2(0., rect.height() * 0.40));
            label(ui, a, r, "No contact", r.height() * 0.43, MUTED);
        }
    }
}
fn marker(id: u32) -> &'static str {
    ["●", "■", "▲", "◆"][(id % 4) as usize]
}
fn painter_marker(p: &Painter, at: Pos2, color: Color32, id: u32) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        marker(id),
        FontId::proportional(13.),
        color,
    );
}

pub fn defense(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    star: StarId,
    from_info: bool,
    cmd: &mut Option<PlayerCommand>,
) -> bool {
    let owner = g.player_empire();
    if !g
        .fleets()
        .values()
        .any(|f| f.owner != owner && g.known_route(c, owner, f) == Some(star))
    {
        return true;
    }
    let modal = frame_dialog(ctx, a, "defense response", vec2(550., 350.), |ui, p| {
        label(
            ui,
            a,
            p.area(36., 29., 241., 26.),
            format!("Defend {}", g.stars()[&star].name),
            p.rect.height() * 0.065,
            AMBER,
        );
        label(
            ui,
            a,
            p.area(36., 54., 241., 20.),
            "Available reinforcements",
            p.rect.height() * 0.049,
            Color32::WHITE,
        );
        let r = p.area(38., 79., 237., 86.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(r));
        child.set_clip_rect(r);
        let mut available = 0;
        ScrollArea::vertical().show(&mut child, |ui| {
            for f in g.fleets().values().filter(|f| f.owner == owner) {
                let FleetLocation::Orbiting(from) = f.location else {
                    continue;
                };
                if from == star
                    || f.ships.iter().any(|s| g.missions().contains_key(s))
                    || !g.is_star_in_fuel_range(c, owner, f.id, star)
                {
                    continue;
                }
                let eta = g.fleet_eta_turns(c, f.id, star).unwrap_or(0);
                let name = format!(
                    "Fleet from {} · {} ships · ETA {}t",
                    g.stars()[&from].name,
                    f.ships.len(),
                    eta
                );
                let (rect, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), p.rect.height() * 0.09),
                    Sense::hover(),
                );
                if metal_action(ui, a, rect, &name, true).clicked() {
                    *cmd = Some(PlayerCommand::MoveFleet {
                        fleet_id: f.id,
                        destination: star,
                    });
                }
                available += 1;
            }
            if available == 0 {
                ui.label("No fleets can reinforce this system.");
            }
        });
        metal_action(
            ui,
            a,
            p.area(94., 184., 125., 26.),
            if from_info {
                "Return to summary"
            } else {
                "Return to map"
            },
            true,
        )
        .clicked()
    });
    modal.inner || modal.should_close()
}
