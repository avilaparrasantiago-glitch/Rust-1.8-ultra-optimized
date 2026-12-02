use super::*;

impl Population {
    #[cfg(test)]
    pub(super) fn populate_owner(&mut self, pos: ColumnPos) -> io::Result<()> {
        if self.owners.contains(&pos) {
            return Ok(());
        }
        let positions: Vec<_> = (pos.0 - 1..=pos.0 + 2)
            .flat_map(|x| (pos.1 - 1..=pos.1 + 2).map(move |z| (x, z)))
            .collect();
        self.prepare(&positions)?;
        self.decorate_owner(pos).map(|_| ())
    }
    pub(super) fn decorate_owner(&mut self, pos: ColumnPos) -> io::Result<bool> {
        let discovered = self.discover(pos)?;
        let mut world = std::mem::take(&mut self.raw);
        let result = self.build_record(pos, &mut world, &self.monuments, &self.temples);
        self.raw = world;
        if result.is_err() {
            self.raw.clear();
            self.recency.clear();
        }
        let rec = result?;
        let changed = discovered || rec.changes_inputs(&self.generators);
        self.commit_record(rec)?;
        Ok(changed)
    }

    fn discover(&mut self, pos: ColumnPos) -> io::Result<bool> {
        let monument =
            self.provider
                .discover_features(Family::Monument, pos, &mut self.monuments)?;
        let temple = self
            .provider
            .discover_features(Family::Temple, pos, &mut self.temples)?;
        Ok(monument || temple)
    }

    fn build_record(
        &self,
        pos: ColumnPos,
        raw: &mut HashMap<ColumnPos, Raw>,
        monuments: &StructureFile,
        temples: &StructureFile,
    ) -> io::Result<Record> {
        let mut monument = Ok(MonumentChanges::default());
        let mut scattered = Ok(ScatteredChanges::default());
        let mut pyramid_chests = Vec::new();
        let mut world = Neighbors::new(raw, pos);
        let mut generators = self.generators.clone();
        let mut mines = Ok(MineDelta::default());
        let mut village = Ok(PopulationDelta::default());
        let mut holds = Ok(Vec::new());
        let mut random =
            self.provider
                .populate(&mut world, [pos.0, pos.1], &mut generators, |world, rng| {
                    if self.provider.structures {
                        mines = mines::place(&self.mine_index, self.provider.seed, pos, world, rng);
                        village =
                            populate_villages(&self.provider, &self.villages, pos, world, rng);
                        holds =
                            place_holds(&self.provider, &self.holds, self.ring, pos, world, rng);
                        pyramid_chests = self.provider.pyramid_chests(temples, pos, world, rng);
                        scattered = self.provider.scattered_pieces(temples, pos, world, rng);
                        monument = self.provider.monument_pieces(monuments, pos, world, rng);
                    }
                    village.as_ref().is_ok_and(|v| v.generated)
                });
        let mut village = village?;
        village.spawn_animals(&world, self.provider.seed, pos, &mut random)?;
        world.surface_weather(pos);
        if world.outside.get() {
            return Err(io::Error::other("population exceeded loaded neighbors"));
        }
        let mut columns = Vec::new();
        for (slot, blocks) in world.dirty.into_iter().enumerate() {
            if blocks.count == 0 {
                continue;
            }
            let pos = (
                world.origin.0 + (slot / 4) as i32,
                world.origin.1 + (slot % 4) as i32,
            );
            let c = world.columns[slot]
                .as_deref()
                .ok_or_else(|| io::Error::other("missing dirty column"))?;
            let mut changes = Changes { blocks: Vec::with_capacity(blocks.count), ..Default::default() };
            for i in blocks.offsets() {
                changes.blocks.push((i, c.states[usize::from(i)]));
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
            village,
            features_enabled: self.provider.structures,
            scattered: scattered?,
            monument: monument?,
            pyramid_chests,
            holds: holds?,
            mines: mines?,
            owner: pos,
            generators,
            columns,
        };
        Ok(rec)
    }

    fn commit_record(&mut self, record: Record) -> io::Result<()> {
        self.remember(record)?;
        if let Some(tx) = &self.journal_tx {
            let record = self
                .records
                .last()
                .ok_or_else(|| io::Error::other("missing population record"))?;
            tx.send(record.clone()).map_err(io::Error::other)?;
        }
        Ok(())
    }

    pub(super) fn decorate_batch(&mut self, owners: &[ColumnPos]) -> io::Result<()> {
        fn halo((x, z): ColumnPos) -> impl Iterator<Item = ColumnPos> {
            (x - 1..=x + 2).flat_map(move |cx| (z - 1..=z + 2).map(move |cz| (cx, cz)))
        }
        // An owner is ready when every earlier reader or writer of any of
        // its 16 columns has committed. Later disjoint owners may then run
        // ahead without changing what an earlier owner sees.
        let mut last = HashMap::new();
        let dependencies: Vec<_> = owners
            .iter()
            .enumerate()
            .map(|(i, &pos)| {
                halo(pos)
                    .map(|p| last.insert(p, i + 1).unwrap_or(0))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let width = rayon::current_num_threads().min(4);
        let mut staged = BTreeMap::<usize, (usize, io::Result<Record>)>::new();
        let mut revision = 0;
        for (i, &pos) in owners.iter().enumerate() {
            if !staged.contains_key(&i) && width > 1 {
                let ready: Vec<_> = (i..owners.len())
                    .filter(|j| dependencies[*j] <= i && !staged.contains_key(j))
                    .take(width)
                    .collect();
                if ready.len() > 1 {
                    let mut jobs = Vec::with_capacity(ready.len());
                    for j in ready {
                        let mut local = HashMap::with_capacity(16);
                        for p in halo(owners[j]) {
                            let col = self.raw.remove(&p).ok_or_else(|| {
                                io::Error::other("missing disjoint population column")
                            })?;
                            local.insert(p, col);
                        }
                        jobs.push((j, local));
                    }
                    let done: Vec<_> = jobs
                        .into_par_iter()
                        .map(|(j, mut local)| {
                            let owner = owners[j];
                            let rec = (|| {
                                let mut monuments = self.monuments.clone();
                                let mut temples = self.temples.clone();
                                self.provider.discover_features(
                                    Family::Monument,
                                    owner,
                                    &mut monuments,
                                )?;
                                self.provider.discover_features(
                                    Family::Temple,
                                    owner,
                                    &mut temples,
                                )?;
                                self.build_record(owner, &mut local, &monuments, &temples)
                            })();
                            (j, local, rec)
                        })
                        .collect();
                    for (j, local, rec) in done {
                        self.raw.extend(local);
                        staged.insert(j, (revision, rec));
                    }
                }
            }
            let changed = match staged.remove(&i) {
                Some((version, result)) if version == revision => {
                    let rec = result?;
                    let changed = self.discover(pos)? || rec.changes_inputs(&self.generators);
                    self.commit_record(rec)?;
                    changed
                }
                Some(_) => {
                    // Restore the authoritative primer and journal before retrying
                    // with updated structure indexes or biome-generator state.
                    let positions: Vec<_> = halo(pos).collect();
                    let build = Self::primer_builder(self.provider.clone(), &positions);
                    for p in positions {
                        let mut raw = build(p);
                        raw.last_used = self.raw[&p].last_used;
                        self.insert_raw(p, raw)?;
                    }
                    self.decorate_owner(pos)?
                }
                None => self.decorate_owner(pos)?,
            };
            revision += usize::from(changed);
        }
        Ok(())
    }
}
