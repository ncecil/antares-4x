//! Shared controls for the installed full-page management panels.
use crate::art::*;
use antares_sim::*;
use eframe::egui::*;

/// The original information screens dispatch Enter at the pointer. Space and Tab
/// retain egui's focus-based activation for keyboard-only use.
pub trait PointerEnter {
    fn activated(&self) -> bool;
}
impl PointerEnter for Response {
    fn activated(&self) -> bool {
        if self
            .ctx
            .input(|i| i.key_pressed(Key::Enter) && i.pointer.hover_pos().is_some())
        {
            self.enabled() && self.hovered()
        } else {
            self.clicked()
        }
    }
}

pub fn page_modal(id: &str) -> Modal {
    let id = Id::new(id);
    // The full page must stay below its foreground questions even after re-entry.
    let area = Modal::default_area(id)
        .anchor(Align2::LEFT_TOP, Vec2::ZERO)
        .order(Order::Middle);
    Modal::new(id).area(area)
}

pub fn page(ui: &mut Ui, a: &Art, background: PanelArt) -> Panel {
    let (rect, _) = ui.allocate_exact_size(ui.ctx().screen_rect().size(), Sense::hover());
    ui.painter().rect_filled(rect, 0., Color32::BLACK);
    let p = Panel::scene_rect(rect);
    picture(ui, &a.panels[&background], p.rect);
    p
}
pub fn field(
    ui: &mut Ui,
    p: Panel,
    xy: [f32; 2],
    faces: &[TextureHandle; 2],
    label: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    let size = faces[0].size_vec2();
    let rect = p.area(xy[0], xy[1], size.x, size.y);
    let mut child = ui.new_child(UiBuilder::new().id_salt(label).max_rect(rect));
    if !enabled {
        child.disable();
    }
    let hit = plate(&mut child, rect, label, label);
    let down = hit.is_pointer_button_down_on() && hit.contains_pointer();
    ui.painter().image(
        faces[usize::from(selected ^ down)].id(),
        rect,
        UV,
        if enabled {
            Color32::WHITE
        } else {
            Color32::from_gray(100)
        },
    );
    if hit.has_focus() {
        ui.painter()
            .rect_stroke(rect, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    hit.on_hover_text(label)
}
pub fn label(ui: &Ui, a: &Art, r: Rect, text: impl AsRef<str>, height: f32, color: Color32) {
    a.fonts[1].paint(
        ui.painter(),
        r,
        text.as_ref(),
        r.height().min(height),
        color,
    );
}
pub fn track(ui: &mut Ui, rect: Rect, count: usize, visible: usize, first: &mut usize) {
    let max = count.saturating_sub(visible);
    *first = (*first).min(max);
    if max == 0 {
        return;
    }
    let dy = ui.input(|i| i.raw_scroll_delta.y);
    if dy > 0. || ui.input(|i| i.key_pressed(Key::ArrowUp)) {
        *first = first.saturating_sub(1);
    }
    if dy < 0. || ui.input(|i| i.key_pressed(Key::ArrowDown)) {
        *first = (*first + 1).min(max);
    }
    let height = rect.height() * visible as f32 / count as f32;
    let hit = ui.interact(rect, ui.id().with("scroll rows"), Sense::click_and_drag());
    if let Some(pos) = hit.interact_pointer_pos()
        && (hit.dragged() || hit.clicked())
    {
        *first = (((pos.y - rect.top() - height / 2.) / (rect.height() - height)).clamp(0., 1.)
            * max as f32)
            .round() as usize;
    }
    let top = rect.top() + *first as f32 / count as f32 * rect.height();
    ui.painter().rect_filled(
        Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height)),
        2.,
        Color32::GRAY,
    );
}
pub fn star_pos(g: &GameState, rect: Rect, point: [f32; 2]) -> Pos2 {
    rect.min
        + Vec2::from(point) / Vec2::from(g.galaxy_dimensions()).max(Vec2::splat(1.)) * rect.size()
}
pub fn stars(
    ui: &mut Ui,
    g: &GameState,
    c: &ContentRegistry,
    rect: Rect,
    selected: Option<StarId>,
) -> Option<StarId> {
    let mut picked = None;
    for s in g.stars().values() {
        let point = star_pos(g, rect, s.position);
        let known = g.star_name(c, g.player_empire(), s.id);
        let r = if selected == Some(s.id) { 4. } else { 2. };
        ui.painter().circle_filled(
            point,
            r,
            if selected == Some(s.id) {
                AMBER
            } else if known.is_some() {
                Color32::LIGHT_BLUE
            } else {
                Color32::GRAY
            },
        );
        let area = Rect::from_center_size(point, Vec2::splat(10.));
        if plate(ui, area, ("map star", s.id), known.unwrap_or("Unexplored"))
            .on_hover_text(known.unwrap_or("Unexplored"))
            .clicked()
        {
            picked = Some(s.id);
        }
    }
    picked
}

