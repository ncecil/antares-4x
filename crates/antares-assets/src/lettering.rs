//! Runtime bitmap sheets from the installed English FONTS entry.
use crate::{DecodeError, RgbaImage};

const SHADE_LEVELS: [u8; 8] = [85, 255, 221, 196, 172, 149, 125, 101];

pub struct BitmapFont {
    pub sheet: RgbaImage,
    pub height: usize,
    pub cell: usize,
    pub spacing: usize,
    pub widths: [u8; 95],
}

impl BitmapFont {
    /// Apply the screen's eight indexed font colors to the decoded glyphs.
    pub fn colored_sheet(&self, palette: &crate::Palette, ramp: [u8; 8]) -> RgbaImage {
        let mut image = self.sheet.clone();
        for pixel in image.pixels.as_chunks_mut::<4>().0 {
            if pixel[3] != 0
                && let Some(shade) = SHADE_LEVELS.iter().position(|&value| value == pixel[0])
            {
                *pixel = palette[usize::from(ramp[shade])];
            }
        }
        image
    }
}

pub(crate) fn decode(entry: &[u8], style: usize) -> Result<BitmapFont, DecodeError> {
    let bad = DecodeError("invalid bitmap font");
    let header = entry.get(0x40..0x239c).ok_or(bad)?;
    let metric = |offset: usize| {
        let i = offset + 2 * style;
        usize::from(u16::from_le_bytes([header[i], header[i + 1]]))
    };
    let height = metric(0x52c);
    let spacing = metric(0x53c);
    let first = 0x55c + 256 * style + 32;
    let widths: [u8; 95] = header[first..first + 95].try_into().unwrap();
    let cell = usize::from(*widths.iter().max().unwrap()) + 8;
    if !(1..=64).contains(&height) || spacing > 8 || cell > 72 {
        return Err(DecodeError("bitmap font metrics"));
    }
    let stride = cell * 16;
    let mut pixels = vec![0; stride * height * 6 * 4];
    for (index, &width) in widths.iter().enumerate().filter(|(_, w)| **w != 0) {
        let offset = 0xb5c + 1024 * style + (index + 32) * 4;
        let pos = u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap());
        let mut data = entry[0x239c..]
            .get(pos as usize..)
            .unwrap_or_default()
            .iter();
        for y in 0..height {
            let mut x = 0;
            loop {
                match data.next().copied() {
                    Some(128) => break,
                    Some(skip @ 129..=255) => x += usize::from(skip - 128),
                    Some(shade @ 1..=8) if x < usize::from(width) + 8 => {
                        let at = ((index / 16 * height + y) * stride + index % 16 * cell + x) * 4;
                        let ink = SHADE_LEVELS[usize::from(shade - 1)];
                        pixels[at..at + 4].copy_from_slice(&[ink, ink, ink, 255]);
                        x += 1;
                    }
                    _ => return Err(DecodeError("invalid glyph row")),
                }
                if x > usize::from(width) + 8 {
                    return Err(DecodeError("glyph exceeds cell"));
                }
            }
        }
    }
    Ok(BitmapFont {
        sheet: RgbaImage {
            width: stride as u32,
            height: (height * 6) as u32,
            pixels,
        },
        cell,
        height,
        spacing,
        widths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode_width_skips_and_shades() {
        let mut data = vec![0; 0x239c];
        data[0x56c] = 1;
        data[0x59c + 65] = 2;
        data.extend([129, 2, 128]);
        let font = decode(&data, 0).unwrap();
        assert_eq!(font.widths[33], 2);
        assert_eq!(
            font.sheet
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] != 0)
                .count(),
            1
        );
        let mut palette = [[0; 4]; 256];
        palette[23] = [13, 24, 35, 255];
        let tinted = font.colored_sheet(&palette, [14, 23, 15, 15, 15, 15, 15, 15]);
        let mut painted = tinted
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] != 0);
        assert_eq!(painted.next(), Some(&palette[23]));
        assert_eq!(painted.next(), None);
        data.pop();
        assert!(decode(&data, 0).is_err());
    }
}
