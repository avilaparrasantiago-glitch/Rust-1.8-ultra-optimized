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
use flate2::read::GzDecoder;
use rayon::prelude::*;
use std::sync::Arc;
use crossbeam_channel::{Sender,Receiver};
use std::io::{BufReader,BufWriter,Write};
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
    heightmap: [u8;256],
    solid_top: [u8;256],
    // One cutoff per light level. Zero denotes an unobstructed level.
    sky: Box<[[u16;15];256]>,
}

fn opacity(id:u16)->u8 {match id {
    0|6|31|32|37..=40|50|78|83|106|111|175=>0,18|161=>1,8|9|79=>3,_=>15}}
fn material_solid(id:u16)->bool {
    !matches!(id,0|6|8..=11|31|32|37..=40|50|51|59|78|83|104..=106|111|127|141|142|175)
}
fn surface(id:u16)->bool {material_solid(id) && !matches!(id,18|161)}
impl Raw {
    fn refresh(&mut self,ray:usize,from:usize) {
        let mut cutoffs=[0;15];
        let mut lost=0;
        let mut height=None;
        let mut solid=None;
        for y in (0..=from).rev() {
            let id=self.states[y*256+ray]>>4;
            let attenuation=opacity(id);
            if attenuation!=0 {
                height.get_or_insert(y as u8);
                let next=(lost+usize::from(attenuation)).min(15);
                cutoffs[lost..next].fill(y as u16+1);
                lost=next;
            }
            if surface(id){solid.get_or_insert(y as u8);}
            if lost==15 && solid.is_some(){break;}
        }
        self.sky[ray]=cutoffs;
        self.heightmap[ray]=height.unwrap_or(0);
        self.solid_top[ray]=solid.unwrap_or(0);
    }
    fn write(&mut self,i:usize,state:u16) {
        let old=self.states[i]>>4;
        self.states[i]=state;
        let new=state>>4;
        let y=i>>8;let ray=i&255;
        if (opacity(old)!=opacity(new) && (y+1>=usize::from(self.sky[ray][14]) || y>=usize::from(self.heightmap[ray])))
            || (surface(old)!=surface(new) && y>=usize::from(self.solid_top[ray])) {
            self.refresh(ray,y.max(usize::from(self.heightmap[ray])).max(usize::from(self.solid_top[ray])));
        }
    }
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
            col.write(i,state);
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
            c.write(i,s);
        }
    }
    fn solid(&self, p: Pos) -> bool {
        material_solid(self.state(p)>>4)
    }
    fn liquid(&self, p: Pos) -> bool {
        matches!(self.state(p) >> 4, 8..=11)
    }
    fn skylight(&self, [x, y, z]: Pos) -> u8 {
        let p=[x,0,z];
        if let Some(c)=self.raw.get(&column(p)) {
            let y=y.max(0);
            c.sky[index(p)].iter().filter(|&&h|i32::from(h)<=y).count() as u8
        }else{self.outside.set(true);15}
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
        let p=[x,0,z];
        if let Some(c)=self.raw.get(&column(p)){
            let ray=index(p); let top=c.solid_top[ray];
            i32::from(top)+i32::from(top!=0 || surface(c.states[ray]>>4))
        } else {self.outside.set(true);0}
    }
}
impl BiomeWorld for Neighbors<'_> {
    fn height(&self,x:i32,z:i32)->i32 {
        let p=[x,0,z];
        if let Some(c)=self.raw.get(&column(p)){
            let ray=index(p); let top=c.heightmap[ray];
            i32::from(top)+i32::from(top!=0 || opacity(c.states[ray]>>4)!=0)
        } else {self.outside.set(true);0}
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

/// Flush on the existing Anvil save worker. Failed snapshots keep all records
/// queued for the next save. Each published batch is an atomic sequence.
pub(crate) struct JournalWriter {
    dir:PathBuf,_lease:File,rx:Receiver<Arc<Record>>,pending:Vec<Arc<Record>>,saved:usize
}
impl JournalWriter {
    pub(crate) fn flush(&mut self)->io::Result<()>{
        self.pending.extend(self.rx.try_iter().take(self.rx.len()));
        if self.pending.is_empty(){return Ok(());}
        let mut tmp=tempfile::NamedTempFile::new_in(&self.dir)?;
        {
            let mut out=BufWriter::new(tmp.as_file_mut());
            out.write_all(b"POP1")?;
            bincode::serialize_into(&mut out,&(self.pending.len() as u64)).map_err(io::Error::other)?;
            for rec in &self.pending{bincode::serialize_into(&mut out,rec.as_ref()).map_err(io::Error::other)?;}
            out.flush()?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(self.dir.join(format!("{:016x}.bin",self.saved))).map_err(|e|e.error)?;
        self.saved+=self.pending.len();self.pending.clear();Ok(())
    }
}
/// Each committed owner records its writes to every neighbor together with
/// the biome generators' continuation state. A cached column can be evicted
/// and reconstructed from its primer and the ordered records that touched it.
pub(crate) struct Population {
    provider: Overworld,
    journal_tx: Option<Sender<Arc<Record>>>,
    pub(crate) journal: Option<JournalWriter>,
    records:Vec<Arc<Record>>,
    raw: HashMap<ColumnPos, Raw>,
    owners: HashSet<ColumnPos>,
    history: HashMap<ColumnPos, Vec<usize>>,
    generators: DecoratorState,
    clock: u64,
}
impl Population {
    pub(crate) fn open(seed: i64, path: Option<&Path>) -> io::Result<Self> {
        let (journal_tx,journal) = if let Some(dir)=path {
            std::fs::create_dir_all(dir)?;
            let lease=File::options().create(true).write(true).truncate(false).open(dir.join("owner.lock"))?;
            lease.try_lock().map_err(io::Error::other)?;
            let (tx,rx)=crossbeam_channel::unbounded();
            (Some(tx),Some(JournalWriter{dir:dir.to_owned(),_lease:lease,rx,pending:Vec::new(),saved:0}))
        }else{(None,None)};
        let mut this=Self{
            provider: Overworld::new(seed),
            journal_tx,journal,records:Vec::new(),
            raw: HashMap::new(),
            owners: HashSet::new(),
            history: HashMap::new(),
            generators: Default::default(),
            clock: 0,
        };
        if let Some(dir)=path {
            let mut files=Vec::new();
            for entry in std::fs::read_dir(dir)? {
                let p=entry?.path();
                if p.extension().is_some_and(|e|e=="gz" || e=="bin"){files.push(p);}
            }
            files.sort();
            for file in files {
                let seq=this.records.len();
                let mut reader=BufReader::new(File::open(&file)?);
                if file==dir.join(format!("{seq:016x}.gz")) {
                    this.remember(serde_json::from_reader(GzDecoder::new(reader))?)?;
                } else if file==dir.join(format!("{seq:016x}.bin")) {
                    use std::io::Read;
                    let mut magic=[0;4];reader.read_exact(&mut magic)?;
                    if &magic!=b"POP1"{return Err(io::Error::other("invalid population journal header"));}
                    let count:u64=bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                    if count==0{return Err(io::Error::other("empty population journal batch"));}
                    for _ in 0..count {this.remember(bincode::deserialize_from(&mut reader).map_err(io::Error::other)?)?;}
                    if reader.read(&mut [0;1])?!=0{return Err(io::Error::other("trailing population journal bytes"));}
                }else{return Err(io::Error::other("incomplete population journal"));}
            }
            if let Some(j)=&mut this.journal {j.saved=this.records.len();}
        }
        Ok(this)
    }
    fn remember(&mut self,rec:Record)->io::Result<()>{
        if !self.owners.insert(rec.owner){return Err(io::Error::other("duplicate population journal owner"));}
        self.generators=rec.generators.clone();
        for (pos,_) in &rec.columns {self.history.entry(*pos).or_default().push(self.records.len());}
        self.records.push(Arc::new(rec));
        Ok(())
    }
    fn prepare(&mut self,positions:&[ColumnPos])->io::Result<()> {
        let missing:Vec<_>=positions.iter().copied().filter(|p|!self.raw.contains_key(p)).collect();
        let build=|pos:ColumnPos| -> io::Result<_>{
            let (states,biomes)=self.provider.primer(pos.0,pos.1);
            let mut col=Raw{states,biomes,tiles:Default::default(),ticks:Default::default(),last_used:0,
                heightmap:[0;256],solid_top:[0;256],sky:Box::new([[0;15];256])};
            let highest=col.states.chunks_exact(256).rposition(|layer|layer.iter().any(|&s|s!=0)).unwrap_or(0);
            for ray in 0..256 {col.refresh(ray,highest);}
            if let Some(ids)=self.history.get(&pos){
                for &seq in ids {
                    for (target,changes) in &self.records[seq].columns {
                        if *target==pos {changes.apply(&mut col)?;break;}
                    }
                }
            }
            Ok((pos,col))
        };
        let generated:Vec<_>=if missing.len()<=1 {missing.into_iter().map(build).collect::<io::Result<_>>()?}
            else{missing.into_par_iter().map(build).collect::<io::Result<_>>()?};
        let overflow=(self.raw.len()+generated.len()).saturating_sub(2048);
        if overflow>0 {
            let mut candidates:Vec<_>=self.raw.iter().filter(|(p,_)|!positions.contains(p)).map(|(&p,c)|(c.last_used,p)).collect();
            candidates.select_nth_unstable(overflow-1);
            for (_,p) in candidates.into_iter().take(overflow){self.raw.remove(&p);}
        }
        self.raw.extend(generated);
        for p in positions{self.clock+=1;self.raw.get_mut(p).unwrap().last_used=self.clock;}
        Ok(())
    }
    #[cfg(test)]
    fn ensure(&mut self,pos:ColumnPos)->io::Result<()>{self.prepare(&[pos])}
    #[cfg(test)]
    fn populate_owner(&mut self, pos: ColumnPos) -> io::Result<()> {
        if self.owners.contains(&pos) {
            return Ok(());
        }
        let positions:Vec<_>=(pos.0-1..=pos.0+2).flat_map(|x|(pos.1-1..=pos.1+2).map(move |z|(x,z))).collect();
        self.prepare(&positions)?;
        self.decorate_owner(pos)
    }
    fn decorate_owner(&mut self,pos:ColumnPos)->io::Result<()> {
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
            Ok(rec)
        })();
        if result.is_err() {
            self.raw.clear();
        }
        self.remember(result?)?;
        if let Some(tx)=&self.journal_tx{
            tx.send(self.records.last().unwrap().clone()).map_err(io::Error::other)?;
        }
        Ok(())
    }
    /// Build the union of primer neighborhoods before a contiguous batch.
    /// Population itself always runs in the caller's original order.
    pub(crate) fn prepare_for(&mut self,batch:&[ColumnPos])->io::Result<()> {
        let mut wanted=HashSet::new();
        for &pos in batch{
            wanted.insert(pos);
            for cx in pos.0-2..=pos.0+1 {for cz in pos.1-2..=pos.1+1 {
                if !self.owners.contains(&(cx,cz)){
                    for x in cx-1..=cx+2 {for z in cz-1..=cz+2 {wanted.insert((x,z));}}
                }
            }}
        }
        let mut positions:Vec<_>=wanted.into_iter().collect();
        positions.sort_unstable();
        self.prepare(&positions)
    }
    pub(crate) fn column(&mut self, pos: ColumnPos) -> io::Result<Column> {
        // Complete every owner whose features can reach this column before
        // handing it to the immutable packet cache or accepting player edits.
        let owners:Vec<_>=(pos.0-2..=pos.0+1).flat_map(|x|(pos.1-2..=pos.1+1).map(move |z|(x,z))).filter(|p|!self.owners.contains(p)).collect();
        self.prepare_for(&[pos])?;
        for owner in owners{self.decorate_owner(owner)?;}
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
        let batch:Vec<_>=(-6..6).flat_map(|x|(-6..6).map(move |z|(x,z))).collect();
        genr.prepare_for(&batch)?;
        for x in -6..6 {for z in -6..6 {
            std::hint::black_box(genr.column((x,z))?);
        }}
        println!("144 cold columns: {:.3} ms/column",start.elapsed().as_secs_f64()*1000./144.);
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
        generator.journal.as_mut().unwrap().flush()?;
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
