mod raster;
use super::{JavaRandom, carvers::trig};
use std::f32::consts::PI;

/// WorldGenMinable passes each candidate to the world's stone predicate
/// before writing. The callback performs that check and the flag-2 write.
pub(super) fn vein(
    random: &mut JavaRandom,
    [x, y, z]: [i32; 3],
    size: i32,
    state: u16,
    replace_stone: &mut impl FnMut([i32; 3], u16),
) {
    spheres(random, [x, y, z], size, |sphere| {
        sphere.visit(|pos| replace_stone(pos, state));
    });
}

#[derive(Clone, Copy, Default)]
struct Sphere {
    center: [f64; 3],
    radius: f64,
}

fn spheres(random: &mut JavaRandom, [x, y, z]: [i32; 3], size: i32, mut add: impl FnMut(Sphere)) {
    let (a, b) = endpoints(random, [x, y, z], size);
    sample_spheres(random, a, b, size, &mut add);
}

fn endpoints(random: &mut JavaRandom, [x, y, z]: [i32; 3], size: i32) -> ([f64; 3], [f64; 3]) {
    let angle = random.float() * PI;
    let x = x.wrapping_add(8) as f32;
    let z = z.wrapping_add(8) as f32;
    let dx = trig(angle, false) * size as f32 / 8.;
    let dz = trig(angle, true) * size as f32 / 8.;
    let a = [
        f64::from(x + dx),
        f64::from(y + random.bounded(3) - 2),
        f64::from(z + dz),
    ];
    let b = [
        f64::from(x - dx),
        f64::from(y + random.bounded(3) - 2),
        f64::from(z - dz),
    ];
    (a, b)
}

fn sample_spheres(
    random: &mut JavaRandom,
    a: [f64; 3],
    b: [f64; 3],
    size: i32,
    mut add: impl FnMut(Sphere),
) {
    use std::sync::OnceLock;
    type Phases = [[(f64, f64); 33]; 34];
    static PHASES: OnceLock<Phases> = OnceLock::new();
    let phase = |i: i32, size: i32| {
        let t = i as f32 / size as f32;
        (f64::from(t), f64::from(trig(PI * t, false) + 1.))
    };
    let phases = PHASES.get_or_init(|| {
        std::array::from_fn(|size| {
            std::array::from_fn(|i| {
                if i < size {
                    phase(i as i32, size as i32)
                } else {
                    (0., 0.)
                }
            })
        })
    });
    let delta: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    for i in 0..size {
        let (t, diameter) = phases
            .get(size as usize)
            .map_or_else(|| phase(i, size), |row| row[i as usize]);
        let center = std::array::from_fn(|k| a[k] + delta[k] * t);
        let scale = random.double() * f64::from(size) / 16.;
        let radius = (diameter * scale + 1.) / 2.;
        add(Sphere { center, radius });
    }
}

impl Sphere {
    fn contains(self, other: Self) -> bool {
        // Keep tangencies in the scalar path. Both paths test voxel centers
        // using the original divisions and strict Vanilla inequality.
        let margin = self.radius - other.radius - 1e-10;
        margin > 0.
            && self
                .center
                .iter()
                .zip(other.center)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>()
                < margin * margin
    }

    fn visit(self, mut visit: impl FnMut([i32; 3])) {
        let Sphere {
            center: [cx, cy, cz],
            radius,
        } = self;
        // Test voxel centers. Keep the lower endpoint inclusive at a tangent.
        let bounds = |c: f64| (c - radius - 0.5).ceil() as i32..=(c + radius - 0.5).floor() as i32;
        let squared = |coord: i32, center: f64| {
            let d = (f64::from(coord) + 0.5 - center) / radius;
            d * d
        };
        for x in bounds(cx) {
            let xx = squared(x, cx);
            if xx >= 1. {
                continue;
            }
            for y in bounds(cy) {
                let xy = xx + squared(y, cy);
                if xy >= 1. {
                    continue;
                }
                for z in bounds(cz) {
                    if xy + squared(z, cz) < 1. {
                        visit([x, y, z]);
                    }
                }
            }
        }
    }
}

/// DEFAULT BiomeDecorator.generateOres, including the triangular lapis distribution.
/// The callback must replace only block ID 1 (including its metadata variants).
pub fn generate_ores(
    random: &mut JavaRandom,
    chunk: [i32; 2],
    mut replace_stone: impl FnMut([i32; 3], u16),
) {
    ore_attempts(random, chunk, |rng, pos, size, state| {
        vein(rng, pos, size, state, &mut replace_stone)
    });
}

// All blocks in one vein have the same replacement and no side effects on
// neighboring blocks. Fully enclosed spheres can be dropped on the Raw path.
pub(super) fn populate_ores(
    random: &mut JavaRandom,
    chunk: [i32; 2],
    highest_stone: i32,
    mut replace: impl FnMut([i32; 3], u16),
) {
    ore_attempts(random, chunk, |rng, pos, size, state| {
        let (a, b) = endpoints(rng, pos, size);
        // The lowest vein center is y-2 and its radius is below three.
        if pos[1] - 5 > highest_stone {
            rng.advance(2 * size as usize);
        } else {
            raster::sample(rng, a, b, size, state, &mut replace);
        }
    });
}

