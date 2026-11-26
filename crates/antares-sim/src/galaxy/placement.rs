use super::generation::{MapRandom, draw_class};
use super::*;
use crate::content::WorldRules;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub count: usize,
    pub columns: i32,
    pub rows: i32,
    pub scale: i32,
    pub width: i32,
    pub height: i32,
    pub tier: usize,
    spacing: f32,
}

impl Layout {
    pub fn new(p: &GalaxyPreset, players: usize, rank: usize) -> Self {
        let tier = rank.saturating_sub(1).min(3);
        if let Some([n, cols, rows, scale]) = p.classic_layout
            && players <= 8
        {
            let scale = scale as i32;
            return Self {
                count: n as usize,
                columns: cols as i32,
                rows: rows as i32,
                scale,
                width: 506 * scale / 10,
                height: 400 * scale / 10,
                tier,
                spacing: 0.,
            };
        }
        let width = (p.width / 2.) as i32;
        let height = (p.height / 2.) as i32;
        let count = p.star_count as usize;
        let columns = ((count as f64 * f64::from(width) / f64::from(height))
            .sqrt()
            .round() as usize)
            .clamp(1, count);
        let scale = ((width.min(height) as f64 / (count as f64).sqrt()) / 7.).clamp(3., 24.) as i32;
        Self {
            count,
            columns: columns as i32,
            rows: count.div_ceil(columns) as i32,
            scale,
            width,
            height,
            tier,
            spacing: p.min_star_spacing / 2.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Site {
    pub xy: [i32; 2],
    pub class: StarClass,
    pub name: usize,
}

pub(super) fn squared(a: [i32; 2], b: [i32; 2]) -> i64 {
    let x = i64::from(a[0]) - i64::from(b[0]);
    let y = i64::from(a[1]) - i64::from(b[1]);
    x * x + y * y
}

impl Layout {
    fn accepts(self, prior: &[Site], next: Site, label: i32) -> bool {
        let pixel = |v| v * 10 / self.scale;
        let [x, y] = next.xy.map(pixel);
        let label_height = if self.scale <= 15 {
            50
        } else if self.scale <= 20 {
            36
        } else {
            30
        };
        prior.iter().all(|s| {
            if next.class == StarClass::BlackHole || s.class == StarClass::BlackHole {
                return squared(next.xy, s.xy) > 120 * 120;
            }
            let dx = (pixel(s.xy[0]) - x).abs();
            let dy = (pixel(s.xy[1]) - y).abs();
            dx * dx + dy * dy > 800
                && (dy >= label_height || dx >= label)
                && (dy >= 15 || dx >= pixel(60))
                && x + label * 2 / 3 <= pixel(self.width)
                && squared(next.xy, s.xy) as f32 >= self.spacing * self.spacing
        })
    }

    pub fn place(
        self,
        rng: &mut MapRandom,
        rules: &WorldRules,
        age: usize,
        names: &[usize],
        attempts: usize,
        existing: Option<&[Site]>,
    ) -> Option<Vec<Site>> {
        let (cw, ch) = (self.width / self.columns, self.height / self.rows);
        let px = self.width * 10 / self.scale;
        let py = self.height * 10 / self.scale;
        let bottom = if self.scale <= 15 {
            8
        } else if self.scale <= 20 {
            6
        } else {
            4
        };
        if cw == 0 || ch == 0 || px < 43 || py < bottom + 41 {
            return None;
        }
        let mut sites = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let class = existing.map_or_else(|| draw_class(rng, rules, age), |s| s[i].class);
            let name = names[i % names.len()];
            let label = if attempts >= 3 || existing.is_some() {
                32 + rng.roll(8) as i32 + rng.roll(8) as i32 + rng.roll(8) as i32
            } else {
                i32::from(rules.placement_name_widths[name])
            };
            let mut found = None;
            let mut last = None;
            for attempt in 0..302 {
                let xy = if attempt < 151 {
                    let mut axis = |base: i32, cell: i32, extent: i32, lo: i32, hi: i32| {
                        (0..16384).find_map(|_| {
                            let v = (base + rng.roll((2 * cell) as usize) as i32) % extent;
                            (lo..=hi).contains(&(v * 10 / self.scale)).then_some(v)
                        })
                    };
                    [
                        axis(cw * (i as i32 % self.columns), cw, self.width, 24, px - 18)?,
                        axis(
                            ch * i as i32 / self.columns,
                            ch,
                            self.height,
                            22,
                            py - bottom - 18,
                        )?,
                    ]
                } else {
                    [
                        (20 + rng.roll((px - 113).max(1) as usize) as i32) * self.scale / 10,
                        (20 + rng.roll((py - 59).max(1) as usize) as i32) * self.scale / 10,
                    ]
                };
                let site = Site { xy, class, name };
                last = Some(site);
                if self.accepts(&sites, site, label) {
                    found = Some(site);
                    break;
                }
            }
            if let Some(site) = found {
                sites.push(site);
            } else {
                let old = existing?;
                // A failed reposition retains the prefix and the last rejected
                // coordinate. Connectivity is tested again on that partial move.
                sites.push(last?);
                sites.extend_from_slice(&old[i + 1..]);
                return Some(sites);
            }
        }
        Some(sites)
    }
}

pub(super) fn clouds(rng: &mut MapRandom, layout: Layout) -> Vec<([i32; 2], usize)> {
    let scale = layout.scale;
    let wanted = (rng.roll(if layout.tier < 2 { 2 } else { 3 }) + usize::from(layout.tier == 3))
        - usize::from(layout.tier == 0);
    let kinds: Vec<_> = (0..wanted).map(|_| rng.index(12)).collect();
    if wanted == 0 {
        return vec![];
    }
    let (w, h) = (165 * 10 / scale, 130 * 10 / scale);
    let (px, py) = (layout.width * 10 / scale, layout.height * 10 / scale);
    let mut margin = 20;
    let mut first = [0; 2];
    for attempt in 1..=100 {
        first = [
            rng.roll((px - 185).max(1) as usize) as i32,
            rng.roll((py - 174).max(1) as usize) as i32,
        ];
        if wanted == 1 {
            break;
        }
        let min = i64::from((w + 20 + margin).pow(2) + (h + 20 + margin).pow(2));
        let mut axis = |len: usize, end: i32| {
            let mut values: Vec<_> = (0..len as i32)
                .map(|v| if (10..end).contains(&v) { v } else { -1 })
                .collect();
            rng.swap_draws(&mut values, len * 3 / 2);
            values.retain(|&v| v >= 0);
            values
        };
        let xs = axis((px + 134) as usize, px - w);
        let ys = axis((py + 80) as usize, py - h);
        let mut points = vec![first];
        let mut candidates = 0;
        'grid: for x in xs {
            for &y in &ys {
                let next = [x, y];
                if squared(next, first) < min {
                    continue;
                }
                candidates += 1;
                if points.iter().all(|&p| p == next || squared(p, next) >= min) {
                    points.push(next);
                }
                if candidates == 30000 {
                    break 'grid;
                }
            }
        }
        if candidates < wanted {
            margin -= 10;
            continue;
        }
        if points.len() < wanted {
            if attempt % 20 == 0 {
                margin -= 10;
            }
            continue;
        }
        return kinds
            .iter()
            .map(|&kind| {
                let i = rng.index(points.len());
                (points.remove(i).map(|v| v * scale / 10), kind)
            })
            .collect();
    }
    vec![(first.map(|v| v * scale / 10), kinds[0])]
}

/// A route must pass within the radius and project onto the finite segment.
pub(crate) fn blocked(a: [f32; 2], b: [f32; 2], hole: [f32; 2], radius: f32) -> bool {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]].map(f64::from);
    let [x, y] = [hole[0] - a[0], hole[1] - a[1]].map(f64::from);
    let length = dx * dx + dy * dy;
    let along = x * dx + y * dy;
    length > 0.
        && (0. ..=length).contains(&along)
        && (x * dy - y * dx).powi(2) <= f64::from(radius).powi(2) * length
}

