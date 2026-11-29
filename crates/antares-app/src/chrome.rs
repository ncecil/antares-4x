//! Authored hardware uses fixed hit areas while the painted cap moves within its socket.
mod console_frame;
pub mod inscriptions;
pub mod keys;
pub mod orbital;
pub use console_frame::readout;

use crate::art::AMBER;
use eframe::egui::*;

const DECK_HEIGHT: f32 = 60.;
const MAP_WIDTH: f32 = 857.;
const BANK_CENTER: f32 = MAP_WIDTH / 2.;
const PITCH: f32 = 84.;
const SCALE: usize = 4;
const PHASES: usize = 4;

pub struct Chrome {
    pages: [TextureHandle; 2],
    frame: console_frame::FrameArt,
    orbital: TextureHandle,
    /// First solid row of the low sill, sampled from its actual rendered silhouette.
    low_edge: Vec<u8>,
}

impl Chrome {
    pub fn new(ctx: &Context) -> Self {
        let image = image::load_from_memory(include_bytes!("../assets/command-deck.png"))
            .expect("built-in command deck atlas")
            .into_rgba8();
        let low_edge = (0..image.width())
            .map(|x| {
                (0..240)
                    .find(|&y| image.get_pixel(x, 240 + y)[3] >= 128)
                    .unwrap_or(240) as u8
            })
            .collect();
        // A fresh egui context guarantees a 2048-pixel texture side. Two pages
        // retain the export's 4x density on that path as well as larger GPUs.
        let pages = std::array::from_fn(|i| {
            let page = image::imageops::crop_imm(&image, i as u32 * 1920, 0, 1920, image.height())
                .to_image();
            let pixels =
                ColorImage::from_rgba_unmultiplied([1920, image.height() as usize], page.as_raw());
            ctx.load_texture(
                format!("Command hardware {i}"),
                pixels,
                TextureOptions::LINEAR,
            )
        });
        Self {
            pages,
            low_edge,
            frame: console_frame::FrameArt::new(ctx),
            orbital: orbital::load(ctx),
        }
    }

    fn paint(&self, painter: &Painter, dest: Rect, source: Rect, tint: Color32) {
        for (index, page) in self.pages.iter().enumerate() {
            let size = page.size_vec2() / SCALE as f32;
            let origin = vec2(index as f32 * size.x, 0.);
            let section = source.intersect(Rect::from_min_size(origin.to_pos2(), size));
            if !section.is_positive() {
                continue;
            }
            let x = |v| remap(v, source.x_range(), dest.x_range());
            let target =
                Rect::from_x_y_ranges(x(section.left())..=x(section.right()), dest.y_range());
            let uv = Rect::from_min_max(
                ((section.min.to_vec2() - origin) / size).to_pos2(),
                ((section.max.to_vec2() - origin) / size).to_pos2(),
            );
            painter.image(page.id(), target, uv, tint);
        }
    }

    pub fn turn_key(&self, ui: &mut Ui, foot: Rect, label: &str) -> Response {
        let hit = Rect::from_min_max(
            foot.lerp_inside(vec2(0.13, 0.16)),
            foot.lerp_inside(vec2(0.84, 0.82)),
        );
        pressure_key(
            ui,
            ui.id().with("end turn"),
            hit,
            label,
            false,
            |p, phase, tint, hover| {
                let source = if phase == 0 {
                    Rect::from_min_size(pos2(MAP_WIDTH, 0.), vec2(103., DECK_HEIGHT))
                } else {
                    patch(6, phase, false)
                };
                self.paint(p, foot, source, tint);
                keys::reflect(p, foot, keys::Cap::Turn, hover);
                let center = foot.lerp_inside(vec2(0.525, 0.45 + 0.012 * phase as f32));
                keys::legend(
                    p,
                    Rect::from_center_size(center, hit.size() * 0.8),
                    "TURN",
                    foot.height() * 0.25,
                    phase >= 2,
                    tint,
                );
            },
        )
    }

    pub fn workstation_plate(&self, painter: &Painter, area: Rect) {
        let edge = area.height() * 10. / 152.;
        let xs = [
            area.left(),
            area.left() + edge,
            area.right() - edge,
            area.right(),
        ];
        for (i, (left, right)) in [(792., 802.), (802., 946.), (946., 956.)]
            .into_iter()
            .enumerate()
        {
            self.paint(
                painter,
                Rect::from_x_y_ranges(xs[i]..=xs[i + 1], area.y_range()),
                Rect::from_x_y_ranges(left..=right, 120.0..=272.),
                Color32::WHITE,
            );
        }
    }

