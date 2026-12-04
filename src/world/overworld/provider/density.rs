use super::{Overworld, shape};

#[derive(Clone, Copy, Default)]
struct Shape {
    level: f64,
    variation: f64,
}

impl Shape {
    fn new(x: usize, z: usize, biomes: &[i32], stride: usize, depth: f64) -> Self {
        let center = shape(biomes[x + 2 + (z + 2) * stride]).0;
        let (mut base, mut variation, mut weights) = (0f32, 0f32, 0f32);
        for dx in 0..5 {
            for dz in 0..5 {
                let (b, v) = shape(biomes[x + dx + (z + dz) * stride]);
                let r = (dx as i32 - 2).pow(2) + (dz as i32 - 2).pow(2);
                let mut w = 10.0 / (r as f32 + 0.2).sqrt() / (b + 2.0);
                if b > center {
                    w /= 2.0;
                }
                base += b * w;
                variation += v * w;
                weights += w;
            }
        }
        let mut d = depth / 8000.;
        if d < 0. {
            d = -d * 0.3;
        }
        d = d * 3. - 2.;
        d = if d < 0. {
            (d / 2.).max(-1.) / 1.4 / 2.
        } else {
            d.min(1.) / 8.
        };
        let v = f64::from(variation / weights * 0.9 + 0.1);
        let b = f64::from((base / weights * 4. - 1.) / 8.);
        let level = 8.5 + (b + d * 0.2) * 8.5 / 8. * 4.;
        Self {
            level,
            variation: v,
        }
    }

    fn bias(self, y: usize) -> f64 {
        let d = (y as f64 - self.level) * 12. * 128. / 256. / self.variation;
        if d < 0. { d * 4. } else { d }
    }
}

// A Perlin gradient sums two signed distances, each at most one.
// Its interpolants stay within +/-2, and the 16 octave weights sum to
// 65,535. After division by 512 the density noise is bounded by 256.
// Leave a unit of slack for rounding. Both corners of every cell that
// could cross zero still receive the original full-precision samples.
fn transition(shapes: &[Shape]) -> std::ops::Range<usize> {
    let solid = (0..30)
        .take_while(|&y| shapes.iter().all(|s| s.bias(y) < -257.))
        .count();
    let air = (0..33)
        .rev()
        .take_while(|&y| shapes.iter().all(|s| s.bias(y) > 257.))
        .count();
    solid.saturating_sub(1)..(34 - air).min(33)
}

impl Overworld {
    pub(super) fn density_field(
        &self,
        cx: i32,
        cz: i32,
        biomes: &[i32],
        terrain_only: bool,
    ) -> [f64; 825] {
        let mut field = [0.; 825];
        field.copy_from_slice(&self.density_grid([cx, cz], [5, 5], biomes, 10, terrain_only));
        field
    }

    pub(in crate::world::overworld) fn density_grid(
        &self,
        [cx, cz]: [i32; 2],
        [nx, nz]: [usize; 2],
        biomes: &[i32],
        stride: usize,
        terrain_only: bool,
    ) -> Vec<f64> {
        let origin = [cx * 4, 0, cz * 4];
        let rays = nx * nz;
        let mut depth = vec![0.; rays];
        self.depth
            .fill(&mut depth, origin, [nx, 1, nz], [200., 1., 200.]);
        let shapes: Vec<_> = depth
            .iter()
            .enumerate()
            .map(|(i, &d)| Shape::new(i / nz, i % nz, biomes, stride, d))
            .collect();
        let band = if terrain_only {
            transition(&shapes)
        } else {
            0..33
        };
        let mut low = vec![0.; rays * band.len()];
        let mut high = vec![0.; low.len()];
        let mut mix = vec![0.; low.len()];
        let scale = 684.412_f32;
        let scales = [f64::from(scale); 3];
        let band = if terrain_only {
            // The four largest octaves bound the remaining twelve to less
            // than 16 density units. Tighten the band before sampling them all.
            let size = [nx, band.len(), nz];
            let len = rays * band.len();
            self.lower
                .fill_tail(&mut low[..len], origin, size, scales, Some(band.start), 12);
            self.upper
                .fill_tail(&mut high[..len], origin, size, scales, Some(band.start), 12);
            let safe = |y: usize, solid: bool| {
                shapes.iter().enumerate().all(|(ray, shape)| {
                    let i = ray * band.len() + y - band.start;
                    let bias = shape.bias(y);
                    if solid {
                        y < 30 && low[i].min(high[i]) / 512. - bias > 17.
                    } else {
                        low[i].max(high[i]) / 512. - bias < -17.
                    }
                })
            };
            let below = band.clone().take_while(|&y| safe(y, true)).count();
            let above = band.clone().rev().take_while(|&y| safe(y, false)).count();
            (band.start + below).saturating_sub(1).max(band.start)
                ..(band.end - above + 1).min(band.end)
        } else {
            band
        };
        let height = band.len();
        let size = [nx, height, nz];
        let len = rays * height;
        self.lower.fill_from_y(
            &mut low[..len],
            origin,
            size,
            [f64::from(scale); 3],
            band.start,
        );
        self.upper.fill_from_y(
            &mut high[..len],
            origin,
            size,
            [f64::from(scale); 3],
            band.start,
        );
        self.selector.fill_from_y(
            &mut mix[..len],
            origin,
            size,
            [scale / 80., scale / 160., scale / 80.].map(f64::from),
            band.start,
        );
        let mut field = vec![-1.; rays * 33];
        for (ray, line) in field.as_chunks_mut::<33>().0.iter_mut().enumerate() {
            line[..band.start].fill(1.);
            for (offset, y) in band.clone().enumerate() {
                let i = ray * height + offset;
                let dy = shapes[ray].bias(y);
                let a = low[i] / 512.;
                let b = high[i] / 512.;
                let t = (mix[i] / 10. + 1.) / 2.;
                let mut n = if t < 0. {
                    a
                } else if t > 1. {
                    b
                } else {
                    a + (b - a) * t
                } - dy;
                if y > 29 {
                    let t = f64::from((y - 29) as f32 / 3.);
                    n = n * (1. - t) - 10. * t;
                }
                line[y] = n;
            }
        }
        field
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_field_builds_the_same_blocks_as_all_33_levels() {
        for seed in [0, -9581, 4862413858852300341] {
            let g = Overworld::new(seed);
            for (cx, cz) in [
                (0, 0),
                (-7, 13),
                (17, -28),
                (6130, -6130),
                (1_874_998, -1_874_998),
            ] {
                let b = g.biomes.quarter(cx * 4 - 2, cz * 4 - 2, 10, 10);
                let full = Overworld::interpolate_density(g.density_field(cx, cz, &b, false));
                assert!(
                    full == g.terrain_with_biomes(cx, cz, &b),
                    "seed {seed}, column ({cx},{cz})"
                );
            }
        }
    }
}
