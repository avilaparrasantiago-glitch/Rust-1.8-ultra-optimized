pub(crate) mod carvers;
mod column;
mod noise;

pub use carvers::Carver;
pub(crate) use column::pack;
pub use noise::Octaves;

pub struct JavaRandom(u64);

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self((seed as u64 ^ 0x5deece66d) & ((1 << 48) - 1))
    }

    pub(crate) fn bits(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> (48 - count)) as u32
    }

    pub(crate) fn long(&mut self) -> i64 {
        let upper = i64::from(self.bits(32)) << 32;
        upper.wrapping_add(i64::from(self.bits(32) as i32))
    }

    pub(crate) fn double(&mut self) -> f64 {
        let high = u64::from(self.bits(26)) << 27;
        (high | u64::from(self.bits(27))) as f64 / (1u64 << 53) as f64
    }

    pub(crate) fn bounded(&mut self, bound: i32) -> i32 {
        loop {
            let bits = self.bits(31) as i32;
            if bound & (bound - 1) == 0 {
                return ((i64::from(bits) * i64::from(bound)) >> 31) as i32;
            }
            let value = bits % bound;
            if (bits - value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }
}

pub fn rectangles<const N: usize>(mut bytes: &'static [u8]) -> [&'static [u8]; N] {
    std::array::from_fn(|_| {
        let size = usize::from(u16::from_be_bytes([bytes[0], bytes[1]])) * 8;
        let (shape, rest) = bytes[2..].split_at(size);
        bytes = rest;
        shape
    })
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
