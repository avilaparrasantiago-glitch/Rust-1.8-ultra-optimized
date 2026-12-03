use super::{Biomes, JavaRandom, Overworld};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StructureGrid {
    Village,
    ScatteredFeature,
    OceanMonument,
}

impl Overworld {
    /// Each population window rediscovers the same village, monument and temple
    /// candidates. Only biome viability is immutable; pieces and their NBT
    /// must still come from the current structure index.
    pub(super) fn viable_site(&self, grid: StructureGrid, cx: i32, cz: i32) -> bool {
        type Site = (i64, i64, StructureGrid, i32, i32);
        thread_local! {
            static SITES: [std::cell::Cell<Option<(Site, bool)>>; 64] =
                const { [const { std::cell::Cell::new(None) }; 64] };
        }
        let key = (self.seed, self.biomes.seed, grid, cx, cz);
        let slot = (cx as usize).wrapping_mul(31) ^ cz as usize ^ (grid as usize * 17);
        SITES.with(|sites| {
            let cell = &sites[slot & 63];
            if let Some((cached, value)) = cell.get()
                && cached == key
            {
                return value;
            }
            let viable = grid.starts_at(self.seed, &self.biomes, cx, cz);
            cell.set(Some((key, viable)));
            viable
        })
    }
}

impl StructureGrid {
    /// Tests both the regional candidate and the biome filters used before piece assembly.
    pub fn starts_at(&self, seed: i64, biomes: &Biomes, cx: i32, cz: i32) -> bool {
        if self.candidate(seed, cx, cz) != (cx, cz) {
            return false;
        }
        let (x, z) = (cx * 16 + 8, cz * 16 + 8);
        match self {
            Self::Village => matches!(biomes.quarter(x >> 2, z >> 2, 1, 1)[0], 1 | 2 | 35),
            Self::ScatteredFeature => matches!(biomes.blocks(x, z, 1, 1)[0], 2 | 6 | 17 | 21 | 22),
            Self::OceanMonument => {
                let (left, top) = ((x - 29) >> 2, (z - 29) >> 2);
                let width = (((x + 29) >> 2) - left + 1) as usize;
                let height = (((z + 29) >> 2) - top + 1) as usize;
                biomes.blocks(x, z, 1, 1)[0] == 24
                    && biomes
                        .quarter(left, top, width, height)
                        .iter()
                        .all(|id| matches!(id, 0 | 7 | 10 | 11 | 24))
            }
        }
    }

    /// Candidate chunk in the 32-chunk cell containing the input chunk.
    /// Biome viability is a subsequent stage.
    pub fn candidate(&self, seed: i64, chunk_x: i32, chunk_z: i32) -> (i32, i32) {
        let (x, z) = (chunk_x.div_euclid(32), chunk_z.div_euclid(32));
        let salt = match self {
            Self::Village => 10387312,
            Self::ScatteredFeature => 14357617,
            Self::OceanMonument => 10387313,
        };
        let mut rng = JavaRandom::new(
            seed.wrapping_add(i64::from(x).wrapping_mul(341873128712))
                .wrapping_add(i64::from(z).wrapping_mul(132897987541))
                .wrapping_add(salt),
        );
        let mut offset = || match self {
            Self::OceanMonument => (rng.bounded(27) + rng.bounded(27)) / 2,
            _ => rng.bounded(24),
        };
        (32 * x + offset(), 32 * z + offset())
    }
}
