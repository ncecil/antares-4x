//! Read installed Smacker films through the system FFmpeg decoder. Frames are streamed
//! through a bounded OS pipe so skipping a film does not decode its remaining frames.
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

pub struct Movie {
    child: Child,
    count: u32,
    pub size: [usize; 2],
    pub period: Duration,
    pub pixels: Vec<u8>,
    shown: u32,
}
impl Movie {
    /// The returned soundtrack is stereo signed 16-bit PCM at 22,050 Hz.
    pub fn open(dir: &Path, file: &str) -> io::Result<(Self, Vec<u8>)> {
        let path = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(file))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Check {file} in the selected installation"),
                )
            })?
            .path();
        let mut header = [0; 20];
        fs::File::open(&path)?.read_exact(&mut header)?;
        let word = |at| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        let size = [word(4) as usize, word(8) as usize];
        let count = word(12);
        let speed = word(16) as i32;
        let raid = file.eq_ignore_ascii_case("ANATKFIN.LBX");
        let expected = if raid { [288, 208] } else { [480, 160] };
        if &header[..4] != b"SMK2" || size != expected || count == 0 || speed == 0 {
            return Err(io::Error::other("Invalid MOO2 movie header"));
        }
        let period = Duration::from_micros(
            u64::from(speed.unsigned_abs()) * if speed < 0 { 10 } else { 1000 },
        );
        let decoder = || {
            let mut cmd = Command::new("ffmpeg");
            cmd.args(["-nostdin", "-loglevel", "error", "-threads", "1", "-i"])
                .arg(&path);
            cmd
        };
        let pcm = decoder()
            .args(["-vn", "-f", "s16le", "-ac", "2", "-ar", "22050", "pipe:1"])
            .output()
            .map_err(|e| io::Error::other(format!("Install FFmpeg to play {file}: {e}")))?;
        if !pcm.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&pcm.stderr).into_owned(),
            ));
        }
        let child = decoder()
            .args([
                "-an", "-threads", "1", "-pix_fmt", "rgba", "-f", "rawvideo", "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        Ok((
            Self {
                child,
                count: if raid {
                    count.saturating_sub(1).max(1)
                } else {
                    count
                },
                size,
                period,
                pixels: vec![0; size[0] * size[1] * 4],
                shown: 0,
            },
            pcm.stdout,
        ))
    }
    pub fn finished(&self, elapsed: Duration) -> bool {
        self.shown == self.count
            && elapsed.as_micros() / self.period.as_micros() >= u128::from(self.count)
    }
    pub fn advance(&mut self, elapsed: Duration) -> io::Result<bool> {
        let due =
            (elapsed.as_micros() / self.period.as_micros() + 1).min(u128::from(self.count)) as u32;
        if self.shown >= due {
            return Ok(false);
        }
        while self.shown < due {
            self.child
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut self.pixels)?;
            self.shown += 1;
        }
        Ok(true)
    }
}
impl Drop for Movie {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
