use crate::{art, audio::Audio};
use antares_assets::RgbaImage;
use eframe::egui::*;
use std::time::Duration;

const PERIOD: Duration = Duration::from_millis(55);

pub(super) enum Progress {
    Playing,
    Finished(Option<Key>),
}

pub(super) struct Pan {
    frames: Vec<RgbaImage>,
    cursor: usize,
    next: Option<f64>,
    texture: Option<TextureHandle>,
    held: bool,
}

impl Pan {
    pub fn new(frames: Vec<RgbaImage>) -> Self {
        Self {
            frames,
            cursor: 0,
            next: None,
            texture: None,
            held: false,
        }
    }

    pub fn show(&mut self, ctx: &Context, audio: &mut Audio) -> Progress {
        let rect = art::Panel::scene_rect(ctx.screen_rect()).rect;
        let (now, held, skip, shortcut) = ctx.input(|i| {
            let key = i.events.iter().find_map(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    ..
                } if matches!(
                    key,
                    Key::Space | Key::Escape | Key::C | Key::S | Key::L | Key::M | Key::H | Key::Q
                ) =>
                {
                    Some(*key)
                }
                _ => None,
            });
            let pointer_skip = i.pointer.primary_released()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pos| rect.contains(pos));
            (i.time, i.pointer.any_down(), pointer_skip, key)
        });
        if skip || shortcut.is_some() {
            if shortcut != Some(Key::Space) {
                audio.cue(41);
            }
            audio.title_cue(54);
            audio.finish_title();
            return Progress::Finished(shortcut);
        }

        if self.next.is_none_or(|next| now >= next) {
            // Match the caller's cursor tests. The buffered hold loop can pass
            // the cue positions and draw the otherwise unused terminal frame.
            if !held {
                match self.cursor {
                    5 => audio.title_cue(53),
                    46 => audio.title_cue(54),
                    _ => {}
                }
            }
            let end = self.frames.len() - usize::from(!(held || self.held));
            if self.cursor >= end {
                audio.finish_title();
                return Progress::Finished(None);
            }
            let frame = &self.frames[self.cursor];
            let image = ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.pixels,
            );
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::NEAREST);
            } else {
                self.texture = Some(ctx.load_texture("title pan", image, TextureOptions::NEAREST));
            }
            self.cursor += 1;
            self.next = Some(now + PERIOD.as_secs_f64());
        }
        self.held = held;
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                if let Some(texture) = &self.texture {
                    art::picture(ui, texture, rect);
                }
            });
        ctx.request_repaint_after(Duration::from_secs_f64(
            (self.next.unwrap_or(now) - now).max(0.),
        ));
        Progress::Playing
    }
}
