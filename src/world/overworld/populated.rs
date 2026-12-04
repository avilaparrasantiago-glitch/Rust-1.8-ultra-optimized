use super::monument::MonumentChanges;
use super::temple::scattered::{ScatteredChanges, structure_mob};
use super::village::{PopulationDelta, populate_villages};
use super::{
    JavaRandom, Overworld,
    column::pack,
    decoration::{
        DecorationWorld,
        biomes::{BiomeWorld, DecoratorState},
        plants::PlantWorld,
    },
    dungeons::DungeonWorld,
    lakes::LakeWorld,
};
use crate::world::anvil::structures::{Family, StructureFile};
use crate::world::arena::{Column, ColumnPos};
mod density_tiles;
mod mines;
mod neighbors;
mod ore_plan;
mod pieces;
mod primer_region;
mod raw;
use raw::{Raw, material_solid, opacity, surface};
mod decoration;
mod journal;
use crossbeam_channel::{Receiver, Sender};
use fastnbt::Value;
use flate2::read::GzDecoder;
use mines::MineDelta;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::{BufReader, BufWriter, Write};
use std::sync::Arc;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::File,
    io,
    path::{Path, PathBuf},
};

type Pos = [i32; 3];
const RAW_CACHE_CAPACITY: usize = 2048;
fn column([x, _, z]: Pos) -> ColumnPos {
    (x >> 4, z >> 4)
}
fn index([x, y, z]: Pos) -> usize {
    ((y << 8) | ((z & 15) << 4) | (x & 15)) as usize
}

