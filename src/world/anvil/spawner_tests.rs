    use super::{export, import, parse, compound, Edits};
    use crate::world::arena::Template;
    use fastnbt::Value;
    use std::{collections::BTreeMap, io};
    #[test]
    fn nether_chests_and_population_reopen_in_both_quadrants() -> io::Result<()> {
        use crate::world::{Dimension, DimensionTerrain, nether::fortress};
        let seed = 12345;
        let provider = DimensionTerrain::new(seed, Dimension::Nether);
        let mut columns = BTreeMap::new();
        for [x, y, z] in [[-67, 60, -489], [516, 53, 274]] {
            let pos = (x >> 4, z >> 4);
            let col = provider.column(pos.0, pos.1);
            let area = fortress::FortressSpawnArea::for_column(seed, pos.0, pos.1);
            assert_eq!(
                area.monsters_at([x, y, z], 0)
                    .iter()
                    .map(|e| (e.entity, e.weight, e.min_group, e.max_group))
                    .collect::<Vec<_>>(),
                [
                    ("Blaze", 10, 2, 3),
                    ("PigZombie", 5, 4, 4),
                    ("Skeleton", 10, 4, 4),
                    ("LavaSlime", 3, 4, 4)
                ]
            );
            assert!(area.monsters_at([x, 255, z], 112 << 4).is_empty());
            let section = &col.sections[&((y >> 4) as u8)];
            assert!(matches!(
                section.state(((y & 15) * 256 + (z & 15) * 16 + (x & 15)) as usize),
                866 | 867
            ));
            columns.insert(pos, col);
        }
        let base = Template {
            spawn_hint: None,
            columns,
        };
        let dir = tempfile::tempdir()?;
        export(dir.path(), &base, &Edits::new())?;
        let loaded = import(dir.path())?;
        for (pos, col) in base.columns {
            let reopened = &loaded.columns[&pos];
            let original = parse(&col.nbt)?;
            let actual = parse(&reopened.nbt)?;
            assert_eq!(original, actual);
            let level = compound(&compound(&actual)?["Level"])?;
            let Value::List(tiles) = &level["TileEntities"] else {
                panic!("missing tiles")
            };
            let chest = tiles
                .iter()
                .filter_map(|v| compound(v).ok())
                .find(|t| t["id"] == Value::String("Chest".into()))
                .unwrap();
            let Value::List(items) = &chest["Items"] else {
                panic!("missing inventory")
            };
            let expected = if pos == (-5, -31) {
                [(10, "saddle", 1), (14, "gold_ingot", 2)]
            } else {
                [(4, "nether_wart", 7), (22, "iron_horse_armor", 1)]
            };
            assert_eq!(items.len(), expected.len());
            for (item, (slot, id, count)) in items.iter().zip(expected) {
                let fields = compound(item)?;
                assert_eq!(fields["Slot"], Value::Byte(slot));
                assert_eq!(fields["id"], Value::String(format!("minecraft:{id}")));
                assert_eq!(fields["Count"], Value::Byte(count));
                assert_eq!(fields["Damage"], Value::Short(0));
            }
            let mut quartz = 0;
            for (sy, section) in col.sections {
                for i in 0..4096 {
                    let state = section.state(i);
                    assert_eq!(state, reopened.sections[&sy].state(i));
                    quartz += usize::from(state == 153 << 4);
                }
            }
            assert!(quartz > 0);
        }
        Ok(())
    }
    #[test]
    fn nether_decorations_and_fluid_ticks_reopen() -> io::Result<()> {
        use crate::world::{Dimension, DimensionTerrain};
        let provider = DimensionTerrain::new(12345, Dimension::Nether);
        for sign in [-1, 1] {
            let mut found = std::collections::BTreeSet::new();
            let mut columns = BTreeMap::new();
            let sample = if sign < 0 {
                [1, 2, 4, 5, 8]
            } else {
                [1, 2, 3, 4, 7]
            };
            for z in sample {
                let pos = (sign, z * sign);
                let col = provider.column(pos.0, pos.1);

                for section in col.sections.values() {
                    for &state in &section.palette {
                        if matches!(state >> 4, 39 | 40 | 51 | 89 | 153) {
                            found.insert(state >> 4);
                        }
                    }
                }
                if !col.nbt.is_empty()
                    && compound(&compound(&parse(&col.nbt)?)?["Level"])?.contains_key("TileTicks")
                {
                    found.insert(10);
                }
                columns.insert(pos, col);
            }
            assert_eq!(found.len(), 6);
            let base = Template {
                spawn_hint: None,
                columns,
            };
            let dir = tempfile::tempdir()?;
            export(dir.path(), &base, &Edits::new())?;
            let reopened = import(dir.path())?;
            for (pos, col) in base.columns {
                let loaded = &reopened.columns[&pos];
                for (sy, section) in col.sections {
                    for i in 0..4096 {
                        assert_eq!(section.state(i), loaded.sections[&sy].state(i));
                    }
                }
                let nbt = parse(&loaded.nbt)?;
                let level = compound(&compound(&nbt)?["Level"])?;
                if !col.nbt.is_empty() {
                    let original = parse(&col.nbt)?;
                    assert_eq!(
                        compound(&compound(&original)?["Level"])?.get("TileTicks"),
                        level.get("TileTicks")
                    );
                }
                if let Some(Value::List(ticks)) = level.get("TileTicks") {
                    assert!(!ticks.is_empty());
                    for tick in ticks {
                        let tag = compound(tick)?;
                        let (Value::Int(x), Value::Int(y), Value::Int(z)) =
                            (&tag["x"], &tag["y"], &tag["z"])
                        else {
                            panic!("missing tick position")
                        };
                        assert_eq!((*x >> 4, *z >> 4), pos);
                        assert_eq!(tag["i"], Value::String("minecraft:flowing_lava".into()));
                        assert_eq!(tag["t"], Value::Int(10));
                        assert_eq!(tag["p"], Value::Int(0));
                        let state = loaded.sections[&((y >> 4) as u8)]
                            .state(((y & 15) * 256 + (z & 15) * 16 + (x & 15)) as usize);
                        assert!(matches!(state, 161 | 168));
                    }
                }
            }
        }
        Ok(())
    }
    #[test]
    fn fortress_spawner_survives_region_and_arena_roundtrip() -> io::Result<()> {
        let provider =
            crate::world::DimensionTerrain::new(12345, crate::world::Dimension::Nether);
        let pos = (365 >> 4, -898 >> 4);
        let base = Template {
            spawn_hint: None,
            columns: BTreeMap::from([(pos, provider.column(pos.0, pos.1))]),
        };
        let dir = tempfile::tempdir()?;
        export(dir.path(), &base, &Edits::new())?;
        let region = import(dir.path())?;
        let file = dir.path().join("test.car");
        region.save(&file)?;
        let arena = Template::load(&file)?;
        for source in [&base, &region, &arena] {
            let tiles = &source.columns[&pos].spawners;
            assert_eq!(tiles.len(), 1);
            assert_eq!(tiles[0].pos, (365, 58, -898));
            let tag = parse(&tiles[0].data)?;
            let fields = compound(&tag)?;
            assert_eq!(fields["EntityId"], Value::String("Blaze".into()));
            assert_eq!(fields["SpawnRange"], Value::Short(4));
            assert_eq!(fields["Delay"], Value::Short(20));
        }
        let edits = Edits::from([(pos, BTreeMap::from([((365, 58, -898), 0)]))]);
        export(dir.path(), &region, &edits)?;
        assert!(import(dir.path())?.columns[&pos].spawners.is_empty());
        Ok(())
    }
