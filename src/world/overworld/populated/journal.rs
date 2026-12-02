use super::*;

impl JournalWriter {
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        self.pending.extend(self.rx.try_iter().take(self.rx.len()));
        if self.pending.is_empty() {
            return self.save_index();
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
        {
            let mut out = BufWriter::new(tmp.as_file_mut());
            out.write_all(b"POP5")?;
            bincode::serialize_into(&mut out, &(self.pending.len() as u64))
                .map_err(io::Error::other)?;
            for rec in &self.pending {
                bincode::serialize_into(&mut out, rec.as_ref()).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.mines).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.holds).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.pyramid_chests).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.scattered).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.monument).map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.features_enabled)
                    .map_err(io::Error::other)?;
                bincode::serialize_into(&mut out, &rec.village).map_err(io::Error::other)?;
            }
            out.flush()?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(self.dir.join(format!("{:016x}.bin", self.saved)))
            .map_err(|e| e.error)?;
        self.saved += self.pending.len();
        for record in &self.pending {
            record.village.apply(&mut self.villages)?;
            self.dirty_villages |= !record.village.starts.is_empty();
            record.update_features(&self.provider, &mut self.features)?;
            record.mines.update(&mut self.mine_index)?;
            for raw in &record.holds {
                self.holds
                    .insert(fastnbt::from_bytes(raw).map_err(io::Error::other)?)?;
            }
            self.dirty_holds |= !record.holds.is_empty();
            self.dirty_index |= !record.mines.starts.is_empty();
        }
        self.pending.clear();
        self.save_index()
    }
    fn save_index(&mut self) -> io::Result<()> {
        if self.dirty_villages {
            self.villages.save(&self.world_dir)?;
            self.dirty_villages = false;
        }
        for (_, file, dirty) in &mut self.features {
            if *dirty {
                file.save(&self.world_dir)?;
                *dirty = false;
            }
        }
        if self.dirty_holds {
            self.holds.save(&self.world_dir)?;
            self.dirty_holds = false;
        }
        if self.dirty_index {
            self.mine_index.save(&self.world_dir)?;
            self.dirty_index = false;
        }
        Ok(())
    }
}

