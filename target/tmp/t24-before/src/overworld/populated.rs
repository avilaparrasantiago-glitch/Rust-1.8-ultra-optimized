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
use crate::arena::{Column, ColumnPos};
use fastnbt::Value;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io,
    path::{Path, PathBuf},
};

type Pos = [i32; 3];
fn column([x, _, z]: Pos) -> ColumnPos {
    (x >> 4, z >> 4)
}
fn index([x, y, z]: Pos) -> usize {
    ((y << 8) | ((z & 15) << 4) | (x & 15)) as usize
}

struct Raw {
    states: Vec<u16>,
    biomes: [u8; 256],
    tiles: BTreeMap<usize, Value>,
    ticks: BTreeMap<usize, (u16, i32)>,
    last_used: u64,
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
            if col.states[i] >> 4 != state >> 4 {
                col.tiles.remove(&i);
                col.ticks.remove(&i);
            }
            col.states[i] = state;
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
    owner: ColumnPos,
    generators: DecoratorState,
    columns: Vec<(ColumnPos, Changes)>,
}
struct Neighbors<'a> {
    raw: &'a mut HashMap<ColumnPos, Raw>,
    dirty: BTreeMap<ColumnPos, BTreeMap<u16, u16>>,
    outside: Cell<bool>,
}
impl LakeWorld for Neighbors<'_> {
    fn state(&self, p: Pos) -> u16 {
        if !(0..256).contains(&p[1]) {
            return 0;
        }
        match self.raw.get(&column(p)) {
            Some(c) => c.states[index(p)],
            None => {
                self.outside.set(true);
                0
            }
        }
    }
    fn set_state(&mut self, p: Pos, s: u16) {
        if !(0..256).contains(&p[1]) {
            return;
        }
        let pos = column(p);
        let Some(c) = self.raw.get_mut(&pos) else {
            self.outside.set(true);
            return;
        };
        let i = index(p);
        if c.states[i] != s {
            if c.states[i] >> 4 != s >> 4 {
                c.tiles.remove(&i);
                c.ticks.remove(&i);
            }
            self.dirty.entry(pos).or_default().insert(i as u16, s);
            c.states[i] = s;
        }
    }
    fn solid(&self, p: Pos) -> bool {
        !matches!(self.state(p)>>4,0|6|8..=11|31|32|37..=40|50|51|59|78|83|104..=106|111|127|141|142|175)
    }
    fn liquid(&self, p: Pos) -> bool {
        matches!(self.state(p) >> 4, 8..=11)
    }
    fn skylight(&self, [x, y, z]: Pos) -> u8 {
        let mut light = 15u8;
        for cy in (y.max(0)..256).rev() {
            let opacity = match self.state([x, cy, z]) >> 4 {
                0 | 6 | 31 | 32 | 37..=40 | 50 | 78 | 83 | 106 | 111 | 175 => 0,
                18 | 161 => 1,
                8 | 9 | 79 => 3,
                _ => 15,
            };
            light = light.saturating_sub(opacity);
            if light == 0 {
                break;
            }
        }
        light
    }
    fn mycelium_surface(&self, p: Pos) -> bool {
        self.raw
            .get(&column(p))
            .is_some_and(|c| matches!(c.biomes[index([p[0], 0, p[2]])], 14 | 15))
    }
    fn can_freeze(&self, p: Pos) -> bool {
        matches!(self.state(p), 128 | 144)
            && self.raw.get(&column(p)).is_some_and(|c| {
                matches!(
                    c.biomes[index([p[0], 0, p[2]])],
                    10..=13 | 26 | 30 | 31 | 140 | 158
                )
            })
    }
}
impl DungeonWorld for Neighbors<'_> {
    fn full_block(&self, p: Pos) -> bool {
        PlantWorld::full_block(self, p)
    }
    fn set_tile(&mut self, p: Pos, nbt: Value) {
        if let Some(c) = self.raw.get_mut(&column(p)) {
            c.tiles.insert(index(p), nbt);
        }
    }
}
impl PlantWorld for Neighbors<'_> {
    fn combined_light(&self, p: Pos) -> u8 {
        self.skylight(p)
    }
    fn full_block(&self, p: Pos) -> bool {
        self.solid(p)
            && !matches!(
                self.state(p) >> 4,
                44 | 52 | 53 | 54 | 60 | 81 | 85 | 96 | 101 | 102 | 109 | 128 | 134
                    ..=136 | 139 | 156 | 163 | 164 | 171 | 182
            )
    }
}
impl DecorationWorld for Neighbors<'_> {
    fn top_solid_or_liquid(&self, x: i32, z: i32) -> i32 {
        (0..256)
            .rev()
            .find(|&y| self.solid([x, y, z]) && !matches!(self.state([x, y, z]) >> 4, 18 | 161))
            .map_or(0, |y| y + 1)
    }
}
impl BiomeWorld for Neighbors<'_> {
    fn height(&self, x: i32, z: i32) -> i32 {
        (0..256)
            .rev()
            .find(|&y| {
                !matches!(
                    self.state([x, y, z]) >> 4,
                    0 | 6 | 31 | 32 | 37..=40 | 50 | 78 | 83 | 106 | 111 | 175
                )
            })
            .map_or(0, |y| y + 1)
    }
    fn tick_spring(&mut self, p: Pos, fluid: u16, _: &mut JavaRandom) {
        let delay = if fluid == 8 { 5 } else { 30 };
        let [x, y, z] = p;
        self.set_state(p, (fluid + 1) << 4);
        for dest in [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]] {
            if self.state(dest) == 0 {
                self.set_state(dest, (fluid << 4) | if fluid == 8 { 1 } else { 2 });
                if let Some(c) = self.raw.get_mut(&column(dest)) {
                    c.ticks.insert(index(dest), (fluid, delay));
                }
            }
        }
    }
}