    pub fn workstation_key(&self, ui: &mut Ui, hit: Rect, label: &str, latched: bool) -> Response {
        self.blank_key(ui, hit, label, label, latched)
    }

    fn blank_key(
        &self,
        ui: &mut Ui,
        hit: Rect,
        help: &str,
        caption: &str,
        latched: bool,
    ) -> Response {
        pressure_key(
            ui,
            ui.id().with(("pressure switch", help)),
            hit,
            help,
            latched,
            |p, phase, tint, hover| {
                keys::paint(p, hit, caption, phase, tint == Color32::WHITE, hover);
            },
        )
    }
}

/// Egui expires a stationary click after a timeout. Remember which socket
/// captured the press, including when the window sleeps until release.
pub fn released(response: &Response) -> bool {
    let inside = response.contains_pointer();
    let ctx = &response.ctx;
    let (pressed, up, down, focused) = ctx.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_released(PointerButton::Primary),
            i.pointer.primary_down(),
            i.focused,
        )
    });
    let id = response.id.with("captured primary");
    let activated = ctx.data_mut(|data| {
        if pressed || !focused || !response.enabled() {
            data.remove::<bool>(id);
            if focused && response.enabled() && pressed && response.is_pointer_button_down_on() {
                data.insert_temp(id, true);
            }
        }
        if up || !down {
            return data.remove_temp::<bool>(id).unwrap_or(false) && up && inside;
        }
        false
    });
    (response.clicked() && (!response.clicked_by(PointerButton::Primary) || inside)) || activated
}

/// Input, feedback recording, focus, and travel are the same for a deck switch or a
/// workstation switch. The travel animation runs independently of activation.
fn pressure_key(
    ui: &mut Ui,
    id: Id,
    hit: Rect,
    label: &str,
    latched: bool,
    paint: impl FnOnce(&Painter, usize, Color32, f32),
) -> Response {
    let response = ui.interact(hit, id, Sense::click_and_drag());
    crate::feedback::hover(&response, label);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let held = response.is_pointer_button_down_on()
        && response.contains_pointer()
        && ui.input(|i| i.pointer.primary_down());
    let travel = ui
        .ctx()
        .animate_bool_with_time(id.with("travel"), latched != held, 0.075);
    let phase = (travel * (PHASES - 1) as f32).round() as usize;
    let tint = if ui.is_enabled() {
        Color32::WHITE
    } else {
        Color32::from_gray(142)
    };
    let hover = keys::hover(&response, held || latched);
    paint(
        ui.painter(),
        phase,
        tint,
        if phase == 0 { hover } else { 0. },
    );
    if response.has_focus() {
        ui.painter()
            .rect_stroke(hit, 2., Stroke::new(1.5_f32, AMBER), StrokeKind::Inside);
    }
    response.on_hover_text(label)
}

fn patch(index: usize, phase: usize, low: bool) -> Rect {
    let width = if index == 6 { 103. } else { 90. };
    Rect::from_min_size(
        pos2(
            index as f32 * 94.,
            (1 + phase + usize::from(low) * 3) as f32 * DECK_HEIGHT,
        ),
        vec2(width, DECK_HEIGHT),
    )
}

pub fn rail_width(screen: Rect) -> f32 {
    103. * (screen.height() / 480.).min(screen.width() / 640.)
}

/// Screen-space and authored cut positions for the five horizontally joined housing
/// pieces. Paint and input share this transform, including at fractional display scales.
pub struct DeckLayout {
    field: Rect,
    strip: Rect,
    scale: f32,
    low: bool,
    cuts: [f32; 6],
    screen_x: [f32; 6],
}
impl DeckLayout {
    pub fn new(area: Rect) -> Self {
        let scale = (area.height() / 480.).min(area.width() / 537.);
        let low = area.width() >= area.height() * 1.85;
        let strip = Rect::from_min_max(
            pos2(area.left(), area.bottom() - DECK_HEIGHT * scale),
            area.max,
        );
        let mut field = area;
        if !low {
            field.max.y = strip.top();
        }
        let (half, end) = if low { (290., 35.) } else { (258., 8.) };
        let cuts = [
            0.,
            end,
            BANK_CENTER - half,
            BANK_CENTER + half,
            MAP_WIDTH - end,
            MAP_WIDTH,
        ];
        let center = strip.center().x;
        let screen_x = [
            strip.left(),
            strip.left() + end * scale,
            center - half * scale,
            center + half * scale,
            strip.right() - end * scale,
            strip.right(),
        ];
        Self {
            field,
            strip,
            scale,
            low,
            cuts,
            screen_x,
        }
    }

