pub mod spikes;
pub use spikes::{EndSpike, SpikeGenerator};

use crate::world::anvil;
use crate::world::arena::{Column, Section};
use crate::world::nether::interpolate_density;
use crate::world::overworld::{JavaRandom, Octaves, column};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub struct ChunkProviderEnd {
    spikes: OnceLock<Vec<EndSpike>>,
    seed: i64,
    lower: Octaves,
    upper: Octaves,
    selector: Octaves,
}

impl ChunkProviderEnd {
    pub fn new(seed: i64) -> Self {
        let mut r = JavaRandom::new(seed);
        let lower = Octaves::from_random(&mut r, 16);
        let upper = Octaves::from_random(&mut r, 16);
        let selector = Octaves::from_random(&mut r, 8);
        Self {
            spikes: Default::default(),
            seed,
            lower,
            upper,
            selector,
        }
    }

    pub fn provide(&self, cx: i32, cz: i32) -> Vec<u16> {
        self.surface_and_caves(cx, cz).0
    }

    pub(crate) fn surface_and_caves(&self, cx: i32, cz: i32) -> (Vec<u16>, JavaRandom) {
        let r = JavaRandom::new(
            i64::from(cx)
                .wrapping_mul(341873128712)
                .wrapping_add(i64::from(cz).wrapping_mul(132897987541)),
        );
        (self.terrain(cx, cz), r)
    }

    pub(crate) fn column(&self, cx: i32, cz: i32) -> Column {
        let mut blocks = self.provide(cx, cz);
        for spike in self.spikes() {
            spike.write_column(cx, cz, &mut blocks);
        }
        let mut col = column::pack(&blocks, [9; 256]);
        col.skylight = false;
        // A ground-up 0x21 with mask zero means unload to a protocol 47 client.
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
        anvil::store_nether_features((cx, cz), &mut col, Vec::new(), BTreeMap::new());
        col
    }

    pub fn spikes(&self) -> &[EndSpike] {
        self.spikes
            .get_or_init(|| spikes::island_spikes(self, self.seed))
    }

    pub(crate) fn use_undecorated_terrain(&mut self) {
        self.spikes.get_or_init(Vec::new);
    }

    pub fn terrain(&self, cx: i32, cz: i32) -> Vec<u16> {
        let (horizontal, vertical, scale_x, scale_y) = (2, 32, 1368.824, 684.412);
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
            [scale_x / 80., scale_y / 160., scale_x / 80.],
        );
        for x in 0..nx {
            for z in 0..nx {
                let dx = (origin[0] + x as i32) as f32;
                let dz = (origin[2] + z as i32) as f32;
                let island = f64::from((100. - (dx * dx + dz * dz).sqrt() * 8.).clamp(-100., 80.));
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
                    v = v - 8. + island;
                    if y > 14 {
                        let t = f64::from((y - 14) as f32 / 64.);
                        v = v * (1. - t) - 3000. * t;
                    }
                    if y < 8 {
                        let t = f64::from((8 - y) as f32 / 7.);
                        v = v * (1. - t) - 30. * t;
                    }
                    field[i] = v;
                }
            }
        }
        interpolate_density(&field, horizontal, vertical, true)
    }
}