/// Each committed owner records its writes to every neighbor together with
/// the biome generators' continuation state. A cached column can be evicted
/// and reconstructed from its primer and the ordered records that touched it.
pub(crate) struct Population {
    provider: Overworld,
    dir: PathBuf,
    _lease: File,
    _temporary: Option<tempfile::TempDir>,
    raw: HashMap<ColumnPos, Raw>,
    owners: HashSet<ColumnPos>,
    history: HashMap<ColumnPos, Vec<usize>>,
    generators: DecoratorState,
    clock: u64,
}
impl Population {
    pub(crate) fn open(seed: i64, path: Option<&Path>) -> io::Result<Self> {
        let temporary = if path.is_none() {
            Some(tempfile::tempdir()?)
        } else {
            None
        };
        let dir = match path {
            Some(p) => p.to_owned(),
            None => temporary.as_ref().unwrap().path().to_owned(),
        };
        std::fs::create_dir_all(&dir)?;
        let lease = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join("owner.lock"))?;
        lease.try_lock().map_err(io::Error::other)?;
        let mut this = Self {
            provider: Overworld::new(seed),
            dir,
            _lease: lease,
            _temporary: temporary,
            raw: HashMap::new(),
            owners: HashSet::new(),
            history: HashMap::new(),
            generators: Default::default(),
            clock: 0,
        };
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&this.dir)? {
            let p = entry?.path();
            if p.extension().is_some_and(|e| e == "gz") {
                files.push(p);
            }
        }
        files.sort();
        for (seq, path) in files.into_iter().enumerate() {
            if path != this.path(seq) {
                return Err(io::Error::other("incomplete population journal"));
            }
            let rec = this.read(seq)?;
            this.remember(seq, rec);
        }
        Ok(this)
    }
    fn path(&self, id: usize) -> PathBuf {
        self.dir.join(format!("{id:016x}.gz"))
    }
    fn read(&self, id: usize) -> io::Result<Record> {
        Ok(serde_json::from_reader(GzDecoder::new(File::open(
            self.path(id),
        )?))?)
    }
    fn remember(&mut self, seq: usize, rec: Record) {
        self.owners.insert(rec.owner);
        self.generators = rec.generators;
        for (pos, _) in rec.columns {
            self.history.entry(pos).or_default().push(seq);
        }
    }
    fn ensure(&mut self, pos: ColumnPos) -> io::Result<()> {
        if let Some(c) = self.raw.get_mut(&pos) {
            c.last_used = self.clock;
            return Ok(());
        }
        let (states, biomes) = self.provider.primer(pos.0, pos.1);
        let mut col = Raw {
            states,
            biomes,
            tiles: Default::default(),
            ticks: Default::default(),
            last_used: self.clock,
        };
        if let Some(ids) = self.history.get(&pos) {
            for &seq in ids {
                for (target, changes) in self.read(seq)?.columns {
                    if target == pos {
                        changes.apply(&mut col)?;
                        break;
                    }
                }
            }
        }
        self.raw.insert(pos, col);
        Ok(())
    }
    fn populate_owner(&mut self, pos: ColumnPos) -> io::Result<()> {
        if self.owners.contains(&pos) {
            return Ok(());
        }
        self.clock += 1;
        for x in pos.0 - 1..=pos.0 + 2 {
            for z in pos.1 - 1..=pos.1 + 2 {
                self.ensure((x, z))?;
            }
        }
        let seq = self.owners.len();
        let path = self.path(seq);
        let mut world = Neighbors {
            raw: &mut self.raw,
            dirty: Default::default(),
            outside: Cell::new(false),
        };
        let mut generators = self.generators.clone();
        self.provider
            .populate(&mut world, [pos.0, pos.1], &mut generators, |_, _| false);
        let result = (|| {
            if world.outside.get() {
                return Err(io::Error::other("population exceeded loaded neighbors"));
            }
            let mut columns = Vec::new();
            for (pos, blocks) in world.dirty {
                let c = &world.raw[&pos];
                let mut changes = Changes::default();
                for (i, state) in blocks {
                    changes.blocks.push((i, state));
                    if let Some(tile) = c.tiles.get(&usize::from(i)) {
                        changes
                            .tiles
                            .push((i, fastnbt::to_bytes(tile).map_err(io::Error::other)?));
                    }
                    if let Some(&(fluid, delay)) = c.ticks.get(&usize::from(i)) {
                        changes.ticks.push((i, fluid, delay));
                    }
                }
                columns.push((pos, changes));
            }
            let rec = Record {
                owner: pos,
                generators,
                columns,
            };
            let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
            let mut zip = GzEncoder::new(tmp.as_file_mut(), Compression::fast());
            serde_json::to_writer(&mut zip, &rec)?;
            zip.finish()?.sync_all()?;
            tmp.persist_noclobber(path).map_err(|e| e.error)?;
            Ok(rec)
        })();
        if result.is_err() {
            self.raw.clear();
        }
        if self.raw.len() > 96 {
            self.raw.retain(|_, c| c.last_used + 3 >= self.clock);
        }
        result.map(|rec| self.remember(seq, rec))
    }
    pub(crate) fn column(&mut self, pos: ColumnPos) -> io::Result<Column> {
        // Complete every owner whose features can reach this column before
        // handing it to the immutable packet cache or accepting player edits.
        for x in pos.0 - 2..=pos.0 + 1 {
            for z in pos.1 - 2..=pos.1 + 1 {
                self.populate_owner((x, z))?;
            }
        }
        self.ensure(pos)?;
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
        crate::anvil::store_overworld_tiles(
            pos,
            &mut col,
            raw.tiles.values().cloned().collect(),
            ticks,
        )?;
        Ok(col)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "release performance measurement"]
    fn cold_population_timing() -> io::Result<()> {
        let mut genr=Population::open(4862413858852300341,None)?;
        let start=std::time::Instant::now();
        for x in -6..6 {for z in -6..6 {
            std::hint::black_box(genr.column((x,z))?);
        }}
        println!("144 cold columns: {:.3} ms/column",start.elapsed().as_secs_f64()*1000./144.);
        // Outside the timer, compare every packed block state and light plane
        // with the previous implementation on exactly the measured footprint.
        use sha2::{Digest,Sha256};
        let mut digest=Sha256::new();
        for x in -6..6 {for z in -6..6 {
            let col=genr.column((x,z))?;
            digest.update(col.biomes);
            for (sy,section) in col.sections {
                digest.update([sy]);
                for state in section.palette {digest.update(state.to_le_bytes());}
                digest.update(section.indices);
                if let Some(light)=section.light {for plane in *light {digest.update(plane);}}
            }
        }}
        println!("columns SHA-256: {:x}",digest.finalize());
        Ok(())
    }

    #[test]
    fn loaded_neighbors_and_dungeon_tiles_survive_restart() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut generator = Population::open(12345, Some(dir.path()))?;
        generator.provider.structures = false;
        generator.populate_owner((-2, -3))?;
        let mut tiles = Vec::new();
        for cx in -2..=-1 {
            for cz in -3..=-2 {
                let c = &generator.raw[&(cx, cz)];
                tiles.extend(c.tiles.values().cloned());
            }
        }
        assert!(tiles.iter().any(
            |v| matches!(v,Value::Compound(t) if t.get("id")==Some(&Value::String("Chest".into())))
        ));
        let first = generator.column((-2, -3))?;
        let count = generator.owners.len();
        drop(generator);
        let mut reopened = Population::open(12345, Some(dir.path()))?;
        reopened.provider.structures = false;
        let after = reopened.column((-2, -3))?;
        assert_eq!(count, reopened.owners.len());
        for (sy, s) in first.sections {
            for i in 0..4096 {
                assert_eq!(s.state(i), after.sections[&sy].state(i));
            }
        }
        let mut restored = Vec::new();
        for cx in -2..=-1 {
            for cz in -3..=-2 {
                reopened.ensure((cx, cz))?;
                restored.extend(reopened.raw[&(cx, cz)].tiles.values().cloned());
            }
        }
        for tile in tiles {
            assert!(restored.contains(&tile));
        }
        Ok(())
    }
}
