//! Little-endian archive and indexed sprite readers. Borrow entries from the archive.
use crate::RgbaImage;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid LBX data: {0}")]
pub struct DecodeError(pub(crate) &'static str);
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
        Self::parse_directory(data, false)
    }
    pub(crate) fn parse_directory(data: Vec<u8>, optional_last_entry: bool) -> Result<Self> {
        let mut cursor = data.as_slice();
        let n = word(&mut cursor)?;
        if take(&mut cursor, 4)? != [0xad, 0xfe, 0, 0] {
            return Err(DecodeError("archive magic"));
        }
        word(&mut cursor)?;
        let offsets = offsets(&mut cursor, n, 8 + 4 * (n + 1), usize::MAX)?;
        let required_end = if optional_last_entry {
            n.saturating_sub(1)
        } else {
            n
        };
        if offsets[required_end] > data.len() {
            return Err(DecodeError("invalid offset table"));
        }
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
        self.data
            .get(pair[0]..pair[1])
            .ok_or(DecodeError("truncated archive entry"))
    }
}

/// Counted fixed-width names in STARNAME.LBX. Bytes after the first NUL are padding.
/// English entry of TECHNAME.LBX contains consecutive NUL-terminated tables.
/// HELP records contain a 103-byte header followed by a NUL-terminated paragraph.
pub(crate) fn help_topics(mut table: &[u8]) -> Result<Vec<String>> {
    let count = word(&mut table)?;
    let width = word(&mut table)?;
    if width <= 103 {
        return Err(DecodeError("invalid help record width"));
    }
    take(&mut table, count * width)?
        .chunks_exact(width)
        .map(|record| {
            let body = &record[103..];
            let end = body
                .iter()
                .position(|&b| b == 0)
                .ok_or(DecodeError("unterminated help text"))?;
            Ok(String::from_utf8_lossy(&body[..end]).replace('\r', "\n"))
        })
        .collect()
}

fn terminated_text(field: &[u8]) -> Result<String> {
    let end = field
        .iter()
        .position(|b| *b == 0)
        .ok_or(DecodeError("unterminated help label"))?;
    Ok(String::from_utf8_lossy(&field[..end]).into_owned())
}

pub(crate) fn reference_index(mut data: &[u8], limit: usize) -> Result<Vec<(String, usize)>> {
    let count = word(&mut data)?;
    if word(&mut data)? != 84 {
        return Err(DecodeError("invalid reference index width"));
    }
    take(&mut data, count * 84)?
        .as_chunks::<84>()
        .0
        .iter()
        .map(|row| {
            let id = u32::from_le_bytes(row[80..84].try_into().unwrap()) as usize;
            if id >= limit {
                return Err(DecodeError("invalid reference topic"));
            }
            Ok((terminated_text(&row[..80])?, id))
        })
        .collect()
}

pub(crate) fn help_titles(mut data: &[u8]) -> Result<Vec<String>> {
    let count = word(&mut data)?;
    let width = word(&mut data)?;
    if width <= 103 {
        return Err(DecodeError("invalid help record width"));
    }
    take(&mut data, count * width)?
        .chunks_exact(width)
        .map(|r| terminated_text(&r[..80]))
        .collect()
}

pub(crate) fn technology_names(data: &[u8]) -> Result<Vec<String>> {
    let names = data
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| {
            std::str::from_utf8(s)
                .map(str::to_owned)
                .map_err(|_| DecodeError("invalid English technology label"))
        })
        .collect::<Result<Vec<_>>>()?;
    if names.len() != 560 {
        return Err(DecodeError("expected 560 technology names"));
    }
    Ok(names)
}

pub(crate) fn nebula_mask(mut data: &[u8]) -> Result<(usize, Vec<bool>)> {
    let width = word(&mut data)?;
    let height = word(&mut data)?;
    if width == 0 || height == 0 {
        return Err(DecodeError("empty nebula collision shape"));
    }
    // Collision uses the original raw+16 alias, four bytes before the displayed bitmap.
    take(&mut data, 12)?;
    Ok((
        width,
        take(&mut data, width * height)?
            .iter()
            .map(|&v| v > 5)
            .collect(),
    ))
}

