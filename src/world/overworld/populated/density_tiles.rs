use super::Overworld;
use rayon::prelude::*;

const SIDE: usize = 4;
struct Tile {
    field: Vec<f64>,
    depth: usize,
}
pub(super) struct DensityTiles {
    tiles: Vec<Option<Tile>>,
    width: usize,
}

// Adjacent chunks share a density ray. Combine their noise calls only when
// Java's 24-bit rebase is the same at every original chunk origin. Within
// the game border the integer coordinate times the 24-bit scale is exact.
fn same_noise_origin(first: i32, last: i32) -> bool {
    if first.unsigned_abs().max(last.unsigned_abs()) > 1_875_000 {
        return false;
    }
    for scale in [684.412_f32, 684.412_f32 / 80., 200.] {
        let mut step = f64::from(scale);
        for _ in 0..16 {
            let wrap = |c: i32| (f64::from(c * 4) * step).floor() as i64 / (1 << 24);
            if wrap(first) != wrap(last) {
                return false;
            }
            step *= 0.5;
        }
    }
    true
}

impl DensityTiles {
    pub(super) fn new(
        provider: &Overworld,
        origin: [i32; 2],
        size: [usize; 2],
        biomes: &[i32],
    ) -> Self {
        let [w, h] = size;
        let width = w.div_ceil(SIDE);
        let stride = w * 4 + 6;
        let tiles = (0..width * h.div_ceil(SIDE))
            .into_par_iter()
            .map(|i| {
                let (x, z) = (i % width * SIDE, i / width * SIDE);
                let (nx, nz) = ((w - x).min(SIDE), (h - z).min(SIDE));
                let (cx, cz) = (origin[0] + x as i32, origin[1] + z as i32);
                if !same_noise_origin(cx, cx + nx as i32 - 1)
                    || !same_noise_origin(cz, cz + nz as i32 - 1)
                {
                    return None;
                }
                let depth = nz * 4 + 1;
                let grid = provider.density_grid(
                    [cx, cz],
                    [nx * 4 + 1, depth],
                    &biomes[z * 4 * stride + x * 4..],
                    stride,
                    true,
                );
                Some(Tile { field: grid, depth })
            })
            .collect();
        Self { tiles, width }
    }

    pub(super) fn field(&self, x: usize, z: usize) -> Option<[f64; 825]> {
        let tile = self.tiles[z / SIDE * self.width + x / SIDE].as_ref()?;
        let mut out = [0.; 825];
        for (gx, row) in out.as_chunks_mut::<{ 5 * 33 }>().0.iter_mut().enumerate() {
            let i = ((x % SIDE * 4 + gx) * tile.depth + z % SIDE * 4) * 33;
            row.copy_from_slice(&tile.field[i..i + 5 * 33]);
        }
        Some(out)
    }
}