#[derive(Default, Serialize, Deserialize)]
struct Changes {
    blocks: Vec<(u16, u16)>,
    tiles: Vec<(u16, Vec<u8>)>,
    ticks: Vec<(u16, u16, i32)>,
}
impl Changes {
    fn apply(&self, col: &mut Raw) -> io::Result<()> {
        for &(offset, state) in &self.blocks {
            let i = usize::from(offset);
            // Dirty offsets store the final snapshot. Decoration may replace
            // a block and restore its ID while removing its tile or tick.
            col.tiles.remove(&i);
            col.ticks.remove(&i);
            col.write(i, state);
        }
        for (i, nbt) in &self.tiles {
            col.tiles.insert(
                usize::from(*i),
                fastnbt::from_bytes(nbt).map_err(io::Error::other)?,
            );
        }
        for &(i, fluid, delay) in &self.ticks {
            col.ticks.insert(i.into(), (fluid, delay));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    #[serde(skip)]
    village: PopulationDelta,
    #[serde(skip)]
    features_enabled: bool,
    #[serde(skip)]
    monument: MonumentChanges,
    #[serde(skip)]
    scattered: ScatteredChanges,
    #[serde(skip)]
    pyramid_chests: Vec<[i32; 3]>,
    #[serde(skip)]
    holds: Vec<Vec<u8>>,
    #[serde(skip)]
    mines: MineDelta,
    owner: ColumnPos,
    generators: DecoratorState,
    columns: Vec<(ColumnPos, Changes)>,
}
impl Record {
    fn changes_inputs(&self, generators: &DecoratorState) -> bool {
        self.generators != *generators
            || !self.village.starts.is_empty()
            || !self.mines.starts.is_empty()
            || !self.scattered.starts.is_empty()
            || !self.monument.starts.is_empty()
            || !self.pyramid_chests.is_empty()
            || !self.holds.is_empty()
    }

    fn update_features(
        &self,
        provider: &Overworld,
        features: &mut [(Family, StructureFile, bool); 2],
    ) -> io::Result<()> {
        if !self.features_enabled {
            return Ok(());
        }
        for (family, file, dirty) in features {
            *dirty |= provider.discover_features(*family, self.owner, file)?;
            if *family == Family::Monument && !self.monument.starts.is_empty() {
                self.monument.apply(file)?;
                *dirty = true;
            }
            if *family == Family::Temple
                && (!self.pyramid_chests.is_empty() || !self.scattered.starts.is_empty())
            {
                self.scattered.apply(file)?;
                file.record_pyramid_chests(&self.pyramid_chests)?;
                *dirty = true;
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct DirtyBlocks {
    sections: [Option<Box<[u64; 64]>>; 16],
    count: usize,
}

impl DirtyBlocks {
    fn mark(&mut self, offset: usize) {
        let section = self.sections[offset >> 12].get_or_insert_with(|| Box::new([0; 64]));
        let word = &mut section[(offset >> 6) & 63];
        let bit = 1 << (offset & 63);
        self.count += usize::from(*word & bit == 0);
        *word |= bit;
    }

    fn offsets(&self) -> impl Iterator<Item = u16> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter_map(|(y, s)| Some((y, s.as_deref()?)))
            .flat_map(|(y, section)| {
                section
                    .iter()
                    .copied()
                    .enumerate()
                    .flat_map(move |(word, mut bits)| {
                        let base = (y * 4096 + word * 64) as u16;
                        std::iter::from_fn(move || {
                            if bits == 0 {
                                return None;
                            }
                            let offset = base + bits.trailing_zeros() as u16;
                            bits &= bits - 1;
                            Some(offset)
                        })
                    })
            })
    }
}

struct Neighbors<'a> {
    ore_plan: Option<&'a ore_plan::OrePlan>,
    origin: ColumnPos,
    columns: [Option<raw::ColumnAccess<'a>>; 16],
    dirty: [DirtyBlocks; 16],
    outside: Cell<bool>,
}
fn emission(id: u16) -> u8 {
    super::climate::block_properties(id)[1]
}

/// Flush on the existing Anvil save worker. Failed snapshots keep all records
/// queued for the next save. Each published batch is an atomic sequence.
pub(crate) struct JournalWriter {
    villages: StructureFile,
    dirty_villages: bool,
    provider: Overworld,
    features: [(Family, StructureFile, bool); 2],
    holds: StructureFile,
    dirty_holds: bool,
    mine_index: StructureFile,
    world_dir: PathBuf,
    dirty_index: bool,
    dir: PathBuf,
    _lease: File,
    rx: Receiver<Arc<Record>>,
    pending: Vec<Arc<Record>>,
    saved: usize,
}
/// Each committed owner records its writes to every neighbor together with
/// the biome generators' continuation state. A cached column can be evicted
/// and reconstructed from its primer and the ordered records that touched it.
pub(crate) struct Population {
    villages: StructureFile,
    population_mobs: BTreeMap<ColumnPos, Vec<Value>>,
    temples: StructureFile,
    monuments: StructureFile,
    structure_mobs: BTreeMap<ColumnPos, BTreeMap<Pos, Value>>,
    holds: StructureFile,
    pub(crate) ring: [ColumnPos; 3],
    pub(crate) eye_targets: Arc<std::sync::RwLock<Vec<Pos>>>,
    mine_index: StructureFile,
    carts: BTreeMap<ColumnPos, BTreeMap<Pos, Value>>,
    provider: Arc<Overworld>,
    journal_tx: Option<Sender<Arc<Record>>>,
    pub(crate) journal: Option<JournalWriter>,
    records: Vec<Arc<Record>>,
    raw: HashMap<ColumnPos, Raw>,
    owners: HashSet<ColumnPos>,
    history: HashMap<ColumnPos, Vec<usize>>,
    generators: DecoratorState,
    recency: BTreeSet<(u64, ColumnPos)>,
    clock: u64,
}
impl Population {
    fn insert_raw(&mut self, pos: ColumnPos, mut col: Raw) -> io::Result<()> {
        if let Some(ids) = self.history.get(&pos) {
            for &seq in ids {
                for (target, changes) in &self.records[seq].columns {
                    if *target == pos {
                        changes.apply(&mut col)?;
                        break;
                    }
                }
            }
        }
        self.raw.insert(pos, col);
        Ok(())
    }
    #[cfg(test)]
    fn prepare(&mut self, positions: &[ColumnPos]) -> io::Result<()> {
        let missing: Vec<_> = positions
            .iter()
            .copied()
            .filter(|p| !self.raw.contains_key(p))
            .collect();
        let build = Self::primer_builder(self.provider.clone(), &missing);
        for p in missing {
            self.insert_raw(p, build(p))?;
        }
        self.touch(positions)
    }
    fn touch(&mut self, positions: &[ColumnPos]) -> io::Result<()> {
        for &p in positions {
            self.clock += 1;
            let c = self
                .raw
                .get_mut(&p)
                .ok_or_else(|| io::Error::other("missing pinned column"))?;
            self.recency.remove(&(c.last_used, p));
            c.last_used = self.clock;
            self.recency.insert((self.clock, p));
        }
        while self.raw.len() > RAW_CACHE_CAPACITY {
            let (_, oldest) = self
                .recency
                .pop_first()
                .ok_or_else(|| io::Error::other("missing cache recency entry"))?;
            self.raw.remove(&oldest);
        }
        Ok(())
    }
    #[cfg(test)]
    fn ensure(&mut self, pos: ColumnPos) -> io::Result<()> {
        self.prepare(&[pos])
    }
    pub(crate) fn columns(&mut self, positions: &[ColumnPos]) -> io::Result<Vec<Column>> {
        #[cfg(test)]
        let start = std::time::Instant::now();
        let mut owners = Vec::new();
        let mut seen = HashSet::new();
        let mut required = Vec::new();
        let mut wanted = HashSet::new();
        for &(x, z) in positions {
            for cx in x - 2..=x + 1 {
                for cz in z - 2..=z + 1 {
                    if self.owners.contains(&(cx, cz)) || !seen.insert((cx, cz)) {
                        continue;
                    }
                    owners.push((cx, cz));
                    for rx in cx - 1..=cx + 2 {
                        for rz in cz - 1..=cz + 2 {
                            if wanted.insert((rx, rz)) {
                                required.push((rx, rz));
                            }
                        }
                    }
                }
            }
            if wanted.insert((x, z)) {
                required.push((x, z));
            }
        }
        if required.len() > RAW_CACHE_CAPACITY {
            let (first, rest) = positions.split_at(positions.len() / 2);
            let mut out = self.columns(first)?;
            out.extend(self.columns(rest)?);
            return Ok(out);
        }
        let missing: Vec<_> = required
            .iter()
            .copied()
            .filter(|p| !self.raw.contains_key(p))
            .collect();
        // Pin the entire working set before inserting new primers. Evict only
        // nonparticipants, so replay and decoration always see a full halo.
        let mut excess = (self.raw.len() + missing.len()).saturating_sub(RAW_CACHE_CAPACITY);
        if excess > 0 {
            self.recency.retain(|&(_, pos)| {
                if excess > 0 && !wanted.contains(&pos) {
                    self.raw.remove(&pos);
                    excess -= 1;
                    return false;
                }
                true
            });
        }
        let build = Self::primer_builder(self.provider.clone(), &missing);
        let generated: Vec<_> = missing.par_iter().map(|&p| (p, build(p))).collect();
        for (p, raw) in generated {
            self.insert_raw(p, raw)?;
            self.recency.insert((0, p));
        }
        self.touch(&required)?;
        #[cfg(test)]
        let primers_done = std::time::Instant::now();
        if let Err(error) = self.decorate_batch(&owners) {
            // Drop uncommitted speculative writes. The next request replays
            // only records that completed in reference order.
            self.raw.clear();
            self.recency.clear();
            return Err(error);
        }
        #[cfg(test)]
        let decorated = std::time::Instant::now();
        let result = positions.par_iter().map(|&p| self.pack_column(p)).collect();
        #[cfg(test)]
        if std::env::var_os("SYRUST_POPULATION_TIMING").is_some() {
            println!(
                "Cold batch: {} primers, {} owners. Primer {:?}, decoration {:?}, packing {:?}",
                missing.len(),
                owners.len(),
                primers_done - start,
                decorated - primers_done,
                decorated.elapsed()
            );
        }
        result
    }
    pub(crate) fn column(&mut self, pos: ColumnPos) -> io::Result<Column> {
        self.columns(&[pos])?
            .pop()
            .ok_or_else(|| io::Error::other("missing populated column"))
    }
    fn pack_column(&self, pos: ColumnPos) -> io::Result<Column> {
        let raw = &self.raw[&pos];
        let mut col = pack(&raw.states, raw.biomes);
        let ticks = raw
            .ticks
            .iter()
            .map(|(&i, &(id, delay))| {
                Value::Compound(
                    [
                        (
                            "i".into(),
                            Value::String(
                                if id == 8 {
                                    "minecraft:flowing_water"
                                } else {
                                    "minecraft:flowing_lava"
                                }
                                .into(),
                            ),
                        ),
                        ("t".into(), Value::Int(delay)),
                        ("p".into(), Value::Int(0)),
                        ("x".into(), Value::Int(pos.0 * 16 + (i & 15) as i32)),
                        ("y".into(), Value::Int((i >> 8) as i32)),
                        ("z".into(), Value::Int(pos.1 * 16 + ((i >> 4) & 15) as i32)),
                    ]
                    .into(),
                )
            })
            .collect();
        crate::world::anvil::store_overworld_tiles(
            pos,
            &mut col,
            raw.tiles.values().cloned().collect(),
            ticks,
            self.carts
                .get(&pos)
                .into_iter()
                .flat_map(|carts| carts.values().cloned())
                .chain(
                    self.structure_mobs
                        .get(&pos)
                        .into_iter()
                        .flat_map(|m| m.values().cloned()),
                )
                .chain(
                    self.population_mobs
                        .get(&pos)
                        .into_iter()
                        .flatten()
                        .cloned(),
                )
                .collect(),
        )?;
        Ok(col)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod batch_tests;