pub fn read_names(mut data: &[u8]) -> Result<Vec<String>> {
    let count = word(&mut data)?;
    let width = word(&mut data)?;
    if count == 0 || width == 0 {
        return Err(DecodeError("empty name table"));
    }
    take(&mut data, count * width)?
        .chunks_exact(width)
        .map(|slot| {
            let bytes = slot.split(|&b| b == 0).next().unwrap_or_default();
            let name = std::str::from_utf8(bytes)
                .map_err(|_| DecodeError("invalid star name"))?
                .trim();
            if name.is_empty() || name.chars().any(char::is_control) {
                return Err(DecodeError("invalid star name"));
            }
            Ok(name.to_owned())
        })
        .collect()
}

pub(crate) fn credits(mut data: &[u8]) -> Result<Vec<(String, String)>> {
    let count = word(&mut data)?;
    let width = word(&mut data)?;
    if width == 0 || count < 3 || count.is_multiple_of(2) {
        return Err(DecodeError("invalid credits table"));
    }
    let fields = take(&mut data, count * width)?;
    fields[width..]
        .chunks_exact(2 * width)
        .map(|pair| {
            Ok((
                terminated_text(&pair[..width])?,
                terminated_text(&pair[width..])?,
            ))
        })
        .collect()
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

/// Colony structures use the high sixteen indices to tint the ground below the sprite.
pub(crate) fn ground_palette(mut font: &[u8], base: &Palette) -> Result<Palette> {
    let mut palette = *base;
    for (slot, pixel) in palette[240..].iter_mut().enumerate() {
        let bytes = take(&mut font, 4)?;
        let [opacity, r, g, b] = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if slot == 0 {
            *pixel = [0, 0, 0, 128];
        } else {
            if opacity > 100 || [r, g, b].into_iter().any(|v| v > 64) {
                return Err(DecodeError("invalid colony tint"));
            }
            let channel = |v| (u16::from(v) * 255 / 64) as u8;
            *pixel = [
                channel(r),
                channel(g),
                channel(b),
                (u16::from(opacity) * 255 / 100) as u8,
            ];
        }
    }
    Ok(palette)
}

struct SpriteFrame<'a> {
    width: usize,
    height: usize,
    flags: usize,
    palette: Palette,
    frame: &'a [u8],
}

fn sprite_frame<'a>(entry: &'a [u8], base: &Palette, index: usize) -> Result<SpriteFrame<'a>> {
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
    Ok(SpriteFrame {
        width,
        height,
        flags,
        palette,
        frame: &entry[*table.get(index).ok_or(DecodeError("missing frame"))?
            ..*table.get(index + 1).ok_or(DecodeError("missing frame"))?],
    })
}

pub(crate) fn sprite_palette(entry: &[u8], base: &Palette) -> Result<Palette> {
    Ok(sprite_frame(entry, base, 0)?.palette)
}

