//! Local playtest notes captured by the outer app so every game view shares one shortcut.
mod voice;
use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    thread::{self, JoinHandle},
};

#[derive(Clone, Default, serde::Serialize)]
struct Targets {
    dialogs: Vec<String>,
    hovered_control: Option<String>,
}
fn targets_id() -> Id {
    Id::new("feedback capture targets")
}
pub fn hover(hit: &Response, label: &str) {
    if hit.contains_pointer() {
        hit.ctx.data_mut(|d| {
            if let Some(targets) = d.get_temp_mut_or_default::<Option<Targets>>(targets_id()) {
                targets.hovered_control = Some(label.into());
            }
        });
    }
}
pub fn dialog(ctx: &Context, label: &str) {
    ctx.data_mut(|d| {
        if let Some(targets) = d.get_temp_mut_or_default::<Option<Targets>>(targets_id()) {
            targets.dialogs.push(label.into());
        }
    });
}
fn write_text(path: &Path, value: &str) -> io::Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    temp.write_all(value.as_bytes())?;
    temp.persist(path)?;
    Ok(())
}

#[derive(Clone)]
struct Note {
    dir: PathBuf,
    number: u32,
}
enum Input {
    Voice(voice::Recorder),
    Text { draft: String, focus: bool },
}
struct Active {
    note: Note,
    input: Input,
    background: Option<TextureHandle>,
    issue: Option<String>,
}
struct Capture {
    note: Note,
    pointer: Option<Pos2>,
    details: Value,
}

