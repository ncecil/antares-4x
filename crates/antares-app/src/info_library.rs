//! Installed reference topics and the player's own acquired applications.
use crate::{
    art::*,
    management::{PointerEnter, field, label},
};
use antares_sim::*;
use eframe::egui::*;

#[derive(Default)]
pub struct Library {
    category: Option<usize>,
    how_to: Option<usize>,
    reference_page: usize,
    topic_row: usize,
    group: usize,
    review_pages: [usize; 4],
    review_rows: [usize; 4],
}

fn row_response(ui: &mut Ui, a: &Art, rect: Rect, name: &str, selected: bool) -> Response {
    let hit = plate(ui, rect, ("library", name, rect.top().to_bits()), name);
    let color = if selected || hit.has_focus() || hit.hovered() {
        AMBER
    } else {
        Color32::from_rgb(152, 222, 159)
    };
    a.text.body.paint_aligned(
        ui.painter(),
        rect.shrink2(vec2(3., 0.)),
        name,
        rect.height() * 0.77,
        color,
        Align::LEFT,
    );
    hit
}

fn row(ui: &mut Ui, a: &Art, rect: Rect, name: &str, selected: bool) -> Response {
    row_response(ui, a, rect, name, selected).on_hover_text(name)
}

pub fn paragraph(ui: &mut Ui, a: &Art, rect: Rect, id: impl std::hash::Hash, body: &str) {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    let clip = child.clip_rect().intersect(rect);
    child.set_clip_rect(clip);
    ScrollArea::vertical()
        .max_height(rect.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let h = (rect.width() / 27.).clamp(12., 18.);
            let ink = Color32::from_rgb(162, 212, 165);
            let font = &a.text.large;
            crate::management::read_lines(ui, font, body, h, ink, Align::Min);
        });
}

impl Library {
    pub fn reset_tech_pages(&mut self) {
        self.review_pages.fill(0);
        self.review_rows.fill(0);
    }
    pub fn help(&self) -> usize {
        if self.how_to.is_some() {
            246
        } else if self.category.is_some() {
            245
        } else {
            244
        }
    }
    pub fn reference(&mut self, ui: &mut Ui, p: Panel, a: &Art) {
        if let Some(id) = self.how_to {
            label(
                ui,
                a,
                p.area(223., 67., 385., 28.),
                &a.help_titles[id],
                p.rect.height() * 0.04,
                AMBER,
            );
            paragraph(
                ui,
                a,
                p.area(224., 102., 382., 310.),
                ("how to", id),
                &a.help_topics[id],
            );
        } else if let Some(cat) = self.category {
            let mut items = a.reference_index[cat].iter().collect::<Vec<_>>();
            items.sort_by_key(|v| &v.0);
            let pages = items.len().div_ceil(18);
            if page_arrows(ui, p, a, [398., 96., 396.], &mut self.reference_page, pages) {
                self.topic_row = self.reference_page * 18;
            }
            label(
                ui,
                a,
                p.area(224., 61., 384., 29.),
                &a.officer_labels[660 + cat],
                p.rect.height() * 0.04,
                AMBER,
            );
            for (i, (name, _)) in items
                .iter()
                .enumerate()
                .skip(self.reference_page * 18)
                .take(18)
            {
                let rect = p.area(221., 95. + 17. * (i % 18) as f32, 174., 17.);
                let hit = row(ui, a, rect, name, i == self.topic_row);
                if hit.hovered() || hit.activated() || hit.has_focus() {
                    self.topic_row = i;
                }
            }
            if let Some((_, id)) = items.get(self.topic_row) {
                label(
                    ui,
                    a,
                    p.area(420., 97., 186., 50.),
                    &a.help_titles[*id],
                    p.rect.height() * 0.036,
                    AMBER,
                );
                paragraph(
                    ui,
                    a,
                    p.area(421., 155., 187., 256.),
                    ("reference", id),
                    &a.help_topics[*id],
                );
            }
        } else {
            for (i, title) in ["Categories", "How To"].iter().enumerate() {
                label(
                    ui,
                    a,
                    p.area(221. + 200. * i as f32, 62., 188., 25.),
                    title,
                    p.rect.height() * 0.04,
                    AMBER,
                );
            }
            for cat in 0..14 {
                let rect = p.area(221., 98. + 20. * cat as f32, 192., 20.);
                if row(ui, a, rect, &a.officer_labels[660 + cat], false).activated() {
                    self.category = Some(cat);
                    self.topic_row = 0;
                    self.reference_page = 0;
                }
            }
            for (i, (name, id)) in a.reference_index[14].iter().enumerate() {
                if row(
                    ui,
                    a,
                    p.area(421., 98. + 20. * i as f32, 187., 20.),
                    name,
                    false,
                )
                .activated()
                {
                    self.how_to = Some(*id);
                }
            }
            return;
        }
        if field(
            ui,
            p,
            [386., 427.],
            &a.info_keys[&21],
            "Back to Reference",
            false,
            true,
        )
        .activated()
        {
            self.landing();
        }
    }
    pub fn landing(&mut self) {
        self.category = None;
        self.how_to = None;
    }