pub(super) fn connected(rng: &mut MapRandom, sites: &[Site]) -> bool {
    let mut groups: Vec<_> = (0..sites.len()).collect();
    let holes: Vec<_> = sites
        .iter()
        .filter(|s| s.class == StarClass::BlackHole)
        .map(|s| s.xy.map(|v| v as f32))
        .collect();
    let mut components = sites.len() - holes.len();
    fn root(groups: &[usize], mut i: usize) -> usize {
        while groups[i] != i {
            i = groups[i];
        }
        i
    }
    for (i, a) in sites
        .iter()
        .enumerate()
        .filter(|(_, s)| s.class != StarClass::BlackHole)
    {
        for (j, b) in sites
            .iter()
            .enumerate()
            .skip(i + 1)
            .filter(|(_, s)| s.class != StarClass::BlackHole)
        {
            if squared(a.xy, b.xy) > 240 * 240 {
                continue;
            }
            let (x, y) = (root(&groups, i), root(&groups, j));
            if x != y
                && !holes
                    .iter()
                    .any(|&h| blocked(a.xy.map(|v| v as f32), b.xy.map(|v| v as f32), h, 45.))
            {
                if rng.index(2) == 0 {
                    groups[x] = y;
                } else {
                    groups[y] = x;
                }
                components -= 1;
            }
        }
    }
    components == 1
}

