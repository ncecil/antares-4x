//! Shared controls for the installed full-page management panels.
use crate::art::*;
use antares_sim::*;
use eframe::egui::*;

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