    pub fn tech(&mut self, ui: &mut Ui, p: Panel, a: &Art, empire: &Empire, c: &ContentRegistry) {
        for (i, (x, title)) in [
            (216., "Achievements"),
            (318., "Colony"),
            (373., "Weapons"),
            (438., "Equipment"),
        ]
        .into_iter()
        .enumerate()
        {
            if field(
                ui,
                p,
                [x, 427.],
                &a.info_keys[&(16 + i)],
                title,
                self.group == i,
                true,
            )
            .activated()
            {
                self.group = i;
            }
        }
        let mut known = empire
            .known_techs
            .iter()
            .filter_map(|id| c.techs().get(id))
            .filter(|t| usize::from(t.review.unwrap_or([0, 0, u16::MAX])[0]) == self.group)
            .collect::<Vec<_>>();
        known.sort_by_key(|t| (t.review.map_or(u16::MAX, |r| r[2]), &t.name));
        // Keep the heading and its first application together at a page boundary.
        let mut pages = vec![Vec::new()];
        let mut heading = None;
        for t in known {
            let sub = t.review.map_or(0, |r| r[1]) as usize;
            if pages.last().unwrap().len() + 1 + usize::from(heading != Some(sub)) > 20 {
                pages.push(Vec::new());
                heading = None;
            }
            let rows = pages.last_mut().unwrap();
            if heading != Some(sub) {
                rows.push((sub, None));
                heading = Some(sub);
            }
            rows.push((sub, Some(t)));
        }
        let page = &mut self.review_pages[self.group];
        *page = (*page).min(pages.len() - 1);
        let pick = &mut self.review_rows[self.group];
        if page_arrows(ui, p, a, [410., 65., 395.], page, pages.len()) {
            *pick = 1;
        }
        let rows = &pages[*page];
        if rows.is_empty() {
            label(
                ui,
                a,
                p.area(230., 120., 368., 80.),
                "No known applications in this category",
                p.rect.height() * 0.033,
                AMBER,
            );
            return;
        }
        if rows.get(*pick).and_then(|r| r.1).is_none() {
            *pick = 1;
        }
        for (i, (head, tech)) in rows.iter().enumerate() {
            let y = 65. + 17. * i as f32;
            if let Some(t) = tech {
                let hit = row_response(ui, a, p.area(229., y, 177., 17.), &t.name, i == *pick)
                    .on_hover_ui(|ui| {
                        crate::research::help::card(
                            ui,
                            &t.name,
                            &crate::research::help::description(c, &a.help_topics, t),
                            "Researched",
                        );
                    });
                if hit.hovered() || hit.has_focus() || hit.activated() {
                    *pick = i;
                }
            } else {
                label(
                    ui,
                    a,
                    p.area(219., y, 187., 17.),
                    &a.review_headings[*head],
                    p.rect.height() * 0.032,
                    Color32::WHITE,
                );
            }
        }
        if let Some(t) = rows.get(*pick).and_then(|row| row.1) {
            label(
                ui,
                a,
                p.area(434., 65., 177., 43.),
                &t.name,
                p.rect.height() * 0.038,
                AMBER,
            );
            let app = t.application.map(usize::from);
            if let Some(image) = app.and_then(|n| a.review_pictures.get(n)) {
                fitted(ui, image, p.area(433., 112., 179., 142.));
            }
            let body = crate::research::help::description(c, &a.help_topics, t);
            paragraph(
                ui,
                a,
                p.area(433., 262., 178., 155.),
                ("technology", &t.id),
                &body,
            );
        }
    }
}

fn page_arrows(
    ui: &mut Ui,
    p: Panel,
    a: &Art,
    xy: [f32; 3],
    page: &mut usize,
    count: usize,
) -> bool {
    let old = *page;
    if field(
        ui,
        p,
        [xy[0], xy[1]],
        &a.info_keys[&14],
        "Previous page",
        false,
        *page > 0,
    )
    .activated()
    {
        *page = page.saturating_sub(1);
    }
    if field(
        ui,
        p,
        [xy[0], xy[2]],
        &a.info_keys[&15],
        "Next page",
        false,
        *page + 1 < count,
    )
    .activated()
    {
        *page += 1;
    }
    *page != old
}