/// Decode the first presentation frame, applying the entry's palette to the caller's base.
pub fn decode_sprite(entry: &[u8], base: &Palette) -> Result<RgbaImage> {
    decode_keyframe(entry, base, 0)
}
pub(crate) fn decode_keyframe(entry: &[u8], base: &Palette, index: usize) -> Result<RgbaImage> {
    let frame = sprite_frame(entry, base, index)?;
    let mut image = RgbaImage {
        width: frame.width as u32,
        height: frame.height as u32,
        pixels: vec![0; frame.width * frame.height * 4],
    };
    draw_frame(frame, &mut image.pixels)?;
    Ok(image)
}
/// Each facing starts with a complete hull followed by three engine-animation deltas.
pub(crate) fn combat_frames(entry: &[u8], palette: &Palette) -> Result<Vec<RgbaImage>> {
    let count = usize::from(
        *entry
            .get(6)
            .ok_or(DecodeError("missing combat sprite header"))?,
    )
    .min(20);
    let mut frames = Vec::with_capacity(count);
    let mut image = decode_keyframe(entry, palette, 0)?;
    for index in 0..count {
        let mut frame = sprite_frame(entry, palette, index)?;
        // DrawPictureToBitmap clears the heading and applies covered pixels,
        // including zero writes that erase the previous engine glow.
        if index % 4 == 0 || frame.flags & 0x0100 != 0 {
            image.pixels.fill(0);
        }
        frame.palette[0] = [0; 4];
        draw_frame(frame, &mut image.pixels)?;
        frames.push(image.clone());
    }
    Ok(frames)
}
fn draw_frame(frame: SpriteFrame<'_>, pixels: &mut [u8]) -> Result<()> {
    let SpriteFrame {
        width,
        height,
        flags,
        palette,
        mut frame,
    } = frame;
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
    Ok(())
}

// The audience introduction paints deltas over its previous frame. The
// completed room already contains the ambassador in the neutral pose.
/// Expand a delta animation through its ordered frames.
pub(crate) fn animation_frames(entry: &[u8], palette: &Palette) -> Result<Vec<RgbaImage>> {
    expand_frames(entry, palette, decode_sprite(entry, palette)?)
}
pub(crate) fn expand_frames(
    entry: &[u8],
    palette: &Palette,
    mut current: RgbaImage,
) -> Result<Vec<RgbaImage>> {
    let count = usize::from(entry[6]);
    if current
        .pixels
        .len()
        .checked_mul(count)
        .is_none_or(|bytes| bytes > 96 * 1024 * 1024)
    {
        return Err(DecodeError("animation exceeds decoded size limit"));
    }
    let mut frames = Vec::with_capacity(count);
    frames.push(current.clone());
    for i in 1..count {
        draw_frame(sprite_frame(entry, palette, i)?, &mut current.pixels)?;
        frames.push(current.clone());
    }
    Ok(frames)
}
pub(crate) fn animation_still(entry: &[u8], palette: &Palette) -> Result<RgbaImage> {
    let last = entry.get(6).copied().unwrap_or_default().saturating_sub(1);
    animation_frame(entry, palette, usize::from(last))
}
pub(crate) fn animation_frame(entry: &[u8], palette: &Palette, index: usize) -> Result<RgbaImage> {
    let mut still = decode_sprite(entry, palette)?;
    for i in 1..=index {
        draw_frame(sprite_frame(entry, palette, i)?, &mut still.pixels)?;
    }
    Ok(still)
}

/// Read the English statement variants. Bytes 0x80..0x83 stand for the rulers
/// and race names and are expanded by the client for the current audience.
pub(crate) fn audience_greeting(mut data: &[u8]) -> Result<(bool, Vec<String>)> {
    if word(&mut data)? != 1 || word(&mut data)? != 5202 {
        return Err(DecodeError("diplomatic statement table"));
    }
    let row = take(&mut data, 5202)?;
    if !(1..=26).contains(&row[1]) {
        return Err(DecodeError("diplomatic statement variants"));
    }
    let lines = row[2..]
        .as_chunks::<200>()
        .0
        .iter()
        .take(usize::from(row[1]))
        .map(|bytes| {
            let end = bytes
                .iter()
                .position(|&v| v == 0)
                .ok_or(DecodeError("unterminated greeting"))?;
            Ok(bytes[..end].iter().map(|&v| char::from(v)).collect())
        })
        .collect::<Result<_>>()?;
    Ok((row[0] != 0, lines))
}

