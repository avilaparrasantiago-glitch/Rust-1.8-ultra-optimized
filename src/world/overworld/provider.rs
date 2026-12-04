mod density;
use super::{Biomes, JavaRandom, Octaves, simplex::Simplex};

pub struct Overworld {
    pub(crate) structures: bool,
    pub(super) seed: i64,
    pub biomes: Biomes,
    lower: Octaves,
    upper: Octaves,
    selector: Octaves,
    surface: [Simplex; 4],
    depth: Octaves,
    swamp: Simplex,
    mesa: super::mesa::Mesa,
}
fn shape(id: i32) -> (f32, f32) {
    match id {
        0 | 10 => (-1., 0.1),
        1 | 2 | 12 | 35 | 129 => (0.125, 0.05),
        3 | 34 | 131 | 162 => (1., 0.5),
        5 | 30 | 32 | 160 | 161 => (0.2, 0.2),
        6 => (-0.2, 0.1),
        7 | 11 => (-0.5, 0.),
        13 | 17..=19 | 22 | 28 | 31 | 33 | 166 | 167 => (0.45, 0.3),
        14 => (0.2, 0.3),
        15 | 16 | 26 => (0., 0.025),
        20 => (0.8, 0.3),
        24 => (-1.8, 0.1),
        25 => (0.1, 0.8),
        36 | 38 | 39 => (1.5, 0.025),
        130 => (0.225, 0.25),
        132 => (0.1, 0.4),
        133 | 158 => (0.3, 0.4),
        134 => (-0.1, 0.3),
        140 => (0.425, 0.45000002),
        149 | 151 | 155 | 157 => (0.2, 0.4),
        156 => (0.55, 0.5),
        163 => (0.3625, 1.225),
        164 => (1.05, 1.2125001),
        _ => (0.1, 0.2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn density_matches_official_doubles() {
        let g = Overworld::new(12345);
        for (x, expected) in [
            (
                0,
                "3f1b4749409a38145302cee7713c4b202fdaab6c5a424a3034b644fcfc4966c1",
            ),
            (
                -7,
                "6d4ab3982e50560b03fc3ab6e43e9c136a0b1370473ccf2f0d239485ee7c444e",
            ),
        ] {
            let mut sum = Sha256::new();
            for v in g.density(x, 0) {
                sum.update(v.to_be_bytes());
            }
            assert_eq!(format!("{:x}", sum.finalize()), expected);
        }
    }
}
impl Overworld {
    /// Chunk coordinates of the three DEFAULT stronghold starts in generation order.
    pub fn stronghold_starts(&self) -> [(i32, i32); 3] {
        let mut r = JavaRandom::new(self.seed);
        let mut angle = r.double() * std::f64::consts::PI * 2.;
        std::array::from_fn(|_| {
            let radius = (1.25 + r.double()) * 32.;
            let cx = (angle.cos() * radius + 0.5).floor() as i32;
            let cz = (angle.sin() * radius + 0.5).floor() as i32;
            let selected = self
                .biomes
                .find_position(cx * 16 + 8, cz * 16 + 8, 112, &mut r, |id| shape(id).0 > 0.);
            angle += std::f64::consts::TAU / 3.;
            selected.map_or((cx, cz), |(x, z)| (x >> 4, z >> 4))
        })
    }
    pub fn new(seed: i64) -> Self {
        let mut rng = JavaRandom::new(seed);
        let lower = Octaves::from_random(&mut rng, 16);
        let upper = Octaves::from_random(&mut rng, 16);
        let selector = Octaves::from_random(&mut rng, 8);
        let surface = std::array::from_fn(|_| Simplex::new(&mut rng));
        let _scale = Octaves::from_random(&mut rng, 10);
        let depth = Octaves::from_random(&mut rng, 16);
        Self {
            seed,
            structures: true,
            biomes: Biomes::new(seed),
            lower,
            upper,
            selector,
            surface,
            depth,
            swamp: Simplex::new(&mut JavaRandom::new(2345)),
            mesa: super::mesa::Mesa::new(seed),
        }
    }
    fn density(&self, cx: i32, cz: i32) -> [f64; 825] {
        let biomes = self.biomes.quarter(cx * 4 - 2, cz * 4 - 2, 10, 10);
        self.density_field(cx, cz, &biomes, false)
    }
    pub fn set_blocks_in_chunk(&self, cx: i32, cz: i32) -> Vec<u16> {
        Self::interpolate_density(self.density(cx, cz))
    }
    pub(super) fn terrain_with_biomes(&self, cx: i32, cz: i32, biomes: &[i32]) -> Vec<u16> {
        Self::interpolate_density(self.density_field(cx, cz, biomes, true))
    }
    pub(super) fn interpolate_density(field: [f64; 825]) -> Vec<u16> {
        let mut states = vec![0; 65536];
        // Whole horizontal slabs of stone or air need no cell interpolation.
        // Leave the bordering sample in the exact path on either side.
        let solid = (0..33)
            .take_while(|&y| field.as_chunks::<33>().0.iter().all(|c| c[y] > 1e-6))
            .count();
        let air = (0..33)
            .rev()
            .take_while(|&y| field.as_chunks::<33>().0.iter().all(|c| c[y] < -1e-6))
            .count();
        let first = solid.saturating_sub(1);
        let end = (33 - air).min(32);
        states[..first * 8 * 256].fill(16);
        if end * 8 < 63 {
            states[end * 8 * 256..63 * 256].fill(9 << 4);
        }
        for gx in 0..4 {
            for gz in 0..4 {
                for gy in first..end {
                    let indices = [
                        (gx * 5 + gz) * 33 + gy,
                        (gx * 5 + gz + 1) * 33 + gy,
                        ((gx + 1) * 5 + gz) * 33 + gy,
                        ((gx + 1) * 5 + gz + 1) * 33 + gy,
                    ];
                    let mut c = indices.map(|i| field[i]);
                    let upper = indices.map(|i| field[i + 1]);
                    // Interior cells and the air above the surface have a
                    // uniform sign at all eight corners. Retain the original
                    // sequence of floating point operations near zero.
                    let mut lo = c[0];
                    let mut hi = c[0];
                    for v in c.into_iter().chain(upper) {
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                    let margin = 512. * f64::EPSILON * lo.abs().max(hi.abs());
                    if lo > margin || hi < -margin {
                        let y0 = gy * 8;
                        let end = if lo > margin {
                            y0 + 8
                        } else {
                            (y0 + 8).min(63)
                        };
                        let state = if lo > margin { 16 } else { 9 << 4 };
                        for y in y0..end {
                            for z in gz * 4..gz * 4 + 4 {
                                let start = y * 256 + z * 16 + gx * 4;
                                states[start..start + 4].fill(state);
                            }
                        }
                        continue;
                    }
                    let step = indices.map(|i| (field[i + 1] - field[i]) * 0.125);
                    for iy in 0..8 {
                        let y = gy * 8 + iy;
                        let (mut a, mut b) = (c[0], c[1]);
                        let (da, db) = ((c[2] - a) * 0.25, (c[3] - b) * 0.25);
                        for ix in 0..4 {
                            let dz = (b - a) * 0.25;
                            let mut v = a - dz;
                            for iz in 0..4 {
                                v += dz;
                                states[y * 256 + (gz * 4 + iz) * 16 + gx * 4 + ix] = if v > 0. {
                                    16
                                } else if y < 63 {
                                    9 << 4
                                } else {
                                    0
                                };
                            }
                            a += da;
                            b += db;
                        }
                        for k in 0..4 {
                            c[k] += step[k];
                        }
                    }
                }
            }
        }
        states
    }
    pub fn replace_blocks_for_biome(&self, cx: i32, cz: i32, biomes: &[i32], states: &mut [u16]) {
        let mut rng = JavaRandom::new(
            i64::from(cx)
                .wrapping_mul(341873128712)
                .wrapping_add(i64::from(cz).wrapping_mul(132897987541)),
        );
        let layers: [Option<u16>; 16] = std::array::from_fn(|section| {
            let cells = &states[section * 4096..(section + 1) * 4096];
            let first = cells[0];
            cells.iter().all(|&s| s == first).then_some(first)
        });
        for z in 0..16 {
            for x in 0..16 {
                let id = biomes[z * 16 + x];
                let (wx, wz) = (cx * 16 + x as i32, cz * 16 + z as i32);
                let mut frequency = 1.0;
                let mut noise = 0.;
                for octave in &self.surface {
                    noise += octave.shifted(
                        f64::from(wx) * (0.0625 * frequency),
                        f64::from(wz) * (0.0625 * frequency),
                    ) * (0.55 / frequency);
                    frequency *= 0.5;
                }
                // BiomeGenBase receives transposed world coordinates and writes Z,X into the primer.
                let (bx, bz) = (cx * 16 + z as i32, cz * 16 + x as i32);
                if matches!(id,37..=39|165..=167) {
                    self.mesa.surface(states, id, [bx, bz], noise, &mut rng);
                    continue;
                }
                if matches!(id, 6 | 134) {
                    let wet = self
                        .swamp
                        .sample(f64::from(bx) * 0.25, f64::from(bz) * 0.25);
                    if wet > 0.0
                        && let Some(y) = (0..256).rev().find(|&y| states[y * 256 + z * 16 + x] != 0)
                        && y == 62
                        && states[y * 256 + z * 16 + x] != 9 << 4
                    {
                        states[y * 256 + z * 16 + x] = 9 << 4;
                        if wet < 0.12 {
                            states[(y + 1) * 256 + z * 16 + x] = 111 << 4;
                        }
                    }
                }
                let (grass, dirt) = match id {
                    2 | 17 | 16 | 26 | 130 => (12 << 4, 12 << 4),
                    14 | 15 => (110 << 4, 3 << 4),
                    25 => (16, 16),
                    140 => (80 << 4, 3 << 4),
                    131 | 162 if !(-1.0..=2.0).contains(&noise) => (13 << 4, 13 << 4),
                    3 | 20 | 131 | 162 if noise > 1. => (16, 16),
                    32 | 33 | 160 | 161 if noise > 1.75 => (49, 48),
                    32 | 33 | 160 | 161 if noise > -0.95 => (50, 48),
                    163 | 164 if noise > 1.75 => (16, 16),
                    163 | 164 if noise > -0.5 => (49, 48),
                    _ => (32, 48),
                };
                let (mut top, mut filler) = (grass, dirt);
                let thickness = (noise / 3. + 3. + rng.double() * 0.25) as i32;
                let mut remain = -1;
                // Sandstone consumes additional RNG draws during descent.
                // All other rays can consume their bedrock stream together.
                let mask = (dirt != 12 << 4).then(|| rng.bedrock_mask());
                let mut next = 256usize;
                while next > 0 {
                    let y = next - 1;
                    if mask.is_some() && next.is_multiple_of(16) {
                        match layers[y >> 4] {
                            Some(0) if y >= 16 => {
                                remain = -1;
                                next -= 16;
                                continue;
                            }
                            Some(16) if remain == 0 && y >= 16 => {
                                next -= 16;
                                continue;
                            }
                            _ => {}
                        }
                    }
                    next -= 1;
                    let value = &mut states[y * 256 + z * 16 + x];
                    let y = y as i32;
                    if mask
                        .map_or_else(|| y <= rng.bounded(5), |bits| y < 5 && bits & (1 << y) != 0)
                    {
                        *value = 7 << 4;
                        continue;
                    }
                    if *value == 0 {
                        remain = -1;
                        continue;
                    }
                    if *value != 16 {
                        continue;
                    }
                    if remain == -1 {
                        if thickness <= 0 {
                            top = 0;
                            filler = 16;
                        } else if (59..=64).contains(&y) {
                            top = grass;
                            filler = dirt;
                        }
                        if y < 63 && top == 0 {
                            top = if matches!(id, 10..=13 | 26 | 30 | 31 | 140 | 158) {
                                79 << 4
                            } else {
                                9 << 4
                            };
                        }
                        remain = thickness;
                        *value = if y >= 62 {
                            top
                        } else if y < 56 - thickness {
                            top = 0;
                            filler = 16;
                            13 << 4
                        } else {
                            filler
                        };
                    } else if remain > 0 {
                        remain -= 1;
                        *value = filler;
                        if remain == 0 && filler == 12 << 4 {
                            remain = rng.bounded(4) + (y - 63).max(0);
                            filler = 24 << 4;
                        }
                    }
                }
            }
        }
    }
}