    pub fn field(&self) -> Rect {
        self.field
    }

    /// Fit the whole galaxy above the keys; draw the extra exposed area using the same projection.
    pub fn camera_rect(&self) -> Rect {
        Rect::from_min_max(self.field.min, pos2(self.field.right(), self.strip.top()))
    }

    pub fn covers(&self, chrome: &Chrome, pos: Pos2) -> bool {
        if self.perimeter_covers(pos) {
            return true;
        }
        if !self.strip.contains(pos) {
            return false;
        }
        if !self.low {
            return true;
        }
        let i = self.screen_x[1..].partition_point(|&x| x < pos.x).min(4);
        let x = remap_clamp(
            pos.x,
            self.screen_x[i]..=self.screen_x[i + 1],
            self.cuts[i]..=self.cuts[i + 1],
        );
        let col = (x * SCALE as f32) as usize;
        let y = (pos.y - self.strip.top()) / self.scale * SCALE as f32;
        y >= f32::from(chrome.low_edge[col.min(chrome.low_edge.len() - 1)])
    }

    fn bank_rect(&self, x: f32, width: f32) -> Rect {
        Rect::from_min_size(
            pos2(
                self.strip.center().x + (x - BANK_CENTER) * self.scale,
                self.strip.top(),
            ),
            vec2(width, DECK_HEIGHT) * self.scale,
        )
    }

    pub fn housing(&self, ui: &Ui, chrome: &Chrome) {
        let y = if self.low { DECK_HEIGHT } else { 0. };
        let tint = if ui.is_enabled() {
            Color32::WHITE
        } else {
            Color32::from_gray(142)
        };
        for i in 0..5 {
            let target = Rect::from_x_y_ranges(
                self.screen_x[i]..=self.screen_x[i + 1],
                self.strip.y_range(),
            );
            let source =
                Rect::from_x_y_ranges(self.cuts[i]..=self.cuts[i + 1], y..=y + DECK_HEIGHT);
            chrome.paint(ui.painter(), target, source, tint);
        }
    }
    fn hit_rect(&self, index: usize) -> Rect {
        self.bank_rect(177. + index as f32 * PITCH, 82.)
            .shrink2(vec2(0., 4. * self.scale))
    }

