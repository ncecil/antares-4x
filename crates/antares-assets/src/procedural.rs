use crate::{RgbaImage, ShipIconKind};

fn paint(w: u32, h: u32, sample: impl Fn(f32, f32) -> [u8; 4]) -> RgbaImage {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend(sample(
                (2. * x as f32 + 1.) / w as f32 - 1.,
                (2. * y as f32 + 1.) / h as f32 - 1.,
            ));
        }
    }
    RgbaImage {
        width: w,
        height: h,
        pixels,
    }
}
const STARS: [[u8; 3]; 6] = [
    [80, 161, 255],
    [214, 232, 255],
    [255, 216, 92],
    [255, 144, 65],
    [255, 90, 84],
    [200, 137, 105],
];
const PLANETS: [[u8; 3]; 10] = [
    [135, 182, 71],
    [174, 95, 146],
    [151, 142, 133],
    [218, 167, 94],
    [154, 195, 208],
    [60, 127, 213],
    [80, 145, 110],
    [187, 127, 84],
    [68, 161, 166],
    [79, 190, 132],
];
pub fn star(class: usize, size: u32) -> RgbaImage {
    paint(size, size, |x, y| {
        let radius = x.hypot(y);
        let core = (1. - radius * 3.).clamp(0., 1.);
        let [r, g, b] = STARS[class].map(|c| (c as f32 + (255 - c) as f32 * core) as u8);
        [
            r,
            g,
            b,
            (255. * (1. - radius).clamp(0., 1.).powf(1.6)) as u8,
        ]
    })
}
pub fn planet(climate: usize, variant: usize) -> RgbaImage {
    paint(48, 48, |x, y| {
        let rad = x * x + y * y;
        if rad >= 1. {
            return [0; 4];
        }
        let z = (1. - rad).sqrt();
        let relief = (x * 9. + (y * 12. + variant as f32 * 2.).sin() * 2.).sin() * 0.08;
        let light = (0.23 + (-x * 0.48 - y * 0.42 + z * 0.72).max(0.) + relief).max(0.);
        let rim = (1. - z).powi(5) * 64.;
        let [r, g, b] = PLANETS[climate].map(|c| (c as f32 * light + rim) as u8);
        [r, g, b, ((1. - rad) * 2400.).min(255.) as u8]
    })
}
pub fn ship(kind: ShipIconKind) -> RgbaImage {
    paint(32, 20, |x, y| {
        let t = (x + 1.) / 2.;
        let half = match kind {
            ShipIconKind::Scout => (1. - t) * 0.70,
            ShipIconKind::Colony => (1. - x * x).sqrt() * 0.76,
            ShipIconKind::Frigate => {
                (1. - t) * 0.84 + if (0.2..0.48).contains(&t) { 0.23 } else { 0. }
            }
            ShipIconKind::Destroyer => {
                if (0.18..0.68).contains(&t) {
                    0.82
                } else {
                    (1. - t) * 0.52
                }
            }
        };
        if y.abs() > half {
            [0; 4]
        } else if t < 0.14 {
            [83, 196, 255, 255]
        } else if y.abs() < 0.13 {
            [222, 240, 250, 255]
        } else {
            [127, 161, 192, 255]
        }
    })
}
pub fn backdrop(layer: usize) -> RgbaImage {
    paint(320, 240, |x, y| {
        let mut noise =
            ((x + 1.) * 160.) as u32 + ((y + 1.) * 120.) as u32 * 320 + layer as u32 * 76_800;
        noise = (noise ^ (noise >> 16)).wrapping_mul(0x45d9f3b);
        noise = (noise ^ (noise >> 16)).wrapping_mul(0x45d9f3b);
        let haze = (0.5 + 0.5 * (x * 3. + (y * 4.).sin()).cos()) * 6.;
        let v = if noise % 571 < 3 {
            (noise >> 25) as u8 + 40
        } else {
            haze as u8
        };
        [4 + v, 8 + v, 17 + v, 255]
    })
}
pub fn nebula(index: usize) -> RgbaImage {
    paint(96, 80, |x, y| {
        let a = (1. - x.hypot(y)) * (0.5 + 0.4 * (x * 6. + (y * 5. + index as f32).sin()).sin());
        [81, 68, 136, (92. * a.max(0.)) as u8]
    })
}
