use super::{ColumnPos, JavaRandom, Neighbors, Population, column, index, raw::ColumnAccess};
use crate::world::overworld::{decoration::biomes::Biome, ores};
use std::cell::Cell;

/// Only geometry is predicted. Each ore still checks the current block in
/// reference order, and any change to the incoming Java RNG rejects the plan.
pub(super) struct OrePlan {
    start: JavaRandom,
    end: JavaRandom,
    columns: [Vec<(u16, u16)>; 16],
}

impl OrePlan {
    pub(super) fn prepare(population: &Population, (cx, cz): ColumnPos) -> Option<Self> {
        let origin = (cx - 1, cz - 1);
        let columns = std::array::from_fn(|i| {
            let p = (origin.0 + (i / 4) as i32, origin.1 + (i % 4) as i32);
            Some(ColumnAccess::Snapshot {
                base: population.raw.get(&p)?,
                changed: None,
            })
        });
        let mut world = Neighbors {
            origin,
            columns,
            dirty: Default::default(),
            outside: Cell::new(false),
            ore_plan: None,
        };
        // A roofed forest grows an entire grove before sampling its ores.
        // Overlapping canopies frequently change this owner's random stream.
        if matches!(population.raw.get(&(cx + 1, cz + 1))?.biomes[0], 29 | 157) {
            return None;
        }
        let chunk = [cx, cz];
        let (id, mut random) = population
            .provider
            .populate_base(&mut world, chunk, |_, _| false);
        Biome::from_id(id)?.before_ores(&mut world, &mut random, chunk);
        let start = random.clone();
        let mut columns: [Vec<_>; 16] = Default::default();
        ores::populate_ores(&mut random, chunk, 255, |pos, ore| {
            if (0..256).contains(&pos[1]) {
                if let Some(slot) = world.slot(column(pos)) {
                    columns[slot].push((index(pos) as u16, ore));
                } else {
                    world.outside.set(true);
                }
            }
        });
        (!world.outside.get()).then_some(Self {
            start,
            end: random,
            columns,
        })
    }

    pub(super) fn apply(&self, world: &mut Neighbors<'_>, random: &mut JavaRandom) -> bool {
        if *random != self.start {
            return false;
        }
        for (slot, writes) in self.columns.iter().enumerate() {
            if writes.is_empty() {
                continue;
            }
            let Some(col) = world.columns[slot].as_deref_mut() else {
                world.outside.set(true);
                continue;
            };
            for &(offset, ore) in writes {
                let i = usize::from(offset);
                let state = &mut col.states[i];
                if *state >> 4 == 1 && *state != ore {
                    *state = ore;
                    world.dirty[slot].mark(i);
                }
            }
        }
        *random = self.end.clone();
        true
    }
}