impl Population {
    #[cfg(test)]
    pub(crate) fn open(seed: i64, path: Option<&Path>) -> io::Result<Self> {
        Self::open_with_world(seed, path, path)
    }
    pub(crate) fn open_with_world(
        seed: i64,
        path: Option<&Path>,
        world: Option<&Path>,
    ) -> io::Result<Self> {
        let villages = match world {
            Some(root) => StructureFile::load(root, Family::Village)?,
            None => StructureFile::empty(Family::Village),
        };
        let mine_index = match world {
            Some(root) => StructureFile::load(root, Family::Mineshaft)?,
            None => StructureFile::empty(Family::Mineshaft),
        };
        let holds = match world {
            Some(root) => StructureFile::load(root, Family::Stronghold)?,
            None => StructureFile::empty(Family::Stronghold),
        };
        let provider = Arc::new(Overworld::new(seed));
        let (journal_tx, journal) = if let Some(dir) = path {
            std::fs::create_dir_all(dir)?;
            let lease = File::options()
                .create(true)
                .write(true)
                .truncate(false)
                .open(dir.join("owner.lock"))?;
            lease.try_lock().map_err(io::Error::other)?;
            let (tx, rx) = crossbeam_channel::unbounded();
            (
                Some(tx),
                Some(JournalWriter {
                    villages: villages.clone(),
                    dirty_villages: false,
                    provider: Overworld::new(seed),
                    features: [
                        (
                            Family::Temple,
                            StructureFile::load(world.unwrap_or(dir), Family::Temple)?,
                            false,
                        ),
                        (
                            Family::Monument,
                            StructureFile::load(world.unwrap_or(dir), Family::Monument)?,
                            false,
                        ),
                    ],
                    holds: holds.clone(),
                    dirty_holds: false,
                    mine_index: mine_index.clone(),
                    world_dir: world.unwrap_or(dir).to_owned(),
                    dirty_index: false,
                    dir: dir.to_owned(),
                    _lease: lease,
                    rx,
                    pending: Vec::new(),
                    saved: 0,
                }),
            )
        } else {
            (None, None)
        };

        let mut this = Self {
            villages,
            population_mobs: Default::default(),
            structure_mobs: BTreeMap::new(),
            monuments: match world {
                Some(root) => StructureFile::load(root, Family::Monument)?,
                None => StructureFile::empty(Family::Monument),
            },
            temples: match world {
                Some(root) => StructureFile::load(root, Family::Temple)?,
                None => StructureFile::empty(Family::Temple),
            },
            ring: provider.stronghold_starts(),
            holds,
            eye_targets: Default::default(),
            mine_index,
            carts: BTreeMap::new(),
            provider,
            journal_tx,
            journal,
            records: Vec::new(),
            raw: HashMap::new(),
            owners: HashSet::new(),
            history: HashMap::new(),
            generators: Default::default(),
            recency: Default::default(),
            clock: 0,
        };
        if let Some(dir) = path {
            let mut files = Vec::new();
            for entry in std::fs::read_dir(dir)? {
                let p = entry?.path();
                if p.extension().is_some_and(|e| e == "gz" || e == "bin") {
                    files.push(p);
                }
            }
            files.sort();
            for file in files {
                let seq = this.records.len();
                let mut reader = BufReader::new(File::open(&file)?);
                if file == dir.join(format!("{seq:016x}.gz")) {
                    this.remember(serde_json::from_reader(GzDecoder::new(reader))?)?;
                } else if file == dir.join(format!("{seq:016x}.bin")) {
                    use std::io::Read;
                    let mut magic = [0; 4];
                    reader.read_exact(&mut magic)?;
                    if &magic != b"POP1"
                        && &magic != b"POP2"
                        && &magic != b"POP3"
                        && &magic != b"POP4"
                        && &magic != b"POP5"
                    {
                        return Err(io::Error::other("invalid population journal header"));
                    }
                    let count: u64 =
                        bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                    if count == 0 {
                        return Err(io::Error::other("empty population journal batch"));
                    }
                    for _ in 0..count {
                        let mut record: Record =
                            bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                        if &magic != b"POP1" {
                            record.mines =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                        }
                        if matches!(&magic, b"POP3" | b"POP4" | b"POP5") {
                            record.holds =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                        }
                        if matches!(&magic, b"POP4" | b"POP5") {
                            record.pyramid_chests =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                            record.scattered =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                            record.monument =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                            record.features_enabled =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                        }
                        if &magic == b"POP5" {
                            record.village =
                                bincode::deserialize_from(&mut reader).map_err(io::Error::other)?;
                        }
                        this.remember(record)?;
                    }
                    if reader.read(&mut [0; 1])? != 0 {
                        return Err(io::Error::other("trailing population journal bytes"));
                    }
                } else {
                    return Err(io::Error::other("incomplete population journal"));
                }
            }
            if let Some(j) = &mut this.journal {
                for record in &this.records {
                    record.update_features(&this.provider, &mut j.features)?;
                }
                j.saved = this.records.len();
                j.villages = this.villages.clone();
                j.dirty_villages = this.records.iter().any(|r| !r.village.starts.is_empty());
                j.mine_index = this.mine_index.clone();
                j.holds = this.holds.clone();
                j.dirty_holds = this.records.iter().any(|r| !r.holds.is_empty());
                j.dirty_index = this.records.iter().any(|r| !r.mines.starts.is_empty());
            }
        }
        this.eye_targets = Arc::new(std::sync::RwLock::new(this.holds.reopened_eye_targets()?));
        Ok(this)
    }
    pub(super) fn remember(&mut self, rec: Record) -> io::Result<()> {
        if !self.owners.insert(rec.owner) {
            return Err(io::Error::other("duplicate population journal owner"));
        }
        if !rec.pyramid_chests.is_empty() {
            self.provider
                .discover_features(Family::Temple, rec.owner, &mut self.temples)?;
            self.temples.record_pyramid_chests(&rec.pyramid_chests)?;
        }
        rec.scattered.apply(&mut self.temples)?;
        rec.monument.apply(&mut self.monuments)?;
        for (positions, elder) in [
            (&rec.scattered.witches, false),
            (&rec.monument.elders, true),
        ] {
            for &pos in positions {
                self.structure_mobs
                    .entry(column(pos))
                    .or_default()
                    .insert(pos, structure_mob(self.provider.seed, pos, elder)?);
            }
        }
        rec.village.apply(&mut self.villages)?;
        for (pos, bytes) in &rec.village.mobs {
            self.population_mobs
                .entry(column(*pos))
                .or_default()
                .push(fastnbt::from_bytes(bytes).map_err(io::Error::other)?);
        }
        self.generators = rec.generators.clone();
        for raw in &rec.holds {
            let fields: HashMap<String, Value> =
                fastnbt::from_bytes(raw).map_err(io::Error::other)?;
            if let (Some(Value::Int(cx)),Some(Value::Int(cz)),Some(Value::List(children)))=(fields.get("ChunkX"),fields.get("ChunkZ"),fields.get("Children"))
                && self.holds.get(*cx,*cz).is_none()
                && let Some(bb)=children.iter().find_map(|piece|match piece{Value::Compound(piece) if matches!(piece.get("id"),Some(Value::String(id)) if id=="SHPR")=>match piece.get("BB"){Some(Value::IntArray(bb)) if bb.len()==6=>Some(bb),_=>None},_=>None})
            {self.eye_targets.write().map_err(|_|io::Error::other("eye target lock"))?.push(std::array::from_fn(|i|bb[i]+(bb[i+3]-bb[i]+1)/2));}
            self.holds.insert(fields)?;
        }
        rec.mines.update(&mut self.mine_index)?;
        for (pos, bytes) in &rec.mines.carts {
            self.carts
                .entry(column(*pos))
                .or_default()
                .insert(*pos, fastnbt::from_bytes(bytes).map_err(io::Error::other)?);
        }
        for (pos, _) in &rec.columns {
            self.history
                .entry(*pos)
                .or_default()
                .push(self.records.len());
        }
        self.records.push(Arc::new(rec));
        Ok(())
    }
}
