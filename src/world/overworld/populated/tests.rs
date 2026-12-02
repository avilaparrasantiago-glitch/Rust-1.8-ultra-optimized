use super::*;
#[test]
fn generated_structure_mobs_survive_anvil_reopening() -> io::Result<()> {
    for (start, family, mob, count) in [
        ((146, -509), Family::Temple, "Witch", 1),
        ((-249, -508), Family::Monument, "Guardian", 3),
    ] {
        let root = tempfile::tempdir()?;
        let log = root.path().join("population");
        let mut expected = BTreeMap::new();
        for pass in 0..2 {
            let mut p = Population::open_with_world(12345, Some(&log), Some(root.path()))?;
            let mut data = StructureFile::load(root.path(), family)?;
            p.provider.discover_features(family, start, &mut data)?;
            let Some(Value::IntArray(b)) = data.get(start.0, start.1).and_then(|s| s.get("BB"))
            else {
                panic!("missing start")
            };
            for x in ((b[0] - 8) >> 4)..=((b[3] - 8) >> 4) {
                for z in ((b[2] - 8) >> 4)..=((b[5] - 8) >> 4) {
                    p.populate_owner((x, z))?;
                }
            }
            p.journal.as_mut().unwrap().flush()?;
            let columns: Vec<_> = p.structure_mobs.keys().copied().collect();
            let mut found = BTreeMap::new();
            for col in columns {
                p.ensure(col)?;
                let packed = p.pack_column(col)?;
                let nbt: HashMap<String, Value> =
                    fastnbt::from_bytes(&packed.nbt).map_err(io::Error::other)?;
                let Value::Compound(level) = &nbt["Level"] else {
                    panic!()
                };
                let Value::List(entities) = &level["Entities"] else {
                    panic!()
                };
                for e in entities {
                    let Value::Compound(tag) = e else { panic!() };
                    if tag.get("id") != Some(&Value::String(mob.into())) {
                        continue;
                    }
                    let Value::Long(uuid) = tag["UUIDLeast"] else {
                        panic!()
                    };
                    assert_eq!(tag.get("Elder") == Some(&Value::Byte(1)), mob == "Guardian");
                    assert!(found.insert(uuid, e.clone()).is_none());
                }
            }
            assert_eq!(found.len(), count);
            if pass == 0 {
                expected = found;
            } else {
                assert_eq!(found, expected);
            }
        }
    }
    Ok(())
}
#[test]
fn pyramid_chests_and_trap_survive_reopening() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let journal = root.path().join("population");
    let pos = (-191, -493);
    let mut expected: HashMap<String, Value> = fastnbt::from_reader(GzDecoder::new(
        &include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-3/desert-loot.nbt.gz")[..],
    ))
    .map_err(io::Error::other)?;
    expected.remove("Next");
    for _ in 0..2 {
        let mut population =
            Population::open_with_world(12345, Some(&journal), Some(root.path()))?;
        population.populate_owner(pos)?;
        population.ensure(pos)?;
        let col = &population.raw[&pos];
        for z in 9..=11 {
            for x in 9..=11 {
                assert_eq!(col.states[index([x, 51, z])], 46 << 4);
            }
        }
        assert_eq!(col.states[index([10, 53, 10])], 70 << 4);
        for (key, nbt) in &expected {
            let Value::Compound(tag) = nbt else {
                panic!("invalid reference chest")
            };
            let xyz = ["x", "y", "z"].map(|axis| match tag[axis] {
                Value::Int(v) => v,
                _ => panic!("invalid reference position"),
            });
            assert_eq!(col.tiles.get(&index(xyz)), Some(nbt), "{key}");
        }
        population.journal.as_mut().unwrap().flush()?;
        let saved = StructureFile::load(root.path(), Family::Temple)?;
        let Some(Value::List(children)) = saved
            .get(pos.0, pos.1)
            .and_then(|start| start.get("Children"))
        else {
            panic!("missing pyramid")
        };
        let Value::Compound(piece) = &children[0] else {
            panic!("missing piece")
        };
        for flag in 0..4 {
            assert_eq!(piece[&format!("hasPlacedChest{flag}")], Value::Byte(1));
        }
    }
    Ok(())
}

