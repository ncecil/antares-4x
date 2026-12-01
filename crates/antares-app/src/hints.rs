//! Build contextual copy only when egui actually opens the tooltip.
use eframe::egui::{Label, Response, RichText, Ui};

pub fn configure(style: &mut eframe::egui::Style) {
    style.spacing.tooltip_width = 320.;
    style.interaction.tooltip_delay = 0.45;
    // Crossing a bank of keys should require a fresh pause at the next key.
    style.interaction.tooltip_grace_time = 0.;
}

pub trait HoverHint {
    fn hint(self, text: impl FnOnce() -> String) -> Response;
    fn disabled_hint(self, text: impl FnOnce() -> String) -> Response;
}

pub(crate) fn show(ui: &mut Ui, text: String) {
    ui.set_max_width(ui.spacing().tooltip_width);
    ui.add(
        Label::new(
            RichText::new(text)
                .size(16.)
                .color(ui.visuals().strong_text_color()),
        )
        .wrap(),
    );
}

impl HoverHint for Response {
    fn hint(self, text: impl FnOnce() -> String) -> Response {
        self.on_hover_ui(|ui| show(ui, text()))
    }

    fn disabled_hint(self, text: impl FnOnce() -> String) -> Response {
        self.on_disabled_hover_ui(|ui| show(ui, text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::*;

    #[test]
    fn moving_from_an_open_hint_to_a_disabled_neighbor_requires_a_new_pause() {
        let ctx = Context::default();
        ctx.style_mut(configure);
        let render = |time, events| {
            let mut shown = [false; 2];
            let input = RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([80., 40.], Button::new("First")).hint(|| {
                            shown[0] = true;
                            "Available".into()
                        });
                        ui.add_enabled(false, Button::new("Second").min_size(vec2(80., 40.)))
                            .disabled_hint(|| {
                                shown[1] = true;
                                "Prerequisite".into()
                            });
                    });
                });
            });
            shown
        };
        render(0., vec![Event::PointerMoved(pos2(400., 200.))]);
        for frame in 1..6 {
            render(f64::from(frame) / 60., vec![]);
        }
        assert_eq!(
            render(0.1, vec![Event::PointerMoved(pos2(40., 25.))]),
            [false, false]
        );
        for frame in 7..60 {
            render(f64::from(frame) / 60., vec![]);
        }
        assert_eq!(render(1., vec![]), [true, false]);
        assert_eq!(
            render(1.016, vec![Event::PointerMoved(pos2(125., 25.))]),
            [false, false]
        );
        for frame in 62..120 {
            render(f64::from(frame) / 60., vec![]);
        }
        assert_eq!(render(2., vec![]), [false, true]);
    }
}