#[derive(Default)]
pub struct Feedback {
    session: Option<PathBuf>,
    next: u32,
    active: Option<Active>,
    capture: Option<Capture>,
    // Glow services the screenshot command on a later paint. Replay the captured
    // layers until readback so neither animation nor our editor changes the evidence.
    readback: Option<(Note, layers::GraphicLayers, Instant)>,
    notice: Option<(String, Instant)>,
    jobs: Vec<JoinHandle<Result<(), String>>>,
}
impl Feedback {
    fn message(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }
    fn start(&mut self, ctx: &Context, client: Option<&Client>, typed: bool) -> io::Result<()> {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        if self.session.is_none() {
            let base = audio::profile_dir().join("feedback");
            fs::create_dir_all(&base)?;
            let dir = tempfile::Builder::new()
                .prefix(&format!("session-{time}-"))
                .tempdir_in(base)?;
            self.session = Some(dir.keep());
        }
        self.next += 1;
        let dir = self
            .session
            .as_ref()
            .unwrap()
            .join(format!("note-{:03}", self.next));
        fs::create_dir(&dir)?;
        let note = Note {
            dir,
            number: self.next,
        };
        let game = client.and_then(|c| c.campaign.as_ref());
        let mut issues = Vec::new();
        let recorder = if typed {
            None
        } else {
            match voice::Recorder::start(&note.dir) {
                Ok(r) => Some(r),
                Err(e) => {
                    issues.push(format!("Microphone unavailable: {e}"));
                    None
                }
            }
        };
        if let Some(c) = game
            && let Err(e) = c.game.save_to_file(note.dir.join("campaign.json"))
        {
            issues.push(format!("Campaign snapshot failed: {e}"));
        }
        let pointer = ctx.pointer_hover_pos();
        let rect = ctx.screen_rect();
        let view = client.map_or_else(
            || json!({"screen":"Installation recovery"}),
            Client::feedback_view,
        );
        let details = json!({"format":1,"captured_unix_ms":time,"app_version":env!("CARGO_PKG_VERSION"),
            "view":view,"packs":client.map(|c| &c.content.packs),"pack_paths":client.map(|c| &c.paths), "base_pack":client.and_then(|c|c.base_pack.as_ref()),
            "window_points":[rect.width(),rect.height()],"pixels_per_point":ctx.pixels_per_point(),
            "pointer_points":pointer.map(|p|[p.x,p.y]), "requested":if typed {"text"} else {"voice"}});
        self.notice = None;
        self.active = Some(Active {
            note: note.clone(),
            input: recorder.map_or_else(
                || Input::Text {
                    draft: String::new(),
                    focus: true,
                },
                Input::Voice,
            ),
            background: None,
            issue: (!issues.is_empty()).then(|| issues.join("\n")),
        });
        self.capture = Some(Capture {
            note,
            pointer,
            details,
        });
        ctx.data_mut(|d| d.insert_temp(targets_id(), Some(Targets::default())));
        ctx.request_repaint();
        Ok(())
    }
    fn finish_voice(&mut self) {
        let Some(mut active) = self.active.take() else {
            return;
        };
        if let Input::Voice(recorder) = &mut active.input {
            if let Err(e) = recorder.stop() {
                active.issue = Some(format!("Recording failed: {e}. You can type this note."));
                active.input = Input::Text {
                    draft: String::new(),
                    focus: true,
                };
                self.active = Some(active);
                return;
            }
            let note = active.note;
            let n = note.number;
            self.jobs.push(thread::spawn(move || {
                voice::transcribe(&note.dir).map_err(|e| {
                    let msg =
                        format!("Feedback #{n}: audio saved; transcription unavailable ({e})");
                    let _ = write_text(&note.dir.join("transcription-error.txt"), &msg);
                    msg
                })
            }));
            self.message(format!(
                "Feedback #{n} saved{}",
                active.issue.map(|s| format!(" · {s}")).unwrap_or_default()
            ));
        }
    }
    fn screenshot(&mut self, ctx: &Context) {
        let events = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    let Event::Screenshot {
                        user_data, image, ..
                    } = e
                    else {
                        return None;
                    };
                    let note = user_data.data.as_ref()?.downcast_ref::<Note>()?;
                    Some((note.clone(), image.clone()))
                })
                .collect::<Vec<_>>()
        });
        for (note, image) in events {
            if self
                .readback
                .as_ref()
                .is_some_and(|(pending, _, _)| pending.dir == note.dir)
            {
                self.readback = None;
            }
            if let Some(active) = &mut self.active
                && active.note.dir == note.dir
            {
                active.background = Some(ctx.load_texture(
                    "Feedback screenshot",
                    image.clone(),
                    TextureOptions::LINEAR,
                ));
            }
            self.jobs.push(thread::spawn(move || {
                save_image(&note, &image)
                    .map_err(|e| format!("Feedback #{} screenshot: {e}", note.number))
            }));
        }
    }
    pub fn before(&mut self, ctx: &Context, enabled: bool, client: Option<&Client>) -> bool {
        self.screenshot(ctx);
        let mut pending = Vec::new();
        for job in std::mem::take(&mut self.jobs) {
            if job.is_finished() {
                match job.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => self.message(e),
                    Err(_) => self.message("Feedback writer stopped unexpectedly"),
                }
            } else {
                pending.push(job);
            }
        }
        self.jobs = pending;
        if enabled || self.active.is_some() {
            let shortcut = take_shortcut(ctx);
            let recording = self
                .active
                .as_ref()
                .is_some_and(|a| matches!(a.input, Input::Voice(_)));
            if recording && (shortcut == Some(false) || !enabled) {
                self.finish_voice();
            } else if let Some(typed) = shortcut
                && enabled
                && self.active.is_none()
                && self.readback.is_none()
                && let Err(e) = self.start(ctx, client, typed)
            {
                self.message(format!("Could not start feedback: {e}"));
            }
        }
        if let Some(active) = &mut self.active
            && let Input::Voice(rec) = &mut active.input
            && rec.ended()
        {
            let detail = rec.stop().err().map(|e| e.to_string()).unwrap_or_default();
            active.issue = Some(format!(
                "Microphone disconnected. {detail} You can type this note."
            ));
            active.input = Input::Text {
                draft: String::new(),
                focus: true,
            };
        }
        if let Some((note, layers, start)) = &self.readback {
            if start.elapsed() < Duration::from_secs(3) {
                ctx.graphics_mut(|g| g.clone_from(layers));
                ctx.request_repaint();
                return true;
            }
            let msg = "The renderer did not return a screenshot.";
            let _ = write_text(&note.dir.join("screenshot-error.txt"), msg);
            if let Some(active) = &mut self.active {
                active.issue = Some(msg.into());
            }
            self.message(msg);
            self.readback = None;
        }
        self.editor(ctx, client.map(|c| &c.art))
    }
    fn editor(&mut self, ctx: &Context, art: Option<&Art>) -> bool {
        if self.capture.is_none()
            && let Some(active) = &mut self.active
            && let Input::Text { draft, focus } = &mut active.input
        {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                if let Some(bg) = &active.background {
                    ui.painter().image(
                        bg.id(),
                        ui.max_rect(),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
            });
            let title = format!("Feedback #{}", active.note.number);
            let mut body = |ui: &mut Ui| {
                if let Some(issue) = &active.issue {
                    if let Some(art) = art {
                        management::read_lines(ui, &art.fonts[1], issue, 15., AMBER, Align::Min);
                    } else {
                        ui.colored_label(AMBER, issue);
                    }
                }
                let input = ui.add(
                    TextEdit::multiline(draft)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .hint_text("What did you notice?"),
                );
                if std::mem::take(focus) {
                    input.request_focus();
                }
                ui.horizontal(|ui| {
                    let button = |ui: &mut Ui, label, enabled| match art {
                        Some(art) => management::action_key(ui, art, label, enabled),
                        None => ui.add_enabled(enabled, Button::new(label)),
                    };
                    let save = button(ui, "Save note", !draft.trim().is_empty()).clicked()
                        || !draft.trim().is_empty()
                            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
                    (save, button(ui, "Cancel", true).clicked())
                })
                .inner
            };
            let modal = match art {
                Some(art) => management::utility_dialog(
                    ctx,
                    art,
                    "playtest note",
                    &title,
                    vec2(430., 275.),
                    body,
                ),
                None => Modal::new("playtest note".into()).show(ctx, |ui| {
                    ui.set_width(365.);
                    ui.heading(title);
                    body(ui)
                }),
            };
            let (save, cancel) = modal.inner;
            if save {
                match write_text(&active.note.dir.join("note.txt"), draft.trim()) {
                    Ok(()) => {
                        let n = active.note.number;
                        self.active = None;
                        self.message(format!("Feedback #{n} saved"));
                    }
                    Err(e) => active.issue = Some(format!("Could not save note: {e}")),
                }
            } else if cancel || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                let dir = active.note.dir.clone();
                self.active = None;
                if let Err(e) = fs::remove_dir_all(dir) {
                    self.message(format!("Could not discard note: {e}"));
                }
            }
            ctx.request_repaint_after(Duration::from_millis(100));
            return true;
        }
        false
    }
    pub fn after(&mut self, ctx: &Context, art: Option<&Art>) {
        if let Some(mut capture) = self.capture.take() {
            let targets =
                ctx.data_mut(|d| d.remove_temp::<Option<Targets>>(targets_id()).flatten());
            capture.details["controls"] = json!(targets);
            if let Err(e) = write_text(
                &capture.note.dir.join("context.json"),
                &capture.details.to_string(),
            ) && let Some(active) = &mut self.active
            {
                active.issue = Some(format!("Context could not be saved: {e}"));
            }
            if let Some(pos) = capture.pointer {
                let painter =
                    ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("feedback pointer")));
                painter.circle_stroke(pos, 7., Stroke::new(3_f32, Color32::BLACK));
                painter.circle_stroke(pos, 7., Stroke::new(1.4_f32, Color32::YELLOW));
            }
            self.readback = Some((
                capture.note.clone(),
                ctx.graphics(Clone::clone),
                Instant::now(),
            ));
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(capture.note)));
            ctx.request_repaint();
            return;
        }
        if self.readback.is_some() {
            return;
        }
        let recording = self
            .active
            .as_ref()
            .filter(|a| matches!(a.input, Input::Voice(_)));
        if let Some(text) = recording
            .map(|a| format!("Recording note {} · F12 to save", a.note.number))
            .or_else(|| {
                self.notice
                    .as_ref()
                    .filter(|(_, t)| t.elapsed() < Duration::from_secs(5))
                    .map(|(s, _)| s.clone())
            })
        {
            Area::new("feedback status".into())
                .anchor(Align2::RIGHT_TOP, vec2(-10., 10.))
                .order(Order::Tooltip)
                .interactable(false)
                .show(ctx, |ui| {
                    let ink = if recording.is_some() {
                        Color32::LIGHT_RED
                    } else {
                        Color32::WHITE
                    };
                    Frame::NONE
                        .fill(Color32::from_rgb(15, 23, 30))
                        .stroke(Stroke::new(1_f32, Color32::from_rgb(106, 115, 120)))
                        .inner_margin(8)
                        .show(ui, |ui| {
                            if let Some(art) = art {
                                let width = art.fonts[1]
                                    .width(&text, 16.)
                                    .unwrap_or(420.)
                                    .clamp(105., 420.);
                                ui.set_width(width);
                                management::read_lines(
                                    ui,
                                    &art.fonts[1],
                                    &text,
                                    16.,
                                    ink,
                                    Align::Min,
                                );
                            } else {
                                ui.label(RichText::new(text).color(ink));
                            }
                        });
                });
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if !self.jobs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}
// Consume releases and repeat events as well: some full-screen views treat any key as Continue.
fn take_shortcut(ctx: &Context) -> Option<bool> {
    let mut shortcut = None;
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            if let Event::Key {
                key: Key::F12,
                pressed,
                repeat,
                modifiers,
                ..
            } = e
                && !(modifiers.ctrl || modifiers.command || modifiers.alt)
            {
                if *pressed && !*repeat {
                    shortcut = Some(modifiers.shift);
                }
                false
            } else {
                true
            }
        })
    });
    shortcut
}
fn save_image(note: &Note, image: &ColorImage) -> io::Result<()> {
    // A cancelled note may have already removed its directory.
    if !note.dir.is_dir() {
        return Ok(());
    }
    let mut file = tempfile::NamedTempFile::new_in(&note.dir)?;
    let rgba = image::RgbaImage::from_raw(
        image.width() as u32,
        image.height() as u32,
        image.pixels.iter().flat_map(|p| p.to_array()).collect(),
    )
    .ok_or_else(|| io::Error::other("Invalid screenshot dimensions"))?;
    rgba.write_to(file.as_file_mut(), image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    if note.dir.is_dir() {
        file.persist(note.dir.join("screen.png"))?;
    }
    Ok(())
}
impl Drop for Feedback {
    fn drop(&mut self) {
        if self
            .active
            .as_ref()
            .is_some_and(|a| matches!(a.input, Input::Voice(_)))
        {
            self.finish_voice();
        }
        if let Some(active) = self.active.take()
            && let Input::Text { draft, .. } = active.input
            && !draft.trim().is_empty()
        {
            let _ = write_text(&active.note.dir.join("note.txt"), draft.trim());
        }
        for job in self.jobs.drain(..) {
            let _ = job.join();
        }
    }
}

impl Client {
    fn feedback_view(&self) -> Value {
        let mut view = if self.in_setup {
            self.setup.feedback_view()
        } else {
            self.campaign
                .as_ref()
                .map_or(Value::Null, Campaign::feedback_view)
        };
        let overlay = if self.intro.is_some() {
            Some("Intro")
        } else if self.audio.settings_open {
            Some("Audio")
        } else if self.manager.is_some() {
            Some("Packs")
        } else if self.slots.is_some() {
            Some("Save / Load")
        } else if self.hall.is_some() {
            Some("Hall of Fame")
        } else if self.load_error.is_some() {
            Some("Load error")
        } else {
            None
        };
        if let Some(overlay) = overlay {
            view["client_overlay"] = json!(overlay);
        }
        view
    }
}
