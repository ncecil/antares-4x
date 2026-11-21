//! Little-endian archive and indexed sprite readers. Borrow entries from the archive.
use crate::RgbaImage;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid LBX data: {0}")]
pub struct DecodeError(&'static str);
type Result<T> = std::result::Result<T, DecodeError>;

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    data.split_off(..n).ok_or(DecodeError("truncated data"))
}
fn word(data: &mut &[u8]) -> Result<usize> {
    let b = take(data, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]) as usize)
}
fn offsets(data: &mut &[u8], count: usize, minimum: usize, end: usize) -> Result<Vec<usize>> {
    let mut previous = minimum;
    take(data, 4 * (count + 1))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| {
            let pos = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
            if pos < previous || pos > end {
                return Err(DecodeError("invalid offset table"));
            }
            previous = pos;
            Ok(pos)
        })
        .collect()
}

pub struct LbxArchive {
    data: Vec<u8>,
    offsets: Vec<usize>,
}
impl LbxArchive {
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut cursor = data.as_slice();
        let n = word(&mut cursor)?;
        if take(&mut cursor, 4)? != [0xad, 0xfe, 0, 0] {
            return Err(DecodeError("archive magic"));
        }
        word(&mut cursor)?;
        let offsets = offsets(&mut cursor, n, 8 + 4 * (n + 1), data.len())?;
        Ok(Self { data, offsets })
    }
    pub fn entry_count(&self) -> usize {
        self.offsets.len() - 1
    }
    pub fn entry(&self, index: usize) -> Result<&[u8]> {
        let pair = self
            .offsets
            .get(index..)
            .and_then(|rest| rest.get(..2))
            .ok_or(DecodeError("missing entry"))?;
        Ok(&self.data[pair[0]..pair[1]])
    }
}

pub type Palette = [[u8; 4]; 256];
fn colors(data: &mut &[u8], target: &mut [[u8; 4]]) -> Result<()> {
    let expand = |v: u8| (v << 2) | (v >> 4);
    for pixel in target {
        let bytes = take(data, 4)?;
        *pixel = [expand(bytes[1]), expand(bytes[2]), expand(bytes[3]), 255];
    }
    Ok(())
}
pub fn read_palette(mut entry: &[u8]) -> Result<Palette> {
    let mut palette = [[0; 4]; 256];
    colors(&mut entry, &mut palette)?;
    Ok(palette)
}

/// Decode the first presentation frame. Delta/junction flags need no prior canvas for frame zero.
pub fn decode_sprite(entry: &[u8], base: &Palette) -> Result<RgbaImage> {
    let mut cursor = entry;
    let width = word(&mut cursor)?;
    let height = word(&mut cursor)?;
    word(&mut cursor)?;
    let frames = take(&mut cursor, 2)?[0] as usize;
    word(&mut cursor)?;
    let flags = word(&mut cursor)?;
    // Bound expansion of malformed sparse RLE frames before allocating their canvas.
    if frames == 0 || width == 0 || height == 0 || width * height > 4096 * 4096 {
        return Err(DecodeError("invalid sprite dimensions or frame count"));
    }
    let table_end = 12 + 4 * (frames + 1);
    let table = offsets(&mut cursor, frames, table_end, entry.len())?;
    let mut palette = *base;
    if flags & 0x1000 != 0 {
        let mut local = &entry[table_end..table[0]];
        let start = word(&mut local)?;
        let count = word(&mut local)?;
        colors(
            &mut local,
            palette
                .get_mut(start..start + count)
                .ok_or(DecodeError("palette range"))?,
        )?;
    }
    let mut frame = &entry[table[0]..table[1]];
    let mut pixels = vec![0; width * height * 4];
    if flags & 0x0100 != 0 {
        for (&index, pixel) in take(&mut frame, width * height)?
            .iter()
            .zip(pixels.as_chunks_mut::<4>().0.iter_mut())
        {
            if index != 0 {
                pixel.copy_from_slice(&palette[index as usize]);
            }
        }
    } else {
        if word(&mut frame)? != 1 {
            return Err(DecodeError("frame marker"));
        }
        let mut y = word(&mut frame)?;
        let mut x = 0;
        loop {
            let length = word(&mut frame)?;
            let skip = word(&mut frame)?;
            if length == 0 {
                if skip == 1000 {
                    break;
                }
                y += skip;
                x = 0;
            } else {
                x += skip;
                if y >= height || x + length > width {
                    return Err(DecodeError("run outside sprite"));
                }
                let start = (y * width + x) * 4;
                for (&index, pixel) in take(&mut frame, length)?
                    .iter()
                    .zip(pixels[start..].as_chunks_mut::<4>().0.iter_mut())
                {
                    pixel.copy_from_slice(&palette[index as usize]);
                }
                take(&mut frame, length % 2)?;
                x += length;
            }
        }
    }
    Ok(RgbaImage {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}