fn ore_attempts(
    random: &mut JavaRandom,
    chunk: [i32; 2],
    mut attempt: impl FnMut(&mut JavaRandom, [i32; 3], i32, u16),
) {
    let [x, z] = chunk.map(|c| c.wrapping_mul(16));
    // (block state, vein size, attempt count, exclusive upper height).
    for (state, size, count, height) in [
        (3 << 4, 33, 10, 256),
        (13 << 4, 33, 8, 256),
        (1 << 4 | 3, 33, 10, 80),
        (1 << 4 | 1, 33, 10, 80),
        (1 << 4 | 5, 33, 10, 80),
        (16 << 4, 17, 20, 128),
        (15 << 4, 9, 20, 64),
        (14 << 4, 9, 2, 32),
        (73 << 4, 8, 8, 16),
        (56 << 4, 8, 1, 16),
    ] {
        for _ in 0..count {
            let pos = [
                x.wrapping_add(random.bounded(16)),
                random.bounded(height),
                z.wrapping_add(random.bounded(16)),
            ];
            attempt(random, pos, size, state);
        }
    }
    let pos = [
        x.wrapping_add(random.bounded(16)),
        random.bounded(16) + random.bounded(16),
        z.wrapping_add(random.bounded(16)),
    ];
    attempt(random, pos, 7, 21 << 4);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn optimized_veins_match_vanilla_across_seeds_and_world_coordinates() {
        for (seed, chunk) in [
            (0, [0, 0]),
            (-9581, [-12, 8]),
            (345, [1_874_998, -1_874_998]),
        ] {
            let mut a = JavaRandom::new(seed);
            let mut b = a.clone();
            let mut actual = BTreeMap::new();
            let mut expected = BTreeMap::new();
            let replace = |map: &mut BTreeMap<[i32; 3], u16>, pos: [i32; 3], ore| {
                if (0..=96).contains(&pos[1]) && map.get(&pos).copied().unwrap_or(16) >> 4 == 1 {
                    map.insert(pos, ore);
                }
            };
            generate_ores(&mut a, chunk, |p, s| replace(&mut expected, p, s));
            populate_ores(&mut b, chunk, 96, |p, s| replace(&mut actual, p, s));
            assert!(actual == expected, "seed {seed}, chunk {chunk:?}");
            assert_eq!(a.long(), b.long());
        }
    }

    #[test]
    fn official_ores_in_loaded_neighbors() {
        // Six DEFAULT columns after the surface and both carvers. Seed each
        // isolated ore pass at population_seed (earlier phases disabled in
        // the harness), reversing both load and pass order for vector two.
        let mut provider = crate::world::overworld::Overworld::new(12345);
        provider.structures = false;
        for (reverse, expected) in [(false, 0x8b0faf85d7d52bba), (true, 0x2bfa60e5d091a45a)] {
            let mut cols = BTreeMap::new();
            for n in 0..6 {
                let i = if reverse { 5 - n } else { n };
                let pos = (-1 + i / 2, -1 + i % 2);
                let col = provider.column(pos.0, pos.1);
                let states = (0..65536)
                    .map(|i| {
                        col.sections
                            .get(&((i / 4096) as u8))
                            .map_or(0, |s| s.state(i % 4096))
                    })
                    .collect::<Vec<_>>();
                cols.insert(pos, states);
            }
            for i in 0..2 {
                let cx = if reverse { -i } else { i - 1 };
                let seed = crate::world::overworld::population_seed(12345, cx, -1);
                generate_ores(&mut JavaRandom::new(seed), [cx, -1], |[x, y, z], ore| {
                    if (0..256).contains(&y) {
                        let col = cols.get_mut(&(x >> 4, z >> 4)).unwrap();
                        let state = &mut col[(y * 256 + (z & 15) * 16 + (x & 15)) as usize];
                        if *state >> 4 == 1 {
                            *state = ore;
                        }
                    }
                });
            }
            let hash = cols
                .values()
                .flatten()
                .fold(0xcbf29ce484222325u64, |h, &s| {
                    (h ^ u64::from(s)).wrapping_mul(0x100000001b3)
                });
            assert_eq!(hash, expected);
        }
    }
    #[test]
    fn official_default_ore_phase() {
        // aeb.generateOres in the dedicated server, on four stone chunks.
        let mut random = JavaRandom::new(12345);
        let mut blocks = BTreeMap::new();
        generate_ores(&mut random, [-1, -1], |p, state| {
            if (0..256).contains(&p[1]) && blocks.get(&p).copied().unwrap_or(16) >> 4 == 1 {
                blocks.insert(p, state);
            }
        });
        assert_eq!(blocks.len(), 5204);
        let mut h = 0xcbf29ce484222325u64;
        for x in -16..16 {
            for z in -16..16 {
                for y in 0..256 {
                    h = (h ^ u64::from(blocks.get(&[x, y, z]).copied().unwrap_or(16)))
                        .wrapping_mul(0x100000001b3);
                }
            }
        }
        assert_eq!(h, 0x6e998d2f677469b6);
        assert_eq!(random.long(), 6232022826071505423);
    }
}
