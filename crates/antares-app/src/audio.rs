use antares_assets::audio::{AudioBank, AudioLibrary};
use eframe::egui::{self, Context};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer};
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Galaxy(usize),
    Audience(usize),
    Battle,
    Design,
    Science,
    Council,
    Movie,
    News,
    Incursion,
}
impl Track {
    fn resource(self) -> (AudioBank, usize) {
        match self {
            Self::Audience(n) => (AudioBank::StreamHd, n),
            Self::Galaxy(n) => (AudioBank::Stream, n),
            Self::Battle => (
                AudioBank::Stream,
                4 + (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    % 3) as usize,
            ),
            Self::Design => (AudioBank::Stream, 8),
            Self::Science => (AudioBank::StreamHd, 17),
            Self::Incursion => (AudioBank::StreamHd, 20),
            Self::Council => (AudioBank::StreamHd, 19),
            Self::Movie => unreachable!("movie audio comes from its own soundtrack"),
            Self::News => (AudioBank::StreamHd, 18),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Levels {
    music: u8,
    sound: u8,
    muted: bool,
}
impl Default for Levels {
    fn default() -> Self {
        Self {
            music: 60,
            sound: 80,
            muted: false,
        }
    }
}
impl Levels {
    fn gain(self, volume: u8) -> f32 {
        if self.muted {
            0.
        } else {
            f32::from(volume.min(100)) / 100.
        }
    }
}

pub fn profile_dir() -> PathBuf {
    env::var_os("ANTARES_PROFILE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
                })
                .join("antares")
        })
}
struct LandingVoice {
    player: Player,
    fade: Option<(Instant, Duration)>,
}
impl LandingVoice {
    fn gain(&self) -> f32 {
        self.fade.map_or(1., |(start, duration)| {
            (1. - start.elapsed().as_secs_f32() / duration.as_secs_f32()).max(0.)
        })
    }
}
struct Output {
    title: Option<Player>,
    engine: Option<LandingVoice>,
    landing: [Option<LandingVoice>; 4],
    music: Player,
    sound: Player,
    device: MixerDeviceSink,
    errors: mpsc::Receiver<String>,
}
impl Output {
    fn open() -> Result<Self, String> {
        let (tx, errors) = mpsc::channel();
        // CPAL's default_host() assumes ALSA initialization succeeds, including
        // when the configuration is unavailable. Open that same host fallibly.
        #[cfg(target_os = "linux")]
        let builder = {
            use rodio::cpal::{HostId, host_from_id, traits::HostTrait};
            let host = host_from_id(HostId::Alsa)
                .map_err(|e| format!("Check ALSA configuration and retry: {e}"))?;
            let device = host
                .default_output_device()
                .ok_or("Select an audio output device and retry")?;
            DeviceSinkBuilder::from_device(device)
        };
        #[cfg(not(target_os = "linux"))]
        let builder = DeviceSinkBuilder::from_default_device();
        let device = builder
            .and_then(|b| {
                b.with_error_callback(move |e| {
                    let _ = tx.send(e.to_string());
                })
                .open_sink_or_fallback()
            })
            .map_err(|e| format!("Select an audio output device and retry: {e}"))?;
        Ok(Self {
            title: None,
            engine: None,
            landing: Default::default(),
            music: Player::connect_new(device.mixer()),
            sound: Player::connect_new(device.mixer()),
            device,
            errors,
        })
    }
}
pub struct Audio {
    library: Result<AudioLibrary, String>,
    output: Option<Output>,
    pub settings_open: bool,
    diagnostic: Option<String>,
    levels: Levels,
    path: PathBuf,
    playing: Option<Track>,
    fade_start: Option<f64>,
    background: Track,
    cues: std::collections::BTreeMap<usize, SamplesBuffer>,
}

