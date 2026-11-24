//! A finished campaign's ledger is calculated once, including its representative population strips.
use crate::{
    art::{Art, Panel, PanelArt, fitted, picture},
    management::{PointerEnter, metal_action},
};
use antares_sim::*;
use eframe::egui::*;

pub struct ScoreCard {
    pub score: GameScore,
    population: Vec<TextureHandle>,
    captives: Vec<TextureHandle>,
    defeated: Vec<(String, Option<String>, Option<TextureHandle>)>,
    first_portrait: usize,
}
const INK: Color32 = Color32::from_rgb(254, 173, 63);

impl ScoreCard {
    pub fn new(g: &GameState, c: &ContentRegistry, a: &Art) -> Self {
        let human = g.player_empire();
        let score = g.game_score(c, human);
        let mut people: Vec<_> = g
            .colonies()
            .values()
            .filter(|col| col.owner == human)
            .flat_map(|col| &col.residents)
            .collect();
        people.sort_by_key(|r| (&r.species, r.id));
        let slots = people.len().min(16);
        let population = (0..slots)
            .filter_map(|i| {
                let person = people[(2 * i + 1) * people.len() / (2 * slots)];
                if person.conquered
                    && let Species::Stock(id) = &person.species
                    && let Some(race) = c.races().get(id)
                {
                    return captive(a, race).cloned();
                }
                Art::citizen(
                    &a.citizens,
                    &a.mod_portraits,
                    c,
                    &person.species,
                    person.job as usize,
                )
                .cloned()
            })
            .collect();

        let defeated: Vec<_> = g
            .credited_eliminations(human)
            .map(|(id, turn)| {
                let e = &g.empires()[&id];
                let race = e.race(c);
                let tex = a.mod_portraits.get(&race.id).or_else(|| {
                    race.original_index
                        .and_then(|i| a.score_portraits.get(1 + i))
                });
                (
                    e.name.clone(),
                    turn.map(|n| format!("{:.1}", 3500. + (n - 1) as f32 * 0.1)),
                    tex.cloned(),
                )
            })
            .collect();
        // The captured-population strip illustrates the foreign governments known to the
        // scorer. The original gives a defeated government weight five and a contact two.
        let mut pool = Vec::new();
        for e in g.empires().values().filter(|e| e.id != human) {
            let weight = if g.credited_eliminations(human).any(|(id, _)| id == e.id) {
                5
            } else if g.relationship(human, e.id).is_some() {
                2
            } else {
                0
            };
            if let Some(icon) = captive(a, &e.race(c)) {
                pool.extend(std::iter::repeat_n(icon, weight));
            }
        }
        let slots = score.captives.clamp(0, 16) as usize;
        let captives = if pool.is_empty() {
            Vec::new()
        } else {
            (0..slots)
                .map(|i| pool[(2 * i + 1) * pool.len() / (2 * slots)].clone())
                .collect()
        };
        Self {
            score,
            population,
            captives,
            defeated,
            first_portrait: 0,
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, p: Panel, a: &Art, g: &GameState) {
        picture(ui, &a.panels[&PanelArt::Score], p.rect);
        let scale = p.rect.height() / 480.;
        let empire = &g.empires()[&g.player_empire()];
        let heading = format!("{}   /   {:.1}", empire.name, g.stardate());
        a.fonts[2].paint(
            ui.painter(),
            p.area(142., 132., 356., 23.),
            &heading,
            17. * scale,
            Color32::WHITE,
        );
        let s = &self.score;
        let elapsed = g.turn() - 1;
        let unit = if elapsed == 1 { "turn" } else { "turns" };
        let mut rows = vec![
            (format!("Time ({elapsed} {unit})"), s.time),
            ("Surviving population".into(), s.population),
            (
                format!("Empires eliminated ({})", s.eliminated),
                50 * s.eliminated,
            ),
            (
                format!("Captured colonists ({})", s.captives),
                s.captive_points,
            ),
            (format!("Research fields ({})", s.fields), 3 * s.fields),
            (format!("Hyper disciplines ({})", s.hyper), 5 * s.hyper),
            ("Captured Orion".into(), s.orion),
            ("Antaran homeworld".into(), s.antares),
        ];
        if s.council != 0 {
            rows.push(("Council election".into(), s.council));
        }
        let icons_h = if self.population.is_empty() { 0. } else { 24. }
            + if self.captives.is_empty() { 0. } else { 24. }
            + if self.defeated.is_empty() { 0. } else { 42. };
        let step = ((248. - icons_h) / (rows.len() + 1) as f32).min(21.);
        let mut y = 156.;
        for (i, (label, value)) in rows.into_iter().enumerate() {
            score_line(
                ui,
                p.area(144., y, 354., step),
                a,
                &label,
                &value.to_string(),
                INK,
            );
            y += step;
            match i {
                1 if !self.population.is_empty() => {
                    icon_strip(ui, p, y, &self.population);
                    y += 24.;
                }
                2 if !self.defeated.is_empty() => {
                    self.portraits(ui, p, a, y);
                    y += 42.;
                }
                3 if !self.captives.is_empty() => {
                    icon_strip(ui, p, y, &self.captives);
                    y += 24.;
                }
                _ => {}
            }
        }
        ui.painter().line_segment(
            [
                p.area(144., y + 2., 354., 1.).left_top(),
                p.area(144., y + 2., 354., 1.).right_top(),
            ],
            Stroke::new(scale, INK),
        );
        score_line(
            ui,
            p.area(144., y + 4., 354., step),
            a,
            &format!("Total ({} x {}%)", self.score.subtotal, self.score.modifier),
            &self.score.total.to_string(),
            Color32::WHITE,
        );
    }
    fn portraits(&mut self, ui: &mut Ui, p: Panel, a: &Art, y: f32) {
        let paged = self.defeated.len() > 8;
        for (i, (name, date, tex)) in self
            .defeated
            .iter()
            .skip(self.first_portrait)
            .take(8)
            .enumerate()
        {
            let x = 144. + i as f32 * 42.;
            if let Some(tex) = tex {
                fitted(ui, tex, p.area(x + 1., y + 1., 33., 38.));
            }
            picture(ui, &a.score_portraits[0], p.area(x, y, 35., 40.));
            a.fonts[1].paint(
                ui.painter(),
                p.area(x + 1., y + 27., 33., 11.),
                name,
                p.rect.height() * 0.022,
                Color32::WHITE,
            );
            if let Some(date) = date {
                a.fonts[1].paint(
                    ui.painter(),
                    p.area(x + 1., y + 1., 33., 10.),
                    date,
                    p.rect.height() * 0.020,
                    INK,
                );
            }
        }
        if paged {
            for (row, label) in ["<", ">"].into_iter().enumerate() {
                let enabled = if row == 0 {
                    self.first_portrait > 0
                } else {
                    self.first_portrait + 8 < self.defeated.len()
                };
                if metal_action(
                    ui,
                    a,
                    p.area(479., y + row as f32 * 20., 19., 19.),
                    label,
                    enabled,
                )
                .activated()
                {
                    if row == 0 {
                        self.first_portrait = self.first_portrait.saturating_sub(8);
                    } else {
                        self.first_portrait += 8;
                    }
                }
            }
        }
    }
}
fn captive<'a>(a: &'a Art, race: &Race) -> Option<&'a TextureHandle> {
    a.mod_portraits
        .get(&race.id)
        .or_else(|| race.original_index.and_then(|r| a.captive_icons.get(r)))
}
fn icon_strip(ui: &Ui, p: Panel, y: f32, icons: &[TextureHandle]) {
    for (i, icon) in icons.iter().enumerate() {
        fitted(ui, icon, p.area(142. + i as f32 * 22., y, 22., 23.));
    }
}
fn score_line(ui: &Ui, rect: Rect, a: &Art, label: &str, value: &str, color: Color32) {
    let scale = rect.width() / 354.;
    let label_box = Rect::from_min_size(rect.min, vec2(270. * scale, rect.height()));
    let value_box = Rect::from_min_max(rect.min + vec2(280. * scale, 0.), rect.max);
    let text_h = rect.height().min(17. * scale);
    // Stop the leaders at the measured glyph edges so wide totals and mod text stay legible.
    let left = a.fonts[3]
        .width(label, text_h)
        .unwrap_or(label_box.width())
        .min(label_box.width());
    let right = a.fonts[3]
        .width(value, text_h)
        .unwrap_or(value_box.width())
        .min(value_box.width());
    let dot = scale;
    let mut x = rect.left() + left + 3. * dot;
    while x < rect.right() - right - 3. * dot {
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(x, rect.center().y + 4. * dot), Vec2::splat(dot)),
            0.,
            INK,
        );
        x += 4. * dot;
    }
    a.fonts[3].paint_aligned(ui.painter(), label_box, label, text_h, color, Align::Min);
    a.fonts[3].paint_aligned(ui.painter(), value_box, value, text_h, color, Align::Max);
}
