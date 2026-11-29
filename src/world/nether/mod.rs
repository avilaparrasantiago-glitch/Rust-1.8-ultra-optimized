pub mod fortress;
mod population;

use crate::world::anvil::{self, Spawner};
use crate::world::arena::{Column, Section};
use crate::world::overworld::{Carver, JavaRandom, Octaves, column};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub struct ChunkProviderHell {
    populated: bool,
    decorations: Mutex<BTreeMap<(i32, i32), Arc<population::Decoration>>>,
    pub(crate) seed: i64,
    surface: (Octaves, Octaves),
    lower: Octaves,
    upper: Octaves,
    selector: Octaves,
}

impl ChunkProviderHell {
    pub fn new(seed: i64) -> Self {
        let mut r = JavaRandom::new(seed);
        Self {
            populated: true,
            decorations: Default::default(),
            seed,
            lower: Octaves::from_random(&mut r, 16),
            upper: Octaves::from_random(&mut r, 16),
            selector: Octaves::from_random(&mut r, 8),
            surface: (
                Octaves::from_random(&mut r, 4),
                Octaves::from_random(&mut r, 4),
            ),
        }
    }

    pub fn provide(&self, cx: i32, cz: i32) -> Vec<u16> {
        self.surface_and_caves(cx, cz).0
    }

    pub(crate) fn surface_and_caves(&self, cx: i32, cz: i32) -> (Vec<u16>, JavaRandom) {
        let mut r = JavaRandom::new(
            i64::from(cx)
                .wrapping_mul(341873128712)
                .wrapping_add(i64::from(cz).wrapping_mul(132897987541)),
        );
        let mut blocks = self.terrain(cx, cz);
        let (patches, thickness) = &self.surface;
        let mut sand = [0.; 256];
        let mut gravel = sand;
        let mut depth = sand;
        patches.fill(
            &mut sand,
            [cx * 16, cz * 16, 0],
            [16, 16, 1],
            [0.03125, 0.03125, 1.],
        );
        patches.fill(
            &mut gravel,
            [cx * 16, 109, cz * 16],
            [16, 1, 16],
            [0.03125, 1., 0.03125],
        );
        thickness.fill(&mut depth, [cx * 16, cz * 16, 0], [16, 16, 1], [0.0625; 3]);

        for z in 0..16 {
            for x in 0..16 {
                let i = x + 16 * z;
                let noise_index = z + x * 16;
                let sandy = sand[noise_index] + r.double() * 0.2 > 0.;
                let rocky = gravel[noise_index] + r.double() * 0.2 > 0.;
                let thick = (depth[noise_index] / 3. + 3. + r.double() * 0.25) as i32;
                let (mut remaining, mut top, mut fill) = (-1, 87 << 4, 87 << 4);
                for y in (0..128).rev() {
                    let b = &mut blocks[y * 256 + i];
                    let y = y as i32;
                    if y >= 127 - r.bounded(5) || y <= r.bounded(5) {
                        *b = 7 << 4;
                        continue;
                    }
                    if *b == 0 {
                        remaining = -1;
                        continue;
                    }
                    if *b != 87 << 4 {
                        continue;
                    }
                    if remaining == -1 {
                        if thick <= 0 {
                            top = 0;
                            fill = 87 << 4;
                        } else if (60..=65).contains(&y) {
                            top = if sandy {
                                88 << 4
                            } else if rocky {
                                13 << 4
                            } else {
                                87 << 4
                            };
                            fill = if sandy { 88 << 4 } else { 87 << 4 };
                        }
                        if y < 64 && top == 0 {
                            top = 11 << 4;
                        }
                        remaining = thick;
                        *b = if y >= 63 { top } else { fill };
                    } else if remaining > 0 {
                        remaining -= 1;
                        *b = fill;
                    }
                }
            }
        }
        Carver::Nether.carve(self.seed, cx, cz, &mut blocks, &[]);
        (blocks, r)
    }

    fn decoration(&self, x: i32, z: i32) -> Arc<population::Decoration> {
        if let Some(existing) = self.decorations.lock().unwrap().get(&(x, z)).cloned() {
            return existing;
        }
        let generated = Arc::new(population::populate(self, x, z));
        let mut cache = self.decorations.lock().unwrap();
        if cache.len() >= 64 {
            cache.pop_first();
        }
        cache.insert((x, z), generated.clone());
        generated
    }