impl Audio {
    pub fn new(dir: &Path) -> Self {
        let path = profile_dir().join("audio.json");
        let prefs = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Levels::default()),
            Err(e) => Err(e),
        };
        let mut this = Self {
            library: AudioLibrary::open(dir).map_err(|e| e.to_string()),
            output: None,
            settings_open: false,
            diagnostic: prefs
                .as_ref()
                .err()
                .map(|e| format!("Read {}: {e}", path.display())),
            levels: prefs.unwrap_or_default(),
            path,
            playing: None,
            fade_start: None,
            background: Track::Galaxy(
                1 + (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    % 3) as usize,
            ),
            cues: Default::default(),
        };
        this.reopen();
        this
    }
    fn warn(&mut self, message: String) {
        eprintln!("Antares 4X audio: {message}");
        self.diagnostic = Some(message);
    }
    fn reopen(&mut self) {
        self.playing = None;
        self.fade_start = None;
        match Output::open() {
            Ok(o) => self.output = Some(o),
            Err(e) => {
                self.output = None;
                self.warn(e);
            }
        }
        self.apply_levels();
    }
    fn apply_levels(&self) {
        if let Some(o) = &self.output {
            o.music.set_volume(self.levels.gain(self.levels.music));
            o.sound.set_volume(self.levels.gain(self.levels.sound));
            for voice in o.landing.iter().chain(std::iter::once(&o.engine)).flatten() {
                voice
                    .player
                    .set_volume(voice.gain() * self.levels.gain(self.levels.sound));
            }
        }
    }
    fn load(&mut self, bank: AudioBank, index: usize) -> Result<SamplesBuffer, String> {
        let pcm = self
            .library
            .as_mut()
            .map_err(|e| e.clone())?
            .sample(bank, index)
            .map_err(|e| format!("{e}. Check this archive in the selected MOO2 install."))?;
        Ok(SamplesBuffer::new(pcm.channels, pcm.rate, pcm.samples))
    }
    pub fn update(&mut self, ctx: &Context, context: Option<Track>) {
        if let Some(e) = self.output.as_ref().and_then(|o| o.errors.try_recv().ok()) {
            self.output = None;
            self.warn(format!("Audio output lost: {e}. Open Audio and retry."));
        }
        if let Some(o) = &mut self.output {
            for slot in o.landing.iter_mut().chain(std::iter::once(&mut o.engine)) {
                if let Some(voice) = slot {
                    let gain = voice.gain();
                    if gain <= 0. || voice.player.empty() {
                        *slot = None;
                    } else if voice.fade.is_some() {
                        voice
                            .player
                            .set_volume(gain * self.levels.gain(self.levels.sound));
                        ctx.request_repaint_after(Duration::from_millis(16));
                    }
                }
            }
        }
        let track = context.unwrap_or(self.background);
        if track != Track::Battle
            && let Some(o) = &mut self.output
        {
            o.engine = None;
        }
        let Some(output) = &self.output else {
            return;
        };
        if self.playing == Some(Track::Science)
            && track == self.background
            && output.music.len() == 1
        {
            // The once-only science selection has already yielded to its queued background.
            self.playing = Some(track);
        }
        if self.playing == Some(track) {
            if self.fade_start.take().is_some() {
                self.apply_levels();
            }
            return;
        }
        if track == Track::Movie {
            self.stop_movie();
            return;
        }
        if !output.music.empty() && self.levels.gain(self.levels.music) > 0. {
            let now = ctx.input(|i| i.time);
            let gain = (1. - (now - *self.fade_start.get_or_insert(now)) / 0.16).clamp(0., 1.);
            output
                .music
                .set_volume(self.levels.gain(self.levels.music) * gain as f32);
            if gain > 0. {
                ctx.request_repaint_after(Duration::from_millis(16));
                return;
            }
        }
        self.fade_start = None;
        self.playing = Some(track);
        let (bank, id) = track.resource();
        match self.load(bank, id) {
            Ok(source) => {
                let o = self.output.as_mut().unwrap();
                o.music = Player::connect_new(o.device.mixer());
                o.music.set_volume(self.levels.gain(self.levels.music));
                let fade = Duration::from_millis(160);
                if track == Track::Science {
                    o.music.append(source.fade_in(fade));
                    let (bank, id) = self.background.resource();
                    match self.load(bank, id) {
                        Ok(bg) => self
                            .output
                            .as_ref()
                            .unwrap()
                            .music
                            .append(bg.repeat_infinite().fade_in(fade)),
                        Err(e) => self.warn(e),
                    }
                } else {
                    o.music.append(source.repeat_infinite().fade_in(fade));
                }
            }
            Err(e) => self.warn(e),
        }
    }
    pub fn stop_movie(&mut self) {
        self.playing = Some(Track::Movie);
        self.fade_start = None;
        if let Some(o) = &self.output {
            o.music.stop();
        }
    }
    pub fn movie_audio(&mut self, pcm: Vec<u8>) {
        self.stop_movie();
        if let Some(o) = &mut self.output {
            o.music = Player::connect_new(o.device.mixer());
            o.music.set_volume(self.levels.gain(self.levels.music));
            let samples: Vec<f32> = pcm
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.)
                .collect();
            o.music.append(SamplesBuffer::new(
                2.try_into().unwrap(),
                22050.try_into().unwrap(),
                samples,
            ));
        }
    }
    pub fn combat(&mut self, cues: Vec<antares_sim::CombatCue>, c: &antares_sim::ContentRegistry) {
        use antares_sim::CombatCue;
        let mut samples = vec![];
        for cue in cues {
            let (id, offset_hz) = match cue {
                CombatCue::EngineStop => {
                    if let Some(v) = self.output.as_mut().and_then(|o| o.engine.as_mut()) {
                        v.fade = Some((Instant::now(), Duration::from_millis(150)));
                    }
                    continue;
                }
                CombatCue::Sample(31) => {
                    if let Some(sample) = self.cue_sample(31)
                        && let Some(o) = &mut self.output
                    {
                        let player = Player::connect_new(o.device.mixer());
                        player.set_volume(self.levels.gain(self.levels.sound));
                        player.append(sample.repeat_infinite());
                        o.engine = Some(LandingVoice { player, fade: None });
                    }
                    continue;
                }
                CombatCue::Sample(id) => (id, 0),
                CombatCue::Boarding => (67, 0),
                CombatCue::Shield => (38, 0),
                CombatCue::ShieldContact { hull, reflected } => {
                    (if reflected { 42 } else { 38 }, -2500 * i32::from(hull))
                }
                CombatCue::Impact => (29, 0),
                CombatCue::Weapon(key) => {
                    let Some(w) = c.equipment.weapons.iter().find(|w| w.id == key) else {
                        continue;
                    };
                    let Some(id) = w.sound else { continue };
                    (id, w.sound_offset_hz)
                }
            };
            if !samples.contains(&(id, offset_hz)) {
                samples.push((id, offset_hz));
            }
        }
        for (id, offset_hz) in samples {
            if let Some(sample) = self.cue_sample(id)
                && let Some(o) = &self.output
            {
                let voice = Player::connect_new(o.device.mixer());
                voice.set_volume(self.levels.gain(self.levels.sound));
                let rate = sample.sample_rate().get() as f32;
                voice.set_speed(((rate + offset_hz as f32) / rate).max(1. / rate));
                voice.append(sample);
                voice.detach();
            }
        }
    }
    fn cue_sample(&mut self, id: usize) -> Option<SamplesBuffer> {
        if self.output.is_none() || self.levels.gain(self.levels.sound) == 0. {
            return None;
        }
        if !self.cues.contains_key(&id) {
            match self.load(AudioBank::Sound, id) {
                Ok(sample) => {
                    self.cues.insert(id, sample);
                }
                Err(e) => {
                    self.warn(e);
                    return None;
                }
            }
        }
        self.cues.get(&id).cloned()
    }
    pub fn cue(&mut self, id: usize) {
        if let Some(sample) = self.cue_sample(id) {
            self.output.as_ref().unwrap().sound.append(sample);
        }
    }
    pub fn title_cue(&mut self, id: usize) {
        let sample = self.cue_sample(id);
        if let Some(output) = &mut self.output {
            output.title = sample.map(|sample| {
                let player = Player::connect_new(output.device.mixer());
                player.set_volume(self.levels.gain(self.levels.sound));
                player.append(sample);
                player
            });
        }
    }
    pub fn finish_title(&mut self) {
        if let Some(player) = self.output.as_mut().and_then(|o| o.title.take()) {
            player.detach();
        }
    }
    /// The two descent engines and their touchdown replacements have independent handles.
    pub fn landing_cue(&mut self, slot: usize) {
        if slot >= 2
            && let Some(o) = &mut self.output
            && let Some(voice) = &mut o.landing[slot - 2]
        {
            voice.fade = Some((Instant::now(), Duration::from_millis(320)));
        }
        if let Some(sample) = self.cue_sample(if slot < 2 { 58 } else { 57 }) {
            let o = self.output.as_mut().unwrap();
            let player = Player::connect_new(o.device.mixer());
            player.set_volume(self.levels.gain(self.levels.sound));
            player.append(sample);
            o.landing[slot] = Some(LandingVoice { player, fade: None });
        }
    }
    pub fn finish_landing(&mut self) {
        if let Some(o) = &mut self.output {
            for voice in o.landing.iter_mut().flatten() {
                voice.fade = Some((Instant::now(), Duration::from_millis(120)));
            }
        }
    }
    fn save(&self) -> io::Result<()> {
        let dir = self.path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(tmp.as_file(), &self.levels)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)?;
        Ok(())
    }
    pub fn volume(&self, music: bool) -> u8 {
        if music {
            self.levels.music
        } else {
            self.levels.sound
        }
    }
    pub fn set_volume(&mut self, music: bool, level: u8) {
        if level == self.volume(music) {
            return;
        }
        let previous = self.levels;
        if music {
            self.levels.music = level;
        } else {
            self.levels.sound = level;
        }
        self.publish_levels(previous);
    }
    fn publish_levels(&mut self, previous: Levels) {
        if let Err(e) = self.save() {
            self.levels = previous;
            self.warn(format!("Save audio settings: {e}"));
        }
        self.apply_levels();
    }
    pub fn controls(&mut self, ctx: &Context, a: &crate::art::Art) {
        if !self.settings_open {
            return;
        }
        use crate::management::{action_key, utility_dialog};
        let m = utility_dialog(
            ctx,
            a,
            "audio output",
            "Audio output",
            egui::vec2(
                425.,
                if self.diagnostic.is_some() {
                    280.
                } else {
                    215.
                },
            ),
            |ui| {
                let previous = self.levels;
                for (label, value) in [
                    ("Music", &mut self.levels.music),
                    ("Sound", &mut self.levels.sound),
                ] {
                    ui.horizontal(|ui| {
                        let (_, r) = ui.allocate_space(egui::vec2(64., 24.));
                        a.text
                            .body
                            .paint(ui.painter(), r, label, 18., egui::Color32::WHITE);
                        let (area, _) =
                            ui.allocate_exact_size(egui::vec2(150., 13.), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(area, 0., egui::Color32::from_rgb(13, 25, 22));
                        *value = crate::console::volume_bar(ui, a, area, label, *value, true).0;
                        let (_, number) = ui.allocate_space(egui::vec2(34., 22.));
                        a.text.body.paint_plain(
                            ui.painter(),
                            number,
                            &value.to_string(),
                            15.,
                            egui::Color32::WHITE,
                            egui::Align::Center,
                        );
                    });
                }
                ui.horizontal(|ui| {
                    if action_key(
                        ui,
                        a,
                        if self.levels.muted { "Unmute" } else { "Mute" },
                        true,
                    )
                    .clicked()
                    {
                        self.levels.muted ^= true;
                    }
                    if action_key(ui, a, "Preview sound", true).clicked() {
                        self.cue(40);
                    }
                });
                if previous.music != self.levels.music
                    || previous.sound != self.levels.sound
                    || previous.muted != self.levels.muted
                {
                    self.publish_levels(previous);
                }
                if let Some(d) = &self.diagnostic {
                    egui::ScrollArea::vertical()
                        .max_height(52.)
                        .show(ui, |ui| crate::management::reading(ui, a, d));
                }
                ui.horizontal(|ui| {
                    if action_key(ui, a, "Retry audio output", true).clicked() {
                        self.diagnostic = None;
                        self.reopen();
                    }
                    action_key(ui, a, "Return", true).clicked()
                })
                .inner
            },
        );
        self.settings_open = !(m.inner || m.should_close());
    }
}