    pub fn key(&self, ui: &mut Ui, chrome: &Chrome, index: usize, label: &str) -> Response {
        let x = 173. + index as f32 * PITCH;
        let dest = self.bank_rect(x, 90.);
        let hit = self.hit_rect(index);
        pressure_key(
            ui,
            ui.id().with(("command", index)),
            hit,
            label,
            false,
            |p, phase, tint, hover| {
                if phase > 0 {
                    chrome.paint(p, dest, patch(index, phase, self.low), tint);
                }
                keys::reflect(p, dest, keys::Cap::Deck, hover);
                let face = Rect::from_center_size(
                    dest.lerp_inside(vec2(0.5, (24. + phase as f32 * 0.8) / 60.)),
                    vec2(77., 16.) * self.scale,
                );
                keys::legend(
                    p,
                    face,
                    ["Colonies", "Planets", "Fleets", "Leaders", "Races", "Info"][index],
                    14. * self.scale,
                    phase >= 2,
                    tint,
                );
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_fades_independently_across_adjacent_keys() {
        let ctx = Context::default();
        let frame = |tick: u32, over: Option<usize>| {
            let mut strengths = [0.; 2];
            let input = RawInput {
                time: Some(f64::from(tick) * 0.01),
                predicted_dt: 0.01,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                for (index, strength) in strengths.iter_mut().enumerate() {
                    *strength = keys::hover_strength(ctx, Id::new(index), over == Some(index));
                }
            });
            strengths
        };
        assert_eq!(frame(0, None), [0., 0.]);
        for tick in 1..=10 {
            frame(tick, Some(0));
        }
        assert_eq!(frame(11, Some(0)), [1., 0.]);
        let [leaving, entering] = frame(12, Some(1));
        assert!((0. ..1.).contains(&leaving) && entering > 0. && entering < 1.);
        for tick in 13..17 {
            frame(tick, Some(1));
        }
        let [left, arriving] = frame(17, Some(1));
        assert_eq!(left, 0.);
        assert!(arriving > entering && arriving < 1.);
        for tick in 18..21 {
            frame(tick, Some(1));
        }
        assert_eq!(frame(21, Some(1)), [0., 1.]);
    }

    #[test]
    fn long_press_activates_on_release_inside_and_cancels_outside() {
        let ctx = Context::default();
        let inside = pos2(50., 50.);
        let outside = pos2(150., 100.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        let frame = |time, events| {
            let mut active = false;
            let input = RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let hit = Rect::from_center_size(inside, vec2(70., 35.));
                    let response = pressure_key(
                        ui,
                        Id::new("test switch"),
                        hit,
                        "Fleets",
                        false,
                        |_, _, _, _| {},
                    );
                    active |= released(&response);
                });
            });
            active
        };
        assert!(!frame(0., vec![Event::PointerMoved(inside)]));
        assert!(!frame(0.1, vec![button(inside, true)]));
        assert!(!frame(1.2, vec![]));
        assert!(frame(1.4, vec![button(inside, false)]));
        assert!(!frame(1.5, vec![]));
        assert!(!frame(2., vec![button(inside, true)]));
        assert!(!frame(3.1, vec![Event::PointerMoved(outside)]));
        assert!(!frame(3.2, vec![button(outside, false)]));
        assert!(!frame(
            4.,
            vec![Event::PointerMoved(inside), button(inside, true)]
        ));
        assert!(frame(6., vec![button(inside, false)]));
    }

    #[test]
    fn remaster_atlas_fits_startup_gpu_and_only_solid_sill_blocks_the_map() {
        let chrome = Chrome::new(&Context::default());
        for size in [vec2(103., 420.), vec2(132., 1123.)] {
            let ctx = Context::default();
            let bounds = Rect::from_min_size(Pos2::ZERO, size);
            let _ = ctx.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let tower = chrome.instrument_tower(ui, bounds);
                    let mut previous = tower.date();
                    for i in 0..5 {
                        let bay = tower.monitor(i);
                        assert!(bounds.contains_rect(bay));
                        assert!((bay.width() - bay.height()).abs() < 0.001);
                        assert!(bay.top() >= previous.bottom() - 0.001);
                        previous = bay;
                    }
                });
            });
        }
        let area = Rect::from_min_size(Pos2::ZERO, vec2(3131., 1440.));
        let layout = DeckLayout::new(area);
        assert!(layout.low);
        assert!(layout.covers(&chrome, layout.field().center_top() + vec2(0., 54.)));
        assert!(layout.covers(&chrome, pos2(10., 480.)));
        assert!(!layout.covers(&chrome, layout.field().center_top() + vec2(0., 75.)));
        let wing = pos2(245., 1330.);
        assert!(layout.field().contains(wing));
        assert!(!layout.covers(&chrome, wing));
        assert!(layout.covers(&chrome, layout.hit_rect(2).center()));
        assert!(layout.covers(&chrome, pos2(245., 1438.)));
        assert!(layout.camera_rect().bottom() <= layout.strip.top());
    }
    #[test]
    fn six_keys_fit_and_have_equal_spacing_at_every_window_size() {
        for (w, h) in [
            (820., 560.),
            (1024., 768.),
            (2560., 1440.),
            (3440., 1440.),
            (820., 1200.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let area = Rect::from_min_max(screen.min, pos2(w - rail_width(screen), h));
            let deck = DeckLayout::new(area);
            assert!(deck.screen_x.windows(2).all(|pair| pair[0] <= pair[1]));
            let keys: Vec<_> = (0..6).map(|i| deck.hit_rect(i)).collect();
            assert!(keys.iter().all(|r| area.contains_rect(*r)));
            for pair in keys.windows(2) {
                assert!(((pair[1].left() - pair[0].right()) / deck.scale - 2.).abs() < 0.001);
            }
            assert_eq!(deck.field().bottom() == area.bottom(), w == 3440.);
        }
    }
}
