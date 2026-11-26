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
        if self.ctx.input(|i| i.key_pressed(Key::Enter)) {
            let fresh = self.ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
            });
            fresh
                && if self.ctx.input(|i| i.pointer.hover_pos().is_some()) {
                    self.enabled() && self.hovered()
                } else {
                    self.clicked()
                }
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
    scaled_frame(ctx, a, id, base, 650., body)
}

fn scaled_frame<T>(
    ctx: &Context,
    a: &Art,
    id: &str,
    base: Vec2,
    design_height: f32,
    body: impl FnOnce(&mut Ui, Panel) -> T,
) -> ModalResponse<T> {
    crate::feedback::dialog(ctx, id);
    Modal::new(Id::new(id)).frame(Frame::NONE).show(ctx, |ui| {
        let screen = ctx.screen_rect().size();
        let scale = (screen.y / design_height)
            .max(1.)
            .min((screen.x - 16.) / base.x)
            .min((screen.y - 16.) / base.y);
        let (rect, _) = ui.allocate_exact_size(base * scale, Sense::hover());
        picture(ui, &a.panels[&PanelArt::Confirmation], rect);
        ui.style_mut().override_font_id = Some(FontId::proportional(14. * scale));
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
    let font_height = ui
        .style()
        .override_font_id
        .as_ref()
        .map_or_else(|| ui.text_style_height(&TextStyle::Body), |font| font.size);
    let h = (font_height * 1.55).max(25.);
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

pub fn choice_menu(ui: &mut Ui, a: &Art, id: &str, caption: &str, body: impl FnOnce(&mut Ui)) {
    let hit = action_key(ui, a, caption, true);
    let popup = ui.make_persistent_id(id);
    if hit.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let below = ui.ctx().screen_rect().bottom() - hit.rect.bottom();
    let side = if below > 160. || below > hit.rect.top() {
        AboveOrBelow::Below
    } else {
        AboveOrBelow::Above
    };
    popup_above_or_below_widget(
        ui,
        popup,
        &hit,
        side,
        PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_min_width(150.);
            ScrollArea::vertical()
                .max_height(ui.ctx().screen_rect().height() * 0.4)
                .show(ui, body);
        },
    );
}

pub fn switch(ui: &mut Ui, a: &Art, caption: &str, value: &mut bool) -> Response {
    let h = ui.text_style_height(&TextStyle::Body).max(18.);
    let w = a.fonts[1].width(caption, h).unwrap_or(95.);
    let (id, rect) = ui.allocate_space(vec2(30. + w, h + 4.));
    let mut hit = plate(ui, rect, id, caption);
    if hit.clicked() {
        *value ^= true;
        hit.mark_changed();
    }
    hit.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, caption)
    });
    picture(
        ui,
        &a.session_keys[0][usize::from(*value)],
        Rect::from_center_size(rect.left_center() + vec2(12., 0.), vec2(22., 12.)),
    );
    a.fonts[1].paint_aligned(
        ui.painter(),
        Rect::from_min_max(rect.min + vec2(28., 0.), rect.max),
        caption,
        h,
        Color32::WHITE,
        Align::Min,
    );
    hit
}

pub fn session_question(ctx: &Context, a: &Art, title: &str, detail: &str) -> Option<bool> {
    question(ctx, a, title, detail, true)
}

pub fn game_question(ctx: &Context, a: &Art, title: &str, detail: &str) -> Option<bool> {
    question(ctx, a, title, detail, false)
}

fn question(
    ctx: &Context,
    a: &Art,
    title: &str,
    detail: &str,
    cancel_on_escape: bool,
) -> Option<bool> {
    let message = [title, detail]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    confirmation_modal(ctx, a, "session confirmation", &message, cancel_on_escape)
}

pub fn confirmation(ctx: &Context, a: &Art, id: &str, message: &str) -> Option<bool> {
    confirmation_modal(ctx, a, id, message, true)
}

fn confirmation_modal(
    ctx: &Context,
    a: &Art,
    id: &str,
    message: &str,
    cancel_on_escape: bool,
) -> Option<bool> {
    let m = scaled_frame(ctx, a, id, vec2(313., 227.), 480., |ui, p| {
        let area = p.area(33., 28., 247., 132.);
        centered_paragraph(
            ui,
            a,
            area,
            message,
            p.area(0., 0., 1., 16.).height(),
            Color32::from_rgb(240, 151, 39),
        );
        for (i, (x, name, key)) in [(74., "Yes", Key::Y), (184., "No", Key::N)]
            .into_iter()
            .enumerate()
        {
            let r = p.area(x, 185., 54., 24.);
            let hit = super::console::face(ui, r, r, &a.answer_keys[i], name);
            if hit.activated()
                || ui.input_mut(|v| v.consume_key(Modifiers::NONE, key))
                || hit.hovered() && crate::endgame::fresh_key(ui, Key::Enter)
            {
                return Some(i == 0);
            }
        }
        None
    });
    m.inner
        .or_else(|| (cancel_on_escape && m.should_close()).then_some(false))
}