/// Parsec distances have frequent ties. MOO2's two record layouts use the
/// same partition order, but only Orion moves its pivot to the first slot.
pub(super) fn sort_ranges(rows: &mut [(i32, StarId)], orion: bool) {
    let n = rows.len();
    if n < 16 {
        for gap in [3, 1] {
            for i in (gap..n).step_by(gap) {
                let mut j = i;
                while j >= gap && rows[j - gap].0 > rows[j].0 {
                    rows.swap(j - gap, j);
                    j -= gap;
                }
            }
        }
        return;
    }
    let median = |x: usize, y: usize, z: usize| {
        let (a, b, c) = (rows[x].0, rows[y].0, rows[z].0);
        if a > b {
            if a <= c {
                x
            } else if b > c {
                y
            } else {
                z
            }
        } else if a >= c {
            x
        } else if b > c {
            z
        } else {
            y
        }
    };
    let mut mid = n / 2;
    if n > 29 {
        let (mut first, mut last) = (0, n - 1);
        if n > 42 {
            let k = n / 8;
            first = median(0, k, 2 * k);
            mid = median(mid - k, mid, mid + k);
            last = median(last - 2 * k, last - k, last);
        }
        mid = median(first, mid, last);
    }
    let pivot = rows[mid].0;
    if orion {
        rows.swap(0, mid);
    }
    let (mut left, mut i, mut j, mut right) = (0, 0, n, n);
    loop {
        while i < j && rows[i].0 <= pivot {
            if rows[i].0 == pivot {
                rows.swap(left, i);
                left += 1;
            }
            i += 1;
        }
        while i < j && rows[j - 1].0 >= pivot {
            j -= 1;
            if rows[j].0 == pivot {
                right -= 1;
                rows.swap(j, right);
            }
        }
        if i >= j {
            break;
        }
        j -= 1;
        rows.swap(i, j);
        i += 1;
    }
    let lower = i - left;
    let upper = right - j;
    let swaps = left.min(lower);
    for k in 0..swaps {
        rows.swap(k, i - swaps + k);
    }
    let swaps = (n - right).min(upper);
    for k in 0..swaps {
        rows.swap(i + k, n - swaps + k);
    }
    sort_ranges(&mut rows[..lower], orion);
    sort_ranges(&mut rows[n - upper..], orion);
}
