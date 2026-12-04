use super::Overworld;
use crate::world::arena::Column;
pub(crate) use crate::world::generation::pack;

impl Overworld {
    pub fn spawn(&self) -> [i32; 3] {
        let mut r = super::JavaRandom::new(self.seed);
        let (mut x, mut z) = self
            .biomes
            .find_position(0, 0, 256, &mut r, |id| {
                matches!(id, 1 | 4 | 5 | 18 | 19 | 21 | 22)
            })
            .unwrap_or((0, 0));
        for attempt in 0..=1000 {
            let col = self.column(x >> 4, z >> 4);
            let block = |y: usize| {
                col.sections.get(&((y >> 4) as u8)).map_or(0, |s| {
                    s.state((y & 15) * 256 + (z & 15) as usize * 16 + (x & 15) as usize)
                })
            };
            let mut y = 63;
            while y < 255 && block(y + 1) != 0 {
                y += 1;
            }
            if block(y) >> 4 == 2 || attempt == 1000 {
                return [x, y as i32 + 1, z];
            }
            x += r.bounded(64) - r.bounded(64);
            z += r.bounded(64) - r.bounded(64);
        }
        unreachable!()
    }
    pub(crate) fn column(&self, cx: i32, cz: i32) -> Column {
        let (states, biomes) = self.primer(cx, cz);
        pack(&states, biomes)
    }
    pub(super) fn primer(&self, cx: i32, cz: i32) -> (Vec<u16>, [u8; 256]) {
        let ids = self.biomes.blocks(cx * 16, cz * 16, 16, 16);
        let biomes = self.biomes.quarter(cx * 4 - 2, cz * 4 - 2, 10, 10);
        let states = self.terrain_with_biomes(cx, cz, &biomes);
        self.finish_primer(cx, cz, &ids, states, None)
    }
    pub(super) fn finish_primer(
        &self,
        cx: i32,
        cz: i32,
        ids: &[i32],
        mut states: Vec<u16>,
        region: Option<&crate::world::generation::carvers::CarvingRegion>,
    ) -> (Vec<u16>, [u8; 256]) {
        self.replace_blocks_for_biome(cx, cz, ids, &mut states);
        if let Some(region) = region {
            region.carve(cx, cz, &mut states, ids);
        } else {
            for phase in [super::Carver::Caves, super::Carver::Ravine] {
                phase.carve(self.seed, cx, cz, &mut states, ids);
            }
        }
        if self.structures {
            self.desert_temple(cx, cz, &mut states);
        }
        (states, std::array::from_fn(|i| ids[i] as u8))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "release performance measurement"]
    fn lit_packet_timing() {
        let terrain = Overworld::new(4862413858852300341);
        let mut samples = Vec::new();
        for x in -6..6 {
            for z in -6..6 {
                let (states, biomes) = terrain.primer(x, z);
                let start = std::time::Instant::now();
                let column = pack(&states, biomes);
                std::hint::black_box(column.packet((x, z)));
                samples.push(start.elapsed());
            }
        }
        samples.sort_unstable();
        println!(
            "144 newly packed lit packets (ms), p50 {:.3}, p95 {:.3}, max {:.3}",
            samples[71].as_secs_f64() * 1000.,
            samples[136].as_secs_f64() * 1000.,
            samples[143].as_secs_f64() * 1000.
        );
    }
}
