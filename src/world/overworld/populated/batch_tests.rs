use super::*;

#[path = "../../../../benches/overworld/population.rs"]
mod timings;

#[test]
#[ignore = "release performance measurement"]
fn cold_population_timing() -> io::Result<()> {
    let mut genr = Population::open(4862413858852300341, None)?;
    let batch: Vec<_> = (-6..6).flat_map(|x| (-6..6).map(move |z| (x, z))).collect();
    let start = std::time::Instant::now();
    let cols = genr.columns(&batch)?;
    let ms_per_column = start.elapsed().as_secs_f64() * 1000. / batch.len() as f64;
    println!("144 cold columns: {ms_per_column:.3} ms/column");
    // Outside the timer, compare every packed block state and light plane
    // with the previous implementation on exactly the measured footprint.
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    for col in cols {
        digest.update(col.biomes);
        for (sy, section) in col.sections {
            digest.update([sy]);
            for state in section.palette {
                digest.update(state.to_le_bytes());
            }
            digest.update(section.indices);
            if let Some(light) = section.light {
                for plane in *light {
                    digest.update(plane);
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "9b71c95a263204c4af5bb815a8aa847856d6460bcd37ba8a4f06b01ba7db23af"
    );
    assert!(
        ms_per_column < 1.2,
        "cold population took {ms_per_column:.3} ms/column"
    );
    Ok(())
}

#[test]
#[ignore = "release performance measurement"]
fn exploration_population_timing() -> io::Result<()> {
    use std::time::Instant;
    let mut population = Population::open(4862413858852300341, None)?;
    let start = Instant::now();
    std::hint::black_box(population.column((0, 0))?);
    let first = start.elapsed();
    let mut samples = Vec::new();
    for x in 1..=64 {
        let start = Instant::now();
        std::hint::black_box(population.column((x, 0))?);
        samples.push(start.elapsed());
    }
    samples.sort_unstable();
    println!(
        "single-column exploration, ms: cold {:.3}, adjacent p50 {:.3}, p95 {:.3}, p99 {:.3}",
        first.as_secs_f64() * 1000.,
        samples[31].as_secs_f64() * 1000.,
        samples[60].as_secs_f64() * 1000.,
        samples[63].as_secs_f64() * 1000.
    );
    Ok(())
}

#[test]
fn regional_primers_match_single_columns_at_tile_and_noise_boundaries() {
    for (seed, x, z) in [
        (12345, -8, -4),
        (-9581, 6126, -6132),
        (7, 1_874_987, -1_874_990),
    ] {
        let provider = Arc::new(Overworld::new(seed));
        let positions: Vec<_> = (x..x + 8)
            .flat_map(|cx| (z..z + 4).map(move |cz| (cx, cz)))
            .collect();
        let regional = Population::primer_builder(provider.clone(), &positions);
        for pos in [(x, z), (x + 3, z + 2), (x + 4, z + 1), (x + 7, z + 3)] {
            let raw = regional(pos);
            let (states, biomes) = provider.primer(pos.0, pos.1);
            assert!(raw.states == states, "seed {seed}, column {pos:?}");
            assert_eq!(raw.biomes, biomes);
        }
    }
}

#[test]
fn disjoint_population_windows_match_sequential_records() -> io::Result<()> {
    let owners = [(-5, 0), (4, 0), (5, 0)];
    let positions: Vec<_> = owners
        .iter()
        .copied()
        .flat_map(|(x, z)| {
            (x - 1..=x + 2).flat_map(move |cx| (z - 1..=z + 2).map(move |cz| (cx, cz)))
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut serial = Population::open(12345, None)?;
    let mut parallel = Population::open(12345, None)?;
    serial.prepare(&positions)?;
    parallel.prepare(&positions)?;
    for owner in owners {
        serial.decorate_owner(owner)?;
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(io::Error::other)?
        .install(|| parallel.decorate_batch(&owners))?;
    for p in positions {
        let expected = &serial.raw[&p];
        let actual = &parallel.raw[&p];
        assert!(expected.states == actual.states, "block states at {p:?}");
        assert_eq!(expected.heightmap, actual.heightmap);
        assert_eq!(expected.sky, actual.sky);
        assert_eq!(expected.tiles, actual.tiles);
        assert_eq!(expected.ticks, actual.ticks);
    }
    assert!(parallel.generators == serial.generators);
    Ok(())
}

#[test]
fn batched_population_preserves_order_dependent_ore_and_light() -> io::Result<()> {
    let positions: Vec<_> = (-2..=1)
        .flat_map(|x| (-2..=1).map(move |z| (x, z)))
        .collect();
    let mut reference = Population::open(4862413858852300341, None)?;
    let mut candidate = Population::open(4862413858852300341, None)?;
    for &pos in &positions {
        reference.populate_owner(pos)?;
    }
    let mut reordered = Population::open(4862413858852300341, None)?;
    for (px, pz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        for &(x, z) in &positions {
            if (x & 1, z & 1) == (px, pz) {
                reordered.populate_owner((x, z))?;
            }
        }
    }
    let ore = index([-24, 1, -5]);
    assert_ne!(
        reference.raw[&(-2, -1)].states[ore],
        reordered.raw[&(-2, -1)].states[ore]
    );
    candidate.columns(&[(0, 0)])?;
    // Grouping these owners by parity replaces this iron ore with stone.
    assert_eq!(
        candidate.raw[&(-2, -1)].states[index([-24, 1, -5])],
        15 << 4
    );
    for (pos, expected) in &reference.raw {
        let actual = &candidate.raw[pos];
        assert!(actual.states == expected.states, "block states at {pos:?}");
        assert_eq!(actual.heightmap, expected.heightmap);
        assert_eq!(actual.sky, expected.sky);
    }
    Ok(())
}

#[test]
fn batched_primers_match_individual_negative_columns() -> io::Result<()> {
    let mut population = Population::open(-9581, None)?;
    let positions = [(-2, -1), (-1, -1), (0, -1), (0, 0)];
    population.prepare(&positions)?;
    for pos in positions {
        let (states, biomes) = population.provider.primer(pos.0, pos.1);
        assert_eq!(population.raw[&pos].biomes, biomes);
        assert!(population.raw[&pos].states == states, "{pos:?}");
    }
    Ok(())
}

#[test]
fn winter_surface_crosses_chunks_and_observes_light() {
    let mut raw = HashMap::new();
    for x in -1..=2 {
        for z in -1..=2 {
            raw.insert(
                (x, z),
                Raw {
                    bright_sections: 0,
                    states: vec![0; 65536],
                    biomes: [12; 256],
                    tiles: Default::default(),
                    ticks: Default::default(),
                    last_used: 0,
                    heightmap: [0; 256],
                    solid_top: [0; 256],
                    sky: Box::new([[0; 15]; 256]),
                },
            );
        }
    }
    let mut w = Neighbors::new(&mut raw, (0, 0));
    for (x, z, id) in [
        (8, 8, 9),
        (15, 16, 2),
        (16, 16, 18),
        (22, 22, 2),
        (23, 22, 50),
        (7, 8, 2),
    ] {
        w.set_state([x, 64, z], id << 4);
    }
    w.surface_weather((0, 0));
    assert_eq!(w.state([8, 64, 8]), 79 << 4);
    assert_eq!(w.state([8, 65, 8]), 0);
    assert_eq!(w.state([15, 65, 16]), 78 << 4);
    assert_eq!(w.state([16, 65, 16]), 78 << 4);
    assert_eq!(w.state([22, 65, 22]), 0);
    assert_eq!(w.state([7, 65, 8]), 0);
}

#[test]
fn complete_village_reopens_without_spawning_twice() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let seed = 12345;
    let (cx, cz) = (-128, 118);
    let dir = root.path().join("journal");
    let mut p = Population::open_with_world(seed, Some(&dir), Some(root.path()))?;
    let start = p.provider.village_start_nbt(cx, cz).unwrap();
    let Value::IntArray(b) = &start["BB"] else {
        panic!("village bounds")
    };
    let mut owners = Vec::new();
    for x in (b[0] - 8) >> 4..=(b[3] - 8) >> 4 {
        for z in (b[2] - 8) >> 4..=(b[5] - 8) >> 4 {
            p.populate_owner((x, z))?;
            owners.push((x, z));
        }
    }
    p.journal.as_mut().unwrap().flush()?;
    assert!(owners.len() > 1);
    let villagers = |p: &Population| {
        p.population_mobs.values().flatten().filter(|v|matches!(v,Value::Compound(tag) if tag.get("id")==Some(&Value::String("Villager".into())))).count()
    };
    let count = villagers(&p);
    assert!(count > 0);
    let disk = StructureFile::load(root.path(), Family::Village)?;
    let saved = disk.get(cx, cz).unwrap().clone();
    assert_eq!(Some(&saved), p.villages.get(cx, cz));
    let Value::List(pieces) = &saved["Children"] else {
        panic!("village pieces")
    };
    for piece in pieces {
        let Value::Compound(tag) = piece else {
            panic!("compound")
        };
        if tag["id"] != Value::String("ViSR".into()) {
            assert_ne!(tag["HPos"], Value::Int(-1));
        }
    }
    drop(p);
    let mut p = Population::open_with_world(seed, Some(&dir), Some(root.path()))?;
    let records = p.records.len();
    for owner in owners {
        p.populate_owner(owner)?;
    }
    assert_eq!(records, p.records.len());
    assert_eq!(villagers(&p), count);
    assert_eq!(Some(&saved), p.villages.get(cx, cz));
    Ok(())
}

#[test]
fn cached_queries_follow_updates_and_column_limits() {
    let mut raw = HashMap::from([(
        (-1, -1),
        Raw {
            bright_sections: 0,
            states: vec![0; 65536],
            biomes: [1; 256],
            tiles: Default::default(),
            ticks: Default::default(),
            last_used: 0,
            heightmap: [0; 256],
            solid_top: [0; 256],
            sky: Box::new([[0; 15]; 256]),
        },
    )]);
    let mut w = Neighbors::new(&mut raw, (-1, -1));
    for (y, id) in [
        (0, 1),
        (255, 18),
        (254, 9),
        (248, 1),
        (254, 0),
        (255, 0),
        (248, 0),
        (0, 0),
    ] {
        w.set_state([-1, y, -1], id << 4);
        let ray = |y| w.state([-1, y, -1]) >> 4;
        let top = |f: fn(u16) -> bool| (0..256).rev().find(|&cy| f(ray(cy))).map_or(0, |cy| cy + 1);
        assert_eq!(w.height(-1, -1), top(|id| opacity(id) != 0));
        assert_eq!(w.top_solid_or_liquid(-1, -1), top(surface));
        let mut light = 15u8;
        for cy in (0..256).rev() {
            light = light.saturating_sub(opacity(ray(cy)));
            assert_eq!(w.skylight([-1, cy, -1]), light);
        }
    }
}

#[test]
fn replay_discards_stale_tile_and_tick_when_final_id_matches() -> io::Result<()> {
    let p = [0, 50, 0];
    let i = index(p);
    let mut population = Population::open(12345, None)?;
    population.ensure((0, 0))?;
    let col = population.raw.get_mut(&(0, 0)).unwrap();
    for id in [54, 8] {
        col.write(i, id << 4);
        if id == 54 {
            col.tiles.insert(i, Value::Compound(Default::default()));
        } else {
            col.ticks.insert(i, (id, 5));
        }
        Changes {
            blocks: vec![(i as u16, id << 4)],
            ..Default::default()
        }
        .apply(col)?;
        assert!(!col.tiles.contains_key(&i));
        assert!(!col.ticks.contains_key(&i));
    }
    Ok(())
}

#[test]
fn loaded_neighbors_and_dungeon_tiles_survive_restart() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut generator = Population::open(12345, Some(dir.path()))?;
    Arc::get_mut(&mut generator.provider).unwrap().structures = false;
    generator.populate_owner((-2, -3))?;
    // Start from the JSON+gzip layout of existing revision-3 worlds.
    let path = dir.path().join("0000000000000000.gz");
    let mut gz = flate2::write::GzEncoder::new(File::create(path)?, flate2::Compression::fast());
    serde_json::to_writer(&mut gz, generator.records[0].as_ref())?;
    gz.finish()?;
    drop(generator);
    let mut generator = Population::open(12345, Some(dir.path()))?;
    Arc::get_mut(&mut generator.provider).unwrap().structures = false;
    let mut tiles = Vec::new();
    for cx in -2..=-1 {
        for cz in -3..=-2 {
            generator.ensure((cx, cz))?;
            let c = &generator.raw[&(cx, cz)];
            tiles.extend(c.tiles.values().cloned());
        }
    }
    assert!(tiles.iter().any(
        |v| matches!(v,Value::Compound(t) if t.get("id")==Some(&Value::String("Chest".into())))
    ));
    let positions = [(-2, -3), (-2, -2), (-1, -3), (-1, -2)];
    let first = generator.columns(&positions)?;
    assert!(first.iter().any(|col| !col.nbt.is_empty()));
    let count = generator.owners.len();
    let batch = dir.path().join("0000000000000001.bin");
    assert!(!batch.exists());
    generator.journal.as_mut().unwrap().flush()?;
    assert!(batch.is_file());
    drop(generator);
    let mut reopened = Population::open(12345, Some(dir.path()))?;
    Arc::get_mut(&mut reopened.provider).unwrap().structures = false;
    let after = reopened.columns(&positions)?;
    assert_eq!(count, reopened.owners.len());
    for ((before, after), pos) in first.iter().zip(&after).zip(positions) {
        // The packet covers the section mask, block IDs and metadata,
        // both light planes and biomes. NBT compounds are unordered.
        assert!(
            before.packet(pos).body() == after.packet(pos).body(),
            "{pos:?}"
        );
        assert_eq!(before.nbt.is_empty(), after.nbt.is_empty());
        if !before.nbt.is_empty() {
            let decode = |b: &[u8]| fastnbt::from_bytes::<Value>(b).map_err(io::Error::other);
            assert_eq!(decode(&before.nbt)?, decode(&after.nbt)?, "{pos:?}");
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