#[test]
fn underground_population_on_official_carved_neighbors() -> io::Result<()> {
    use std::io::Read;
    for (hold, cx, cz, compressed) in [
        (
            true,
            -44,
            59,
            &include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-2/stronghold/terrain.gz")[..],
        ),
        (
            false,
            -31,
            -32,
            &include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-2/mineshaft/terrain.gz")[..],
        ),
    ] {
        let mut population = Population::open(12345, None)?;
        let mut start = if hold {
            population.provider.stronghold_start_nbt(cx, cz)
        } else {
            super::super::mineshaft::start_nbt(12345, cx, cz)
        }
        .unwrap();
        let Value::IntArray(bb) = &start["BB"] else {
            panic!()
        };
        let bb: [i32; 6] = bb[..].try_into().unwrap();
        let mut bytes = Vec::new();
        GzDecoder::new(compressed).read_to_end(&mut bytes)?;
        let mut input = &bytes[..];
        let first = [(bb[0] - 8) >> 4, (bb[2] - 8) >> 4];
        let last = [(bb[3] - 8) >> 4, (bb[5] - 8) >> 4];
        let cols = (first[0] - 1..=last[0] + 2)
            .flat_map(|x| (first[1] - 1..=last[1] + 2).map(move |z| (x, z)))
            .collect::<Vec<_>>();
        population.prepare(&cols)?;
        for x in first[0]..=last[0] {
            for z in first[1]..=last[1] {
                let mut world = Neighbors::new(&mut population.raw, (x, z));
                let mut rng = JavaRandom::new(super::super::population_seed(12345, x, z));
                if hold {
                    super::super::stronghold::populate_start(
                        &mut start,
                        &mut world,
                        [x, z],
                        &mut rng,
                    )?;
                } else {
                    super::super::mineshaft::populate_start(
                        &mut start,
                        &mut world,
                        [x, z],
                        &mut rng,
                        |_| {},
                    )?;
                }
                assert!(!world.outside.get());
                let mut next = [0; 4];
                input.read_exact(&mut next)?;
                assert_eq!(
                    rng.bits(32),
                    u32::from_be_bytes(next),
                    "rng hold={hold} {x},{z}"
                );
            }
        }
        for y in bb[1] - 1..=bb[4] {
            for z in bb[2]..=bb[5] {
                for x in bb[0]..=bb[3] {
                    let p = [x, y, z];
                    let mut block = [0; 2];
                    input.read_exact(&mut block)?;
                    assert_eq!(
                        population.raw[&column(p)].states[index(p)],
                        u16::from_be_bytes(block),
                        "hold={hold} {x},{y},{z}"
                    );
                }
            }
        }
        if hold {
            let expected: HashMap<String, Value> =
                fastnbt::from_bytes(input).map_err(io::Error::other)?;
            let mut actual = HashMap::new();
            for (&(x, z), col) in &population.raw {
                for (&i, tag) in &col.tiles {
                    actual.insert(
                        format!(
                            "{},{},{}",
                            x * 16 + (i & 15) as i32,
                            i >> 8,
                            z * 16 + ((i >> 4) & 15) as i32
                        ),
                        tag.clone(),
                    );
                }
            }
            assert_eq!(actual, expected);
        } else {
            assert!(input.is_empty());
        }
    }
    Ok(())
}
#[test]
fn explored_stronghold_reopens_with_library_portal_and_eye() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("population");
    let mut population = Population::open_with_world(12345, Some(&path), Some(root))?;
    let start = population.provider.stronghold_start_nbt(-44, 59).unwrap();
    let Value::List(children) = &start["Children"] else {
        panic!()
    };
    let mut owners = BTreeSet::new();
    for child in children {
        let Value::Compound(fields) = child else {
            panic!()
        };
        let Value::String(id) = &fields["id"] else {
            panic!()
        };
        if id != "SHLi" && id != "SHPR" {
            continue;
        }
        let Value::IntArray(bb) = &fields["BB"] else {
            panic!()
        };
        for x in ((bb[0] - 8) >> 4)..=((bb[3] - 8) >> 4) {
            for z in ((bb[2] - 8) >> 4)..=((bb[5] - 8) >> 4) {
                owners.insert((x, z));
            }
        }
    }
    for &owner in &owners {
        population.populate_owner(owner)?;
    }
    assert_eq!(*population.eye_targets.read().unwrap(), [[-734, 44, 965]]);
    let mut expected = BTreeMap::new();
    for (&pos, col) in &population.raw {
        if !col.tiles.is_empty() {
            expected.insert(pos, col.tiles.clone());
        }
    }
    let tags: Vec<_> = expected.values().flat_map(|tiles| tiles.values()).collect();
    assert!(tags.iter().any(|tag|matches!(tag,Value::Compound(v) if matches!(v.get("EntityId"),Some(Value::String(id)) if id=="Silverfish"))));
    assert!(tags.iter().any(|tag|matches!(tag,Value::Compound(v) if matches!(v.get("Items"),Some(Value::List(items)) if !items.is_empty()))));
    population.journal.as_mut().unwrap().flush()?;
    assert!(root.join("data/Stronghold.dat").is_file());
    drop(population);
    let mut reopened = Population::open_with_world(12345, Some(&path), Some(root))?;
    assert_eq!(*reopened.eye_targets.read().unwrap(), [[-700, 43, 948]]);
    for owner in owners {
        reopened.populate_owner(owner)?;
    }
    let mut columns = BTreeMap::new();
    for (&pos, tiles) in &expected {
        reopened.ensure(pos)?;
        assert_eq!(&reopened.raw[&pos].tiles, tiles);
        columns.insert(pos, reopened.pack_column(pos)?);
    }
    let region = root.join("region");
    crate::world::anvil::export(
        &region,
        &crate::world::arena::Template {
            spawn_hint: None,
            columns,
        },
        &Default::default(),
    )?;
    let restored = crate::world::anvil::import(&region)?;
    for (pos, tiles) in expected {
        let nbt: HashMap<String, Value> =
            fastnbt::from_bytes(&restored.columns[&pos].nbt).map_err(io::Error::other)?;
        let Value::Compound(level) = &nbt["Level"] else {
            panic!()
        };
        assert_eq!(
            level["TileEntities"],
            Value::List(tiles.into_values().collect())
        );
    }
    Ok(())
}
#[test]
fn mined_corridors_reopen_with_the_same_cart_and_spawner() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let path = root.join("population");
    let mut population = Population::open_with_world(12345, Some(&path), Some(root))?;
    let mut spider = None;
    let mut found_cart = None;
    for (sx, sz) in [
        (-31, -32),
        (-24, 4),
        (-22, -4),
        (-11, 30),
        (22, -4),
        (28, 29),
    ] {
        let start = crate::world::overworld::mineshaft::start_nbt(12345, sx, sz).unwrap();
        let Value::IntArray(bb) = &start["BB"] else {
            panic!()
        };
        for cx in ((bb[0] - 8) >> 4)..=((bb[3] - 8) >> 4) {
            for cz in ((bb[2] - 8) >> 4)..=((bb[5] - 8) >> 4) {
                population.populate_owner((cx, cz))?;
                for (chunk, raw) in &population.raw {
                    for (offset, tag) in &raw.tiles {
                        if let Value::Compound(fields) = tag
                            && matches!(fields.get("EntityId"),Some(Value::String(id)) if id=="CaveSpider")
                        {
                            spider = Some((*chunk, *offset, tag.clone()));
                        }
                    }
                }
                if let Some((chunk, carts)) = population.carts.first_key_value() {
                    found_cart = Some((*chunk, carts.clone()));
                }
                if spider.is_some() && found_cart.is_some() {
                    break;
                }
            }
            if spider.is_some() && found_cart.is_some() {
                break;
            }
        }
        if spider.is_some() && found_cart.is_some() {
            break;
        }
    }
    let (cart_pos, expected_carts) = found_cart.expect("actual generated minecart");
    let (spider_pos, offset, expected_spider) = spider.expect("actual generated spawner");
    population.journal.as_mut().unwrap().flush()?;
    assert!(root.join("data/Mineshaft.dat").is_file());
    let owners = population.owners.len();
    let original_owners: Vec<_> = population.owners.iter().copied().collect();
    drop(population);
    let mut reopened = Population::open_with_world(12345, Some(&path), Some(root))?;
    for owner in original_owners {
        reopened.populate_owner(owner)?;
    }
    reopened.ensure(cart_pos)?;
    reopened.ensure(spider_pos)?;
    assert_eq!(reopened.owners.len(), owners);
    assert_eq!(reopened.raw[&spider_pos].tiles[&offset], expected_spider);
    assert_eq!(reopened.carts[&cart_pos], expected_carts);
    let col = reopened.pack_column(cart_pos)?;
    let nbt: HashMap<String, Value> =
        fastnbt::from_bytes(&col.nbt).map_err(io::Error::other)?;
    let Value::Compound(level) = &nbt["Level"] else {
        panic!()
    };
    assert_eq!(
        level["Entities"],
        Value::List(expected_carts.into_values().collect())
    );
    let mut columns = BTreeMap::from([(cart_pos, col)]);
    columns.insert(spider_pos, reopened.pack_column(spider_pos)?);
    let mut region = crate::world::arena::Template {
        spawn_hint: None,
        columns,
    };
    let region_dir = root.join("region");
    for _ in 0..2 {
        crate::world::anvil::export(&region_dir, &region, &crate::world::anvil::Edits::new())?;
        region = crate::world::anvil::import(&region_dir)?;
        let cart: HashMap<String, Value> =
            fastnbt::from_bytes(&region.columns[&cart_pos].nbt).map_err(io::Error::other)?;
        assert_eq!(cart["Level"], nbt["Level"]);
        let spider: HashMap<String, Value> =
            fastnbt::from_bytes(&region.columns[&spider_pos].nbt).map_err(io::Error::other)?;
        let Value::Compound(spider) = &spider["Level"] else {
            panic!()
        };
        let Value::List(tiles) = &spider["TileEntities"] else {
            panic!()
        };
        assert_eq!(
            tiles.iter().filter(|tag| **tag == expected_spider).count(),
            1
        );
    }
    Ok(())
}
