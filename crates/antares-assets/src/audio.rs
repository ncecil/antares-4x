//! Installed SOUND and STREAM entries contain RIFF PCM, sometimes with trailing metadata.
use super::{AssetError, DecodeError, Installation, InstalledArchive};
use std::{
    num::{NonZeroU16, NonZeroU32},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AudioBank {
    Sound,
    Stream,
    StreamHd,
}
impl AudioBank {
    fn filename(self) -> &'static str {
        match self {
            Self::Sound => "SOUND.LBX",
            Self::Stream => "STREAM.LBX",
            Self::StreamHd => "STREAMHD.LBX",
        }
    }
}

pub struct AudioLibrary {
    install: Installation,
    archives: [Option<InstalledArchive>; 3],
}
impl AudioLibrary {
    pub fn open(path: &Path) -> Result<Self, AssetError> {
        Ok(Self {
            install: Installation::open(path)?,
            archives: [None, None, None],
        })
    }
    pub fn sample(&mut self, bank: AudioBank, entry: usize) -> Result<Pcm, AssetError> {
        let slot = &mut self.archives[bank as usize];
        if slot.is_none() {
            *slot = Some(self.install.archive(bank.filename())?);
        }
        slot.as_ref().unwrap().decode(entry, decode_pcm)
    }
}

#[derive(Debug)]
pub struct Pcm {
    pub channels: NonZeroU16,
    pub rate: NonZeroU32,
    pub bits: u16,
    pub samples: Vec<f32>,
}

fn u32_at(bytes: &[u8], start: usize) -> u32 {
    u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
}
fn u16_at(bytes: &[u8], start: usize) -> u16 {
    u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap())
}
pub fn decode_pcm(bytes: &[u8]) -> Result<Pcm, DecodeError> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(DecodeError("expected RIFF WAVE audio"));
    }
    let size = u32_at(bytes, 4) as usize;
    let mut chunks = bytes
        .get(8..)
        .and_then(|b| b.get(..size))
        .and_then(|b| b.get(4..))
        .ok_or(DecodeError("truncated RIFF envelope"))?;
    let mut format = None;
    let mut payload = None;
    while !chunks.is_empty() {
        let header = chunks
            .split_off(..8)
            .ok_or(DecodeError("truncated WAVE chunk header"))?;
        let len = u32_at(header, 4) as usize;
        let chunk = chunks
            .split_off(..len)
            .ok_or(DecodeError("truncated WAVE chunk"))?;
        if len % 2 == 1 {
            chunks
                .split_off(..1)
                .ok_or(DecodeError("missing WAVE padding"))?;
        }
        match &header[..4] {
            b"fmt " => {
                if format.is_some() || len < 16 || u16_at(chunk, 0) != 1 {
                    return Err(DecodeError("expected one PCM format chunk"));
                }
                let channels = u16_at(chunk, 2);
                let rate = u32_at(chunk, 4);
                let bits = u16_at(chunk, 14);
                if !(1..=2).contains(&channels)
                    || !(4000..=192000).contains(&rate)
                    || !matches!(bits, 8 | 16)
                {
                    return Err(DecodeError("unsupported PCM channels, rate or depth"));
                }
                let align = channels * (bits / 8);
                if u16_at(chunk, 12) != align || u32_at(chunk, 8) != rate * u32::from(align) {
                    return Err(DecodeError("invalid PCM alignment"));
                }
                format = Some((channels, rate, bits, align));
            }
            b"data" if payload.is_some() => return Err(DecodeError("duplicate PCM data")),
            b"data" => payload = Some(chunk),
            _ => {}
        }
    }
    let (channels, rate, bits, align) = format.ok_or(DecodeError("missing PCM format"))?;
    let data = payload.ok_or(DecodeError("missing PCM data"))?;
    if data.is_empty() || !data.len().is_multiple_of(usize::from(align)) {
        return Err(DecodeError("incomplete PCM frames"));
    }
    let samples = if bits == 8 {
        data.iter().map(|v| (f32::from(*v) - 128.) / 128.).collect()
    } else {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|v| f32::from(i16::from_le_bytes(*v)) / 32768.)
            .collect()
    };
    Ok(Pcm {
        channels: channels.try_into().unwrap(),
        rate: rate.try_into().unwrap(),
        bits,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_stereo_and_truncated_chunks() {
        let bytes = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x22\x56\0\0\x88\x58\x01\0\x04\0\x10\0data\x04\0\0\0\0\x80\0\x40";
        let pcm = decode_pcm(bytes).unwrap();
        assert_eq!(
            (pcm.channels.get(), pcm.rate.get(), pcm.bits),
            (2, 22050, 16)
        );
        assert_eq!(pcm.samples, [-1., 0.5]);
        for end in 0..bytes.len() {
            assert!(decode_pcm(&bytes[..end]).is_err());
        }
        let mut invalid = *bytes;
        invalid[32] = 1;
        assert!(decode_pcm(&invalid).is_err());
    }
}
