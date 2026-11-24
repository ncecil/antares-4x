use super::*;
use std::collections::BTreeMap;

pub(super) struct Board<'a> {
    pub g: &'a GameState,
    pub art: &'a Art,
    pub icon: Option<&'a TextureHandle>,
}
#[derive(Default)]
pub(super) struct Deployment {
    edited: BTreeMap<EmpireId, Network>,
    held: Option<(Option<EmpireId>, u32)>,
}

impl Deployment {
    pub fn release(&mut self) {
        self.held = None;
    }
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }
    pub fn edits(&mut self) -> BTreeMap<EmpireId, Network> {
        self.release();
        std::mem::take(&mut self.edited)
    }
    fn network(&self, g: &GameState, target: EmpireId) -> Network {
        self.edited
            .get(&target)
            .copied()
            .unwrap_or_else(|| g.network(g.player_empire(), target))
    }
    fn home(&self, g: &GameState) -> u32 {
        let a = g.player_empire();
        let sum = self
            .edited
            .iter()
            .fold(i128::from(g.home_agents(a)), |n, (&b, v)| {
                n + i128::from(g.network(a, b).count) - i128::from(v.count)
            });
        sum.clamp(0, i128::from(u32::MAX)) as u32
    }
    fn drop_group(&mut self, g: &GameState, target: Option<EmpireId>) {
        let Some((origin, n)) = self.held else { return };
        if origin != target {
            let count = target.map_or_else(|| self.home(g), |b| self.network(g, b).count);
            if count.checked_add(n).is_none() {
                return;
            }
            if let Some(b) = origin {
                let mut network = self.network(g, b);
                network.count -= n;
                self.edited.insert(b, network);
            }
            if let Some(b) = target {
                let mut network = self.network(g, b);
                network.count += n;
                self.edited.insert(b, network);
            }
        }
        self.release();
    }
    pub fn group(
        &mut self,
        ui: &mut Ui,
        board: &Board,
        rect: Rect,
        target: Option<EmpireId>,
        enabled: bool,
    ) -> Response {
        let Board { g, art, icon } = *board;
        let total = target.map_or_else(|| self.home(g), |b| self.network(g, b).count);
        let count = total
            - self
                .held
                .filter(|(origin, _)| *origin == target)
                .map_or(0, |(_, n)| n);
        let title = target.map_or("Home defense", |b| g.empires()[&b].name.as_str());
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        if !enabled {
            child.disable();
        }
        let hit = plate(
            &mut child,
            rect,
            ("spy group", target),
            &format!("{title}: {count} agents"),
        );
        // Preserve suffix selection while keeping very large mod populations bounded by visible pixels.
        let icons = count.min((rect.width() / 3.).max(1.) as u32);
        let width = rect.height().min(rect.width() * 0.38);
        let step = ((rect.width() - width) / (icons.saturating_sub(1).max(1) as f32)).min(width);
        let icon_rect =
            |i: u32| Rect::from_min_size(rect.min + vec2(step * i as f32, 0.), vec2(width, width));
        if let Some(tex) = icon {
            for i in 0..icons {
                picture(ui, tex, icon_rect(i));
            }
        }
        let hover = hit.hover_pos();
        let first = hover.and_then(|pos| {
            if icons == 0 || pos.x > icon_rect(icons - 1).right() {
                return None;
            }
            Some((((pos.x - rect.left()) / step.max(0.1)) as u32).min(icons - 1))
        });
        let suffix = if hit.has_focus() && hover.is_none() {
            Some(count)
        } else {
            first.map(|i| count - (u64::from(count) * u64::from(i) / u64::from(icons)) as u32)
        };
        if hit.hovered() && enabled && (suffix.is_some() || self.holding()) {
            let start = first.map_or(rect.left(), |i| icon_rect(i).left());
            ui.painter().rect_stroke(
                Rect::from_min_max(pos2(start, rect.top()), rect.right_bottom()),
                0.,
                Stroke::new(1_f32, AMBER),
                StrokeKind::Inside,
            );
        }
        let tag = if self.held.is_some() {
            format!("{count}")
        } else if total > 0 {
            count.to_string()
        } else if target.is_none() {
            "Home defense · 0".into()
        } else {
            String::new()
        };
        art.fonts[1].paint_aligned(
            ui.painter(),
            rect.shrink(2.),
            &tag,
            rect.height() * 0.55,
            Color32::WHITE,
            Align::RIGHT,
        );
        let tooltip = if let Some((_, n)) = self.held {
            format!("Place {n} at {title}")
        } else if let Some(n) = suffix {
            format!("Pick up {n} of {count} at {title}")
        } else {
            format!("{title} · {count} agents")
        };
        let hit = hit.on_hover_text(tooltip);
        if hit.activated() {
            if self.holding() {
                self.drop_group(g, target)
            } else if let Some(n) = suffix.filter(|n| *n > 0) {
                self.held = Some((target, n));
            }
        }
        hit
    }
    pub fn mission(
        &mut self,
        ui: &mut Ui,
        p: Panel,
        board: &Board,
        seat: (usize, [f32; 2], EmpireId),
        enabled: bool,
    ) {
        let (seat, xy, target) = seat;
        let Board { g, art: a, .. } = *board;
        for (j, (dx, m)) in [
            (0., SpyMission::Espionage),
            (76., SpyMission::Sabotage),
            (149., SpyMission::Hide),
        ]
        .into_iter()
        .enumerate()
        {
            let mut n = self.network(g, target);
            let resp = ui
                .push_id(target, |ui| {
                    field(
                        ui,
                        p,
                        [xy[0] + dx, xy[1]],
                        &a.relations_keys[4 + j * 7 + seat],
                        &format!("{m:?}"),
                        n.mission == m,
                        enabled && !self.holding(),
                    )
                })
                .inner;
            if resp.activated() {
                n.mission = m;
                self.edited.insert(target, n);
            }
        }
    }
    pub fn cursor(&self, ui: &Ui, icon: Option<&TextureHandle>) {
        if let Some((_, n)) = self.held
            && let Some(pos) = ui.ctx().pointer_hover_pos()
        {
            let rect = Rect::from_min_size(pos + vec2(10., 6.), vec2(29., 29.));
            if let Some(tex) = icon {
                picture(ui, tex, rect)
            }
            ui.painter().text(
                rect.right_center(),
                Align2::LEFT_CENTER,
                n,
                FontId::proportional(18.),
                Color32::WHITE,
            );
        }
    }
}