pub(crate) fn officer_names(mut entry: &[u8]) -> Result<Vec<(String, String)>> {
    let count = word(&mut entry)?;
    let width = word(&mut entry)?;
    if width < 35 || count == 0 {
        return Err(DecodeError("invalid officer roster dimensions"));
    }
    let label = |field: &[u8]| {
        let field = field.split(|&b| b == 0).next().unwrap_or_default();
        String::from_utf8(field.to_vec()).map_err(|_| DecodeError("invalid English officer label"))
    };
    take(&mut entry, count * width)?
        .chunks_exact(width)
        .map(|r| Ok((label(&r[..15])?, label(&r[15..35])?)))
        .collect()
}
pub(crate) fn single_label(entry: &[u8]) -> Result<String> {
    Ok(String::from_utf8_lossy(message_record(entry)?).into_owned())
}
pub(crate) fn news_script(mut entry: &[u8]) -> Result<String> {
    if word(&mut entry)? != 1 {
        return Err(DecodeError("invalid news script"));
    }
    let width = word(&mut entry)?;
    let bytes = take(&mut entry, width)?;
    let end = bytes
        .iter()
        .position(|&b| b == 0)
        .ok_or(DecodeError("unterminated news script"))?;
    Ok(bytes[..end].iter().copied().map(char::from).collect())
}
pub(crate) fn message_record(mut entry: &[u8]) -> Result<&[u8]> {
    if word(&mut entry)? != 1 {
        return Err(DecodeError("invalid message bank"));
    }
    let width = word(&mut entry)?;
    let record = take(&mut entry, width)?;
    let end = record
        .iter()
        .position(|&b| b == 0)
        .filter(|&n| n != 0)
        .ok_or(DecodeError("missing message text"))?;
    Ok(&record[..end])
}
pub(crate) fn indexed_labels(mut entry: &[u8]) -> Result<Vec<String>> {
    if word(&mut entry)? != 1 {
        return Err(DecodeError("invalid string bank"));
    }
    let width = word(&mut entry)?;
    Ok(take(&mut entry, width)?
        .split(|&b| b == 0)
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect())
}
#[cfg(test)]
mod officer_assets {
    use super::*;
    #[test]
    fn message_requires_one_complete_terminated_record() {
        assert_eq!(single_label(&[1, 0, 4, 0, b'A', 0, b'X', 0]).unwrap(), "A");
        assert!(single_label(&[1, 0, 4, 0, b'A', 0]).is_err());
        assert!(single_label(&[1, 0, 1, 0, b'A']).is_err());
    }
    #[test]
    fn reference_index_checks_the_physical_topic_and_complete_row() {
        let mut table = vec![1, 0, 84, 0];
        table.extend_from_slice(b"Test\0");
        table.resize(84, 0);
        table.extend_from_slice(&2u32.to_le_bytes());
        assert_eq!(
            reference_index(&table, 3).unwrap(),
            vec![("Test".into(), 2)]
        );
        assert!(reference_index(&table, 2).is_err());
        assert!(reference_index(&table[..87], 3).is_err());
    }
    #[test]
    fn help_topics_follow_fixed_records_and_require_a_terminator() {
        let mut table = vec![1, 0, 109, 0];
        table.resize(107, 0);
        table.extend_from_slice(b"A\rB\0..");
        assert_eq!(help_topics(&table).unwrap(), vec!["A\nB"]);
        table[110] = b'!';
        assert!(help_topics(&table).is_err());
        assert!(help_topics(&table[..108]).is_err());
    }

    #[test]
    fn identity_fields_are_independent_and_truncation_is_rejected() {
        let mut data = vec![1, 0, 59, 0];
        let mut r = [0; 59];
        r[..4].copy_from_slice(b"Test");
        r[15..20].copy_from_slice(b"Pilot");
        data.extend(r);
        assert_eq!(
            officer_names(&data).unwrap(),
            vec![("Test".into(), "Pilot".into())]
        );
        assert!(officer_names(&data[..62]).is_err());
        assert_eq!(
            indexed_labels(&[1, 0, 5, 0, b'A', 0, 0, b'B', 0]).unwrap()[2],
            "B"
        );
    }
}
