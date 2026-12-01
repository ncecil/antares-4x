//! Three engraved actions on one shaft. Sprite layout is authored by
//! art/command-deck/roller.py at sixteen rotational positions per action.
use crate::console::TurnAction;
use eframe::egui::*;

const STEPS: usize = 16;
const ROTATION: usize = 3 * STEPS;

pub(super) struct Roller(TextureHandle);

impl Roller {
    pub fn new(ctx: &Context) -> Self {
        let image = image::load_from_memory(include_bytes!("../../assets/keys/turn-roller.png"))
            .expect("embedded turn roller")
            .into_rgba8();
        let pixels = ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        Self(ctx.load_texture("Turn roller", pixels, TextureOptions::LINEAR))
    }

    pub fn key(&self, ui: &mut Ui, rect: Rect, action: TurnAction, animate: bool) -> Response {
        let id = ui.id().with("end turn");
        let face = match action {
            TurnAction::Research => 0,
            TurnAction::Production(_) => 1,
            TurnAction::End => 2,
        };
        // Use the adjacent engraving when wrapping from End Turn to Research.
        let target = ui.ctx().data_mut(|data| {
            let axis = data.get_temp_mut_or_insert_with(id.with("axis"), || face as i32);
            *axis += (face as i32 - *axis + 1).rem_euclid(3) - 1;
            *axis
        });
        let angle = ui.ctx().animate_value_with_time(
            id.with("rotation"),
            target as f32,
            if animate { 0.46 } else { 0.0 },
        );
        let fraction = angle.rem_euclid(1.);
        let eased = angle.floor() + fraction * fraction * (3. - 2. * fraction);
        let rotation_frame =
            ((eased * STEPS as f32).round() as i32).rem_euclid(ROTATION as i32) as usize;
        let hit = Rect::from_min_max(
            rect.lerp_inside(vec2(0.105, 0.17)),
            rect.lerp_inside(vec2(0.895, 0.84)),
        );
        super::pressure_key(
            ui,
            id,
            hit,
            action.help(),
            false,
            |p, phase, tint, hover| {
                let paint = |frame: usize, color| {
                    let uv = pos2((frame % 8) as f32 / 8., (frame / 8) as f32 / 8.);
                    p.image(
                        self.0.id(),
                        rect,
                        Rect::from_min_size(uv, Vec2::splat(1. / 8.)),
                        color,
                    );
                };
                if rotation_frame == face * STEPS && phase > 0 {
                    paint(ROTATION + 3 + face * 3 + phase - 1, tint);
                } else {
                    paint(rotation_frame, tint);
                    if rotation_frame == face * STEPS && hover > 0. {
                        paint(ROTATION + face, tint.gamma_multiply(hover));
                    }
                }
            },
        )
    }
}