/// Extend the blank metal shoulders of an installed key around a variable-width label.
pub fn metal_action(ui: &mut Ui, a: &Art, rect: Rect, name: &str, enabled: bool) -> Response {
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect));
    if !enabled {
        child.disable();
    }
    let hit = plate(&mut child, rect, name, name);
    let tex = &a.answer_keys[0][usize::from(hit.is_pointer_button_down_on())];
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::GRAY
    };
    let paint = ui.painter();
    let side = (rect.height() * 0.28).min(rect.width() * 0.2);
    let l = rect.left();
    let r = rect.right();
    for (x1, x2, u, v) in [
        (l, l + side, 0., 0.13),
        (l + side, r - side, 0.13, 0.16),
        (r - side, r, 0.87, 1.),
    ] {
        paint.image(
            tex.id(),
            Rect::from_min_max(pos2(x1, rect.top()), pos2(x2, rect.bottom())),
            Rect::from_min_max(pos2(u, 0.), pos2(v, 1.)),
            tint,
        );
    }
    paint.rect_filled(
        rect.shrink2(vec2(side * 0.8, rect.height() * 0.19)),
        1.,
        Color32::from_black_alpha(if enabled { 140 } else { 85 }),
    );
    a.fonts[2].paint(
        paint,
        rect.shrink2(vec2(side * 0.65, 2.)),
        name,
        rect.height() * 0.61,
        if enabled {
            Color32::WHITE
        } else {
            Color32::GRAY
        },
    );
    if hit.has_focus() {
        paint.rect_stroke(rect, 1., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    hit
}

pub fn frame_dialog<T>(
    ctx: &Context,
    a: &Art,
    id: &str,
    base: Vec2,
    body: impl FnOnce(&mut Ui, Panel) -> T,
) -> ModalResponse<T> {
    Modal::new(Id::new(id)).frame(Frame::NONE).show(ctx, |ui| {
        let screen = ctx.screen_rect().size();
        let scale = (screen.y / 650.)
            .clamp(1., 1.6)
            .min((screen.x - 16.) / base.x)
            .min((screen.y - 16.) / base.y);
        let (rect, _) = ui.allocate_exact_size(base * scale, Sense::hover());
        picture(ui, &a.panels[&PanelArt::Confirmation], rect);
        body(ui, Panel::new(rect, vec2(313., 227.)))
    })
}

/// Flow layout inside the same installed frame used for campaign questions.
pub fn utility_dialog<T>(
    ctx: &Context,
    a: &Art,
    id: &str,
    title: &str,
    size: Vec2,
    body: impl FnOnce(&mut Ui) -> T,
) -> ModalResponse<T> {
    frame_dialog(ctx, a, id, size, |ui, panel| {
        let rect = panel.rect.shrink2(vec2(16., 13.));
        ui.painter()
            .rect_filled(rect, 2., Color32::from_rgb(15, 24, 30));
        let scale = panel.rect.width() / size.x;
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(id)
                .max_rect(rect.shrink(9. * scale)),
        );
        child.set_clip_rect(child.max_rect());
        child.visuals_mut().override_text_color = Some(Color32::from_gray(227));
        child.style_mut().override_font_id = Some(FontId::proportional(15. * scale));
        let (_, header) = child.allocate_space(vec2(child.available_width(), 28. * scale));
        a.fonts[2].paint(
            child.painter(),
            header,
            title,
            header.height() * 0.82,
            AMBER,
        );
        body(&mut child)
    })
}

