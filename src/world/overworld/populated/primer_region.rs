use super::{ColumnPos, Overworld, density_tiles::DensityTiles};
use crate::world::generation::carvers::CarvingRegion;

pub(super) struct PrimerRegion {
    origin: ColumnPos,
    width: usize,
    surface: Vec<i32>,
    quarter: Vec<i32>,
    tracks: Option<CarvingRegion>,
    density: Option<DensityTiles>,
}

impl PrimerRegion {
    pub(super) fn new(provider: &Overworld, positions: &[ColumnPos]) -> Option<Self> {
        let &(x, z) = positions.first()?;
        let (x0, z0, x1, z1) = positions
            .iter()
            .fold((x, z, x, z), |(a, b, c, d), &(x, z)| {
                (a.min(x), b.min(z), c.max(x), d.max(z))
            });
        let width = (i64::from(x1) - i64::from(x0) + 1) as usize;
        let height = (i64::from(z1) - i64::from(z0) + 1) as usize;
        let area = width.saturating_mul(height);
        if positions.len() < 2 || area > positions.len() * 3 {
            return None;
        }
        let surface = provider
            .biomes
            .blocks(x0 * 16, z0 * 16, width * 16, height * 16);
        let quarter =
            provider
                .biomes
                .quarter(x0 * 4 - 2, z0 * 4 - 2, width * 4 + 6, height * 4 + 6);
        let dense = positions.len() >= 32 && area <= 1024;
        let (tracks, density) = if dense {
            rayon::join(
                || {
                    ((width + 16) * (height + 16) <= 4096)
                        .then(|| CarvingRegion::new(provider.seed, x0, z0, width, height))
                },
                || {
                    (area <= positions.len() * 2)
                        .then(|| DensityTiles::new(provider, [x0, z0], [width, height], &quarter))
                },
            )
        } else {
            (None, None)
        };
        Some(Self {
            origin: (x0, z0),
            width,
            surface,
            quarter,
            tracks,
            density,
        })
    }

    pub(super) fn primer(
        &self,
        provider: &Overworld,
        (cx, cz): ColumnPos,
    ) -> (Vec<u16>, [u8; 256]) {
        let dx = (cx - self.origin.0) as usize;
        let dz = (cz - self.origin.1) as usize;
        let ids: [i32; 256] = std::array::from_fn(|i| {
            self.surface[(dz * 16 + i / 16) * self.width * 16 + dx * 16 + i % 16]
        });
        let field = self.density.as_ref().and_then(|tile| tile.field(dx, dz));
        let states = field.map_or_else(
            || {
                let stride = self.width * 4 + 6;
                let biomes: [i32; 100] = std::array::from_fn(|i| {
                    self.quarter[(dz * 4 + i / 10) * stride + dx * 4 + i % 10]
                });
                provider.terrain_with_biomes(cx, cz, &biomes)
            },
            Overworld::interpolate_density,
        );
        provider.finish_primer(cx, cz, &ids, states, self.tracks.as_ref())
    }
}
