//! The recorder only owns a pipe. Losing the game process closes its reader.
use std::{
    fs,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::{self, JoinHandle},
};

pub struct Recorder {
    child: Child,
    writer: Option<JoinHandle<io::Result<u32>>>,
    path: PathBuf,
}
impl Recorder {
    pub fn start(dir: &Path) -> io::Result<Self> {
        let mut wav = hound::WavWriter::create(
            dir.join("voice.wav"),
            hound::WavSpec {
                channels: 1,
                sample_rate: 16_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .map_err(io::Error::other)?;
        let log = fs::File::create(dir.join("microphone.log"))?;
        let mut command = Command::new("parec");
        // A requested source must fail explicitly if it is unavailable. Pulse
        // can otherwise silently substitute the system microphone.
        if let Some(source) = std::env::var_os("PULSE_SOURCE") {
            command.arg("--device").arg(source);
        }
        let mut child = command
            .args([
                "--raw",
                "--format=s16le",
                "--channels=1",
                "--rate=16000",
                "--latency-msec=25",
                "--client-name=Antares 4X feedback",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .inspect_err(|_| {
                let _ = fs::remove_file(dir.join("voice.wav"));
            })?;
        let output = child.stdout.take().expect("piped recorder output");
        let writer = thread::spawn(move || {
            let mut bytes = BufReader::new(output).bytes();
            while let Some(lo) = bytes.next() {
                let Some(hi) = bytes.next() else { break };
                wav.write_sample(i16::from_le_bytes([lo?, hi?]))
                    .map_err(io::Error::other)?;
                if wav.duration().is_multiple_of(16_000) {
                    wav.flush().map_err(io::Error::other)?;
                }
            }
            let samples = wav.duration();
            wav.finalize().map_err(io::Error::other)?;
            Ok(samples)
        });
        Ok(Self {
            child,
            writer: Some(writer),
            path: dir.to_owned(),
        })
    }
    pub fn ended(&mut self) -> bool {
        self.child.try_wait().is_ok_and(|s| s.is_some())
    }
    pub fn stop(&mut self) -> io::Result<()> {
        let _ = self.child.kill();
        self.child.wait()?;
        if let Some(writer) = self.writer.take() {
            let samples = writer
                .join()
                .map_err(|_| io::Error::other("Audio writer stopped"))??;
            if samples == 0 {
                let _ = fs::remove_file(self.path.join("voice.wav"));
                let detail =
                    fs::read_to_string(self.path.join("microphone.log")).unwrap_or_default();
                return Err(io::Error::other(format!(
                    "No microphone samples. {}",
                    detail.trim()
                )));
            }
        }
        Ok(())
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        if self.writer.is_some() {
            let _ = self.stop();
        }
    }
}

pub fn transcribe(dir: &Path) -> io::Result<()> {
    let output = Command::new("voxtype")
        .args([
            "-q",
            "--whisper-mode",
            "local",
            "transcribe",
            "--engine",
            "whisper",
        ])
        .arg(dir.join("voice.wav"))
        .stdin(Stdio::null())
        .output()?;
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(
            diagnostic
                .lines()
                .last()
                .unwrap_or("Whisper failed")
                .to_owned(),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Voxtype's file command writes a progress header followed by a blank line.
    let transcript = stdout
        .split_once("\n\n")
        .map_or(stdout.as_ref(), |(_, text)| text)
        .trim();
    if transcript.is_empty() {
        return Err(io::Error::other("No speech recognized"));
    }
    super::write_text(&dir.join("transcript.txt"), transcript)
}