pub fn action_key(ui: &mut Ui, a: &Art, label: &str, enabled: bool) -> Response {
    let h = (ui.text_style_height(&TextStyle::Body) * 1.55).max(25.);
    let w = a.fonts[2].width(label, h * 0.61).unwrap_or_else(|| {
        ui.painter()
            .layout_no_wrap(label.into(), FontId::proportional(h * 0.61), Color32::WHITE)
            .size()
            .x
    });
    let (id, rect) = ui.allocate_space(vec2((w + h * 0.8).max(45.).min(ui.max_rect().width()), h));
    let mut row = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    metal_action(&mut row, a, rect, label, enabled)
}

pub fn session_question(ctx: &Context, a: &Art, title: &str, detail: &str) -> Option<bool> {
    let m = frame_dialog(ctx, a, "session confirmation", vec2(430., 275.), |ui, p| {
        let head = p.area(28., 32., 257., 42.);
        label(ui, a, head, title, head.height() * 0.67, AMBER);
        let r = p.area(38., 82., 237., 69.);
        let mut body = ui.new_child(UiBuilder::new().max_rect(r));
        ScrollArea::vertical().show(&mut body, |ui| {
            ui.vertical_centered(|ui| {
                ui.add(
                    Label::new(
                        RichText::new(detail)
                            .size((r.height() * 0.24).clamp(15., 24.))
                            .color(Color32::WHITE),
                    )
                    .wrap(),
                )
            })
        });
        for (i, (x, name, key)) in [(74., "Yes", Key::Y), (184., "No", Key::N)]
            .into_iter()
            .enumerate()
        {
            let r = p.area(x, 185., 54., 24.);
            if super::console::face(ui, r, r, &a.answer_keys[i], name).activated()
                || ui.input_mut(|v| v.consume_key(Modifiers::NONE, key))
            {
                return Some(i == 0);
            }
        }
        None
    });
    m.inner.or_else(|| m.should_close().then_some(false))
}

pub fn notice(ctx: &Context, a: &Art, id: &str, title: &str, body: &str) -> bool {
    let modal = frame_dialog(ctx, a, id, vec2(445., 275.), |ui, p| {
        label(
            ui,
            a,
            p.area(35., 30., 243., 32.),
            title,
            p.rect.height() * 0.07,
            AMBER,
        );
        let rect = p.area(38., 66., 237., 96.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect);
        ScrollArea::vertical().show(&mut child, |ui| {
            ui.vertical_centered(|ui| {
                ui.add(Label::new(RichText::new(body).color(Color32::LIGHT_GRAY)).wrap())
            });
        });
        metal_action(ui, a, p.area(117., 184., 78., 26.), "Return", true).clicked()
            || ui.input(|i| i.key_pressed(Key::Enter))
    });
    modal.inner || modal.should_close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopened_management_pages_keep_their_confirmation_in_front() {
        let ctx = Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(820., 560.));
        let question = Id::new("order confirmation");
        let frame = |page, confirm| {
            let input = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                if page {
                    page_modal("planet prospects")
                        .frame(Frame::NONE)
                        .show(ctx, |ui| {
                            ui.allocate_exact_size(screen.size(), Sense::hover());
                        });
                }
                if confirm {
                    Modal::new(question).show(ctx, |ui| {
                        ui.label("Undo settlement order?");
                    });
                }
            });
        };
        for _ in 0..2 {
            frame(true, false);
            frame(true, true);
            frame(true, true);
            assert_eq!(
                ctx.layer_id_at(screen.center()),
                Some(LayerId::new(Order::Foreground, question))
            );
            frame(true, false);
            frame(false, false);
        }
    }
}
