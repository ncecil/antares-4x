//! Positioned colony art. BLDG and COLROADS frames are already projected onto the terrain.
use super::*;

pub struct SurfaceSprite {
    pub x: u32,
    pub y: u32,
    pub image: RgbaImage,
}

impl SurfaceSprite {
    fn crop(image: RgbaImage) -> Self {
        let stride = image.width as usize * 4;
        let (mut left, mut top, mut right, mut bottom) =
            (image.width as usize, image.height as usize, 0, 0);
        for (y, row) in image.pixels.chunks_exact(stride).enumerate() {
            let pixels = row.as_chunks::<4>().0;
            if let Some(x) = pixels.iter().position(|p| p[3] != 0) {
                left = left.min(x);
                right = right.max(pixels.iter().rposition(|p| p[3] != 0).unwrap() + 1);
                top = top.min(y);
                bottom = y + 1;
            }
        }
        if bottom == 0 {
            return Self {
                x: 0,
                y: 0,
                image: RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![0; 4],
                },
            };
        }
        let pixels = image.pixels[top * stride..bottom * stride]
            .chunks_exact(stride)
            .flat_map(|row| row[left * 4..right * 4].iter().copied())
            .collect();
        Self {
            x: left as u32,
            y: top as u32,
            image: RgbaImage {
                width: (right - left) as u32,
                height: (bottom - top) as u32,
                pixels,
            },
        }
    }
}

pub struct SurfaceLibrary {
    buildings: Vec<InstalledArchive>,
    roads: InstalledArchive,
    plants: InstalledArchive,
    orbitals: InstalledArchive,
    colors: Vec<Palette>,
    /// Corners in native scene coordinates, measured from the four bordering road images.
    pub plots: [[[f32; 2]; 4]; 36],
}

impl SurfaceLibrary {
    pub(super) fn load(
        install: &Installation,
        fonts: &InstalledArchive,
        base: &Palette,
    ) -> Result<Self, AssetError> {
        let terrain = install.archive("PLANETS.LBX")?;
        let colors = (0..30)
            .map(|n| {
                let pal = terrain.decode(n, |e| lbx::sprite_palette(e, base))?;
                fonts.decode(0, |e| lbx::ground_palette(e, &pal))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let roads = install.archive("COLROADS.LBX")?;
        // Each road edge has finite width. Fit its centerline inside the image,
        // ignoring the clipped ends, then intersect neighboring edges at the plot corner.
        let lines = (0..84)
            .map(|i| {
                roads.decode(i, |e| {
                    let sprite = SurfaceSprite::crop(decode_sprite(e, base)?);
                    let width = sprite.image.width as usize;
                    let mut samples = Vec::new();
                    for (y, row) in sprite.image.pixels.chunks_exact(width * 4).enumerate() {
                        let pixels = row.as_chunks::<4>().0;
                        if let (Some(l), Some(r)) = (
                            pixels.iter().position(|p| p[3] != 0),
                            pixels.iter().rposition(|p| p[3] != 0),
                        ) {
                            samples.push((
                                sprite.y as f32 + y as f32,
                                sprite.x as f32 + (l + r) as f32 * 0.5,
                            ));
                        }
                    }
                    if samples.len() < 2 {
                        return Err(DecodeError("missing colony road edge"));
                    }
                    let cut = samples.len() / 5;
                    let (ay, ax) = samples[cut];
                    let (by, bx) = samples[samples.len() - cut - 1];
                    let slope = (bx - ax) / (by - ay);
                    Ok((slope, ax - slope * ay))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let plots = std::array::from_fn(|slot| {
            let (col, row) = (slot % 6, slot / 6);
            let cross = |col_edge: usize, row_edge: usize| {
                let (a, b) = lines[col_edge * 6 + row];
                let (c, d) = lines[42 + col * 7 + row_edge];
                let y = (d - b) / (a - c);
                [a * y + b, y]
            };
            [
                cross(col, row),
                cross(col + 1, row),
                cross(col + 1, row + 1),
                cross(col, row + 1),
            ]
        });
        if plots.iter().flatten().flatten().any(|v| !v.is_finite()) {
            return Err(AssetError::Archive {
                path: roads.path.clone(),
                source: DecodeError("colony road edges do not enclose a plot"),
            });
        }
        Ok(Self {
            buildings: (0..5)
                .map(|i| install.archive(&format!("BLDG{i}.LBX")))
                .collect::<Result<_, _>>()?,
            roads,
            plants: install.archive("COLVEGGI.LBX")?,
            orbitals: install.archive("COLONY.LBX")?,
            colors,
            plots,
        })
    }

    fn palette(&self, terrain: usize) -> Result<&Palette, AssetError> {
        self.colors.get(terrain).ok_or_else(|| AssetError::Entry {
            path: self.roads.path.clone(),
            index: terrain,
            source: DecodeError("unknown terrain palette"),
        })
    }
    pub fn building(
        &self,
        product: usize,
        slot: usize,
        terrain: usize,
    ) -> Result<SurfaceSprite, AssetError> {
        if !(1..=48).contains(&product) || slot >= 36 {
            return Err(AssetError::Entry {
                path: self.buildings[0].path.clone(),
                index: slot,
                source: DecodeError("unknown building product or ground position"),
            });
        }
        let colors = self.palette(terrain)?;
        let (c, r) = (slot % 6, slot / 6);
        let variant = r * 6 + if r % 2 == 0 { c } else { 5 - c };
        self.buildings[(product - 1) / 10].decode((product - 1) % 10 * 36 + variant, |e| {
            decode_sprite(e, colors).map(SurfaceSprite::crop)
        })
    }
    pub fn road(&self, entry: usize, terrain: usize) -> Result<SurfaceSprite, AssetError> {
        let colors = self.palette(terrain)?;
        self.roads
            .decode(entry, |e| decode_sprite(e, colors).map(SurfaceSprite::crop))
    }
    pub fn plant(&self, entry: usize, terrain: usize) -> Result<RgbaImage, AssetError> {
        let colors = self.palette(terrain)?;
        self.plants.decode(entry, |e| decode_sprite(e, colors))
    }
    pub fn satellite(&self, entry: usize, terrain: usize) -> Result<SurfaceSprite, AssetError> {
        let colors = self.palette(terrain)?;
        self.orbitals
            .decode(entry, |e| decode_sprite(e, colors).map(SurfaceSprite::crop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_keeps_the_position_and_transparent_gaps() {
        let mut img = RgbaImage {
            width: 6,
            height: 5,
            pixels: vec![0; 120],
        };
        img.pixels[(2 * 6 + 1) * 4 + 3] = 255;
        img.pixels[(3 * 6 + 4) * 4 + 3] = 128;
        let sprite = SurfaceSprite::crop(img);
        assert_eq!(
            (sprite.x, sprite.y, sprite.image.width, sprite.image.height),
            (1, 2, 4, 2)
        );
        assert_eq!(sprite.image.pixels[3], 255);
        assert_eq!(sprite.image.pixels[7], 0);
        assert_eq!(sprite.image.pixels[31], 128);
    }
}