    pub(crate) fn column(&self, cx: i32, cz: i32) -> Column {
        let mut blocks = self.provide(cx, cz);
        let spawners = if self.populated {
            fortress::paint_column(self.seed, cx, cz, &mut blocks)
        } else {
            Vec::new()
        };
        let mut chests = Vec::new();
        let mut ticks = BTreeMap::new();
        if self.populated {
            for x in cx - 1..=cx {
                for z in cz - 1..=cz {
                    let decoration = self.decoration(x, z);
                    for (&p, &state) in &decoration.blocks {
                        if population::column(p) == (cx, cz) {
                            blocks[population::index(p)] = state;
                        }
                    }
                    chests.extend(
                        decoration
                            .chests
                            .iter()
                            .filter(|(p, _)| population::column(**p) == (cx, cz))
                            .map(|(p, v)| (*p, v.clone())),
                    );
                    ticks.extend(
                        decoration
                            .ticks
                            .iter()
                            .filter(|(p, _)| population::column(**p) == (cx, cz))
                            .map(|(p, t)| (*p, *t)),
                    );
                }
            }
        }
        let mut col = column::pack(&blocks, [8; 256]);
        col.skylight = false;
        col.spawners = spawners
            .into_iter()
            .filter(|&(x, y, z)| {
                blocks[usize::from(y) * 256 + ((z & 15) * 16 + (x & 15)) as usize] >> 4 == 52
            })
            .map(Spawner::blaze)
            .collect();
        if col.sections.is_empty() {
            col.sections.insert(
                0,
                Section {
                    palette: vec![0],
                    indices: Vec::new(),
                    light: None,
                },
            );
        }
        let chests = chests
            .into_iter()
            .filter(|(p, _)| blocks[population::index(*p)] >> 4 == 54)
            .map(|(_, v)| v)
            .collect();
        ticks.retain(|p, _| blocks[population::index(*p)] >> 4 == 10);
        anvil::store_nether_features((cx, cz), &mut col, chests, ticks);
        col
    }

    pub(crate) fn use_undecorated_terrain(&mut self) {
        self.populated = false;
    }

    pub fn terrain(&self, cx: i32, cz: i32) -> Vec<u16> {
        let (horizontal, vertical, scale_x, scale_y) = (4, 16, 684.412, 2053.236);
        let nx = horizontal + 1;
        let ny = vertical + 1;
        let origin = [cx * horizontal as i32, 0, cz * horizontal as i32];
        let size = [nx, ny, nx];
        let mut field = vec![0.; nx * nx * ny];
        let mut high = field.clone();
        let mut blend = field.clone();
        self.lower
            .fill(&mut field, origin, size, [scale_x, scale_y, scale_x]);
        self.upper
            .fill(&mut high, origin, size, [scale_x, scale_y, scale_x]);
        self.selector.fill(
            &mut blend,
            origin,
            size,
            [scale_x / 80., scale_y / 60., scale_x / 80.],
        );
        for x in 0..nx {
            for z in 0..nx {
                for y in 0..ny {
                    let i = (x * nx + z) * ny + y;
                    let a = field[i] / 512.;
                    let b = high[i] / 512.;
                    let t = (blend[i] / 10. + 1.) / 2.;
                    let mut v = if t < 0. {
                        a
                    } else if t > 1. {
                        b
                    } else {
                        a + (b - a) * t
                    };
                    let mut bias =
                        (y as f64 * std::f64::consts::PI * 6. / ny as f64).cos() * 2.;
                    let distance = y.min(ny - 1 - y);
                    if distance < 4 {
                        bias -= ((4 - distance) as f64).powi(3) * 10.;
                    }
                    v -= bias;
                    if y > ny - 4 {
                        let t = f64::from((y - (ny - 4)) as f32 / 3.);
                        v = v * (1. - t) - 10. * t;
                    }
                    field[i] = v;
                }
            }
        }
        interpolate_density(&field, horizontal, vertical, false)
    }
}

pub(crate) fn interpolate_density(
    field: &[f64],
    horizontal: usize,
    vertical: usize,
    end: bool,
) -> Vec<u16> {
    let nx = horizontal + 1;
    let ny = vertical + 1;
    let (sx, sy) = (16 / horizontal, 128 / vertical);
    let mut blocks = vec![0; 65536];
    for x in 0..horizontal {
        for z in 0..horizontal {
            for y in 0..vertical {
                let starts = [
                    (x * nx + z) * ny + y,
                    (x * nx + z + 1) * ny + y,
                    ((x + 1) * nx + z) * ny + y,
                    ((x + 1) * nx + z + 1) * ny + y,
                ];
                let mut edges = starts.map(|i| field[i]);
                let dy = starts.map(|i| (field[i + 1] - field[i]) / sy as f64);
                for iy in 0..sy {
                    let (mut a, mut b) = (edges[0], edges[1]);
                    let da = (edges[2] - a) / sx as f64;
                    let db = (edges[3] - b) / sx as f64;
                    for ix in 0..sx {
                        let mut v = a;
                        let dz = (b - a) / sx as f64;
                        for iz in 0..sx {
                            let height = y * sy + iy;
                            blocks[height * 256 + (z * sx + iz) * 16 + x * sx + ix] = if v > 0. {
                                if end { 121 << 4 } else { 87 << 4 }
                            } else if !end && height < 32 {
                                11 << 4
                            } else {
                                0
                            };
                            v += dz;
                        }
                        a += da;
                        b += db;
                    }
                    for k in 0..4 {
                        edges[k] += dy[k];
                    }
                }
            }
        }
    }
    blocks
}