fn centered_paragraph(ui: &Ui, a: &Art, rect: Rect, message: &str, height: f32, color: Color32) {
    let lines: Option<Vec<_>> = message
        .lines()
        .map(|line| {
            if line.contains('\t') {
                Some(vec![line.to_owned()])
            } else {
                a.fonts[2].wrap(line, height, rect.width())
            }
        })
        .collect();
    if let Some(lines) = lines {
        let lines: Vec<_> = lines.into_iter().flatten().collect();
        let step = height.min(rect.height() / lines.len().max(1) as f32);
        let top = rect.center().y - step * lines.len() as f32 / 2.;
        for (i, line) in lines.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(rect.left(), top + i as f32 * step),
                vec2(rect.width(), step),
            );
            if let Some((label, value)) = line.split_once('\t') {
                let split = r.left() + r.width() * 0.8;
                let left = Rect::from_min_max(r.min, pos2(split, r.bottom()));
                let right = Rect::from_min_max(pos2(split, r.top()), r.max);
                a.fonts[2].paint_aligned(ui.painter(), left, label.trim(), step, color, Align::Min);
                a.fonts[2].paint_aligned(
                    ui.painter(),
                    right,
                    value.trim(),
                    step,
                    color,
                    Align::Max,
                );
            } else {
                a.fonts[2].paint(ui.painter(), r, line, step, color);
            }
        }
    } else {
        ui.painter().with_clip_rect(rect).text(
            rect.center(),
            Align2::CENTER_CENTER,
            message,
            FontId::proportional(height),
            color,
        );
    }
}

pub fn reading(ui: &mut Ui, a: &Art, text: &str) {
    let h = ui
        .style()
        .override_font_id
        .as_ref()
        .map_or_else(|| ui.text_style_height(&TextStyle::Body), |f| f.size)
        .max(16.);
    read_lines(
        ui,
        &a.fonts[1],
        text,
        h,
        Color32::from_gray(228),
        Align::Min,
    );
}

pub(crate) fn read_lines(
    ui: &mut Ui,
    font: &crate::lettering::Lettering,
    text: &str,
    height: f32,
    ink: Color32,
    align: Align,
) {
    let width = ui.available_width();
    let lines = font.lines(ui.painter(), text, height, width);
    let step = height * 1.14;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, step * lines.len() as f32), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    for (i, line) in lines.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + vec2(0., step * i as f32), vec2(width, step));
        font.paint_plain(ui.painter(), row, line, height, ink, align);
    }
}

pub fn notice(ctx: &Context, a: &Art, id: &str, title: &str, body: &str) -> bool {
    crate::feedback::dialog(ctx, id);
    let modal = Modal::new(Id::new(id)).frame(Frame::NONE).show(ctx, |ui| {
        let screen = ctx.screen_rect().size();
        let scale = (screen.y / 480.).min(screen.x / 392.);
        let font = 13. * scale;
        let width = 336. * scale;
        let lines = a.fonts[1].wrap(body, font, width);
        let body_height = lines
            .as_ref()
            .map_or(120., |v| v.len() as f32 * 15.)
            .clamp(50., 330.);
        let size = vec2(380., 85. + body_height);
        let (rect, _) = ui.allocate_exact_size(size * scale, Sense::hover());
        let p = Panel::new(rect, size);
        ui.painter().rect_filled(
            p.area(4., 5., 372., size.y - 11.),
            0.,
            Color32::from_rgb(22, 22, 30),
        );
        for (i, y, h) in [
            (0, 0., 42.),
            (1, 42., body_height),
            (2, 42. + body_height, 43.),
        ] {
            let part = &a.help_frame[i];
            let r = p.area(0., y, 380., h);
            let uv = if i == 1 {
                Rect::from_min_max(Pos2::ZERO, pos2(1., (h / part.size_vec2().y).min(1.)))
            } else {
                UV
            };
            ui.painter().image(part.id(), r, uv, Color32::WHITE);
        }
        a.fonts[2].paint(
            ui.painter(),
            p.area(24., 11., 332., 24.),
            title,
            17. * scale,
            AMBER,
        );
        let area = p.area(22., 42., 336., body_height);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        child.style_mut().override_font_id = Some(FontId::proportional(font));
        ScrollArea::vertical().show(&mut child, |ui| reading(ui, a, body));
        let key = &a.help_frame[3];
        let key_rect = p.area(
            158.,
            58. + body_height,
            key.size_vec2().x,
            key.size_vec2().y,
        );
        picture(ui, key, key_rect);
        plate(ui, key_rect, (id, "close"), "Close").activated()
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
