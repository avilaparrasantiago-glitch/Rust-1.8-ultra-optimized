use super::*;
#[derive(Default)]
pub(super) struct Placed {
    pub(super) village: PopulationDelta,
    pub(super) holds: Vec<Vec<u8>>,
    pub(super) scattered: ScatteredChanges,
    pub(super) pyramid_chests: Vec<Pos>,
    pub(super) monument: MonumentChanges,
    pub(super) mines: MineDelta,
}

impl Population {
    pub(super) fn place_structures(
        &self,
        pos: ColumnPos,
        world: &mut Neighbors<'_>,
        rng: &mut JavaRandom,
        monuments: &StructureFile,
        temples: &StructureFile,
    ) -> io::Result<Placed> {
        Ok(Placed {
            mines: mines::place(&self.mine_index, self.provider.seed, pos, world, rng)?,
            village: populate_villages(&self.provider, &self.villages, pos, world, rng)?,
            holds: place_holds(&self.provider, &self.holds, self.ring, pos, world, rng)?,
            pyramid_chests: self.provider.pyramid_chests(temples, pos, world, rng),
            scattered: self.provider.scattered_pieces(temples, pos, world, rng)?,
            monument: self.provider.monument_pieces(monuments, pos, world, rng)?,
        })
    }
}
fn place_holds(
    provider: &Overworld,
    index: &StructureFile,
    ring: [ColumnPos; 3],
    (cx, cz): ColumnPos,
    world: &mut impl DungeonWorld,
    rng: &mut JavaRandom,
) -> io::Result<Vec<Vec<u8>>> {
    let mut changes = Vec::new();
    for (sx, sz) in ring {
        if (cx - sx).abs() > 8 || (cz - sz).abs() > 8 {
            continue;
        }
        let loaded = index.get(sx, sz);
        let temporary;
        let start = if let Some(start) = loaded {
            start
        } else {
            temporary = provider
                .stronghold_start_nbt(sx, sz)
                .ok_or_else(|| io::Error::other("missing stronghold"))?;
            &temporary
        };
        if let Some(Value::IntArray(bb)) = start.get("BB")
            && bb.len() == 6
            && (bb[0] > cx * 16 + 23
                || bb[3] < cx * 16 + 8
                || bb[2] > cz * 16 + 23
                || bb[5] < cz * 16 + 8)
        {
            if loaded.is_none() {
                changes.push(fastnbt::to_bytes(start).map_err(io::Error::other)?);
            }
            continue;
        }
        let mut next = start.clone();
        crate::world::overworld::stronghold::populate_start(&mut next, world, [cx, cz], rng)?;
        if loaded.is_none() || next != *start {
            changes.push(fastnbt::to_bytes(&next).map_err(io::Error::other)?);
        }
    }
    Ok(changes)
}
