use super::super::lakes::LakeWorld;
use super::*;
use std::io::Read;

#[derive(Default)]
struct Stone(HashMap<[i32; 3], u16>);
impl LakeWorld for Stone {
    fn state(&self, pos: [i32; 3]) -> u16 {
        *self.0.get(&pos).unwrap_or(&16)
    }
    fn set_state(&mut self, pos: [i32; 3], state: u16) {
        self.0.insert(pos, state);
    }
    fn liquid(&self, pos: [i32; 3]) -> bool {
        matches!(self.state(pos) >> 4, 8..=11)
    }
    fn solid(&self, _: [i32; 3]) -> bool {
        unreachable!()
    }
    fn skylight(&self, _: [i32; 3]) -> u8 {
        unreachable!()
    }
    fn mycelium_surface(&self, _: [i32; 3]) -> bool {
        unreachable!()
    }
    fn can_freeze(&self, _: [i32; 3]) -> bool {
        unreachable!()
    }
}

impl crate::world::overworld::dungeons::DungeonWorld for Stone {
    fn full_block(&self, pos: [i32; 3]) -> bool {
        matches!(self.state(pos) >> 4, 1 | 5)
    }
    fn set_tile(&mut self, pos: [i32; 3], nbt: Value) {
        assert_eq!(self.state(pos), 52 << 4);
        let Value::Compound(tag) = nbt else { panic!() };
        assert_eq!(tag["EntityId"], Value::String("CaveSpider".into()));
    }
}

#[test]
fn mine_corridors_match_official_clipped_population() {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-2/mine-corridor.gz")[..])
        .read_to_end(&mut bytes)
        .unwrap();
    let mut input = &bytes[..];
    let integer = |input: &mut &[u8]| {
        let mut buf = [0; 4];
        input.read_exact(&mut buf).unwrap();
        i32::from_be_bytes(buf)
    };
    let mut cart_count = 0;
    for facing in 0..4 {
        for variant in 0..3 {
            let (width, length) = if facing % 2 == 0 { (3, 20) } else { (20, 3) };
            let bb = [-9, 32, 503, -10 + width, 34, 502 + length];
            let mut corridor = Corridor {
                bounds: bb,
                facing,
                sections: 4,
                rails: variant == 1,
                spiders: variant == 2,
                spawned: false,
            };
            let mut world = Stone::default();
            let mut carts = Vec::new();
            for cx in ((bb[0] - 8) >> 4)..=((bb[3] - 8) >> 4) {
                for cz in ((bb[2] - 8) >> 4)..=((bb[5] - 8) >> 4) {
                    let mut rng = JavaRandom::new(84 + i64::from(31 * cx + cz));
                    assert!(corridor.place(
                        &mut world,
                        [cx, cz],
                        &mut rng,
                        |CorridorFeature::Cart { pos, items }| {
                            carts.push(Value::Compound(HashMap::from([
                                ("Pos".into(), Value::IntArray(IntArray::new(pos.to_vec()))),
                                ("Items".into(), items),
                            ])));
                        }
                    ));
                    assert_eq!(
                        rng.bits(32) as i32,
                        integer(&mut input),
                        "rng {facing}/{variant} {cx},{cz}"
                    );
                }
            }
            for y in 31..=34 {
                for z in bb[2]..=bb[5] {
                    for x in bb[0]..=bb[3] {
                        let mut buf = [0; 2];
                        input.read_exact(&mut buf).unwrap();
                        assert_eq!(
                            world.state([x, y, z]),
                            u16::from_be_bytes(buf),
                            "{facing}/{variant} at {x},{y},{z}"
                        );
                    }
                }
            }
            let size = integer(&mut input) as usize;
            let (entities, rest) = input.split_at(size);
            input = rest;
            let fields: HashMap<String, Value> = fastnbt::from_bytes(entities).unwrap();
            cart_count += carts.len();
            assert_eq!(fields["Carts"], Value::List(carts));
            assert_eq!(corridor.spawned, variant == 2);
        }
    }
    assert!(input.is_empty());
    assert!(cart_count > 0);
}

#[test]
fn full_mine_matches_server_across_population_windows() {
    let mut reference = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-2/whole-mine.gz")[..])
        .read_to_end(&mut reference)
        .unwrap();
    let mut input = &reference[..];
    let mut start = start_nbt(12345, -31, -32).unwrap();
    let Value::IntArray(bb) = &start["BB"] else {
        panic!()
    };
    let bb: Bounds = bb[..].try_into().unwrap();
    let mut world = Stone::default();
    for cx in ((bb[0] - 8) >> 4)..=((bb[3] - 8) >> 4) {
        for cz in ((bb[2] - 8) >> 4)..=((bb[5] - 8) >> 4) {
            let mut rng = JavaRandom::new(12345 + i64::from(cx * 31 + cz));
            populate_start(&mut start, &mut world, [cx, cz], &mut rng, |_| {}).unwrap();
            let mut next = [0; 4];
            input.read_exact(&mut next).unwrap();
            assert_eq!(rng.bits(32), u32::from_be_bytes(next), "rng {cx},{cz}");
        }
    }
    for y in bb[1] - 1..=bb[4] {
        for z in bb[2]..=bb[5] {
            for x in bb[0]..=bb[3] {
                let mut expected = [0; 2];
                input.read_exact(&mut expected).unwrap();
                assert_eq!(
                    world.state([x, y, z]),
                    u16::from_be_bytes(expected),
                    "{x},{y},{z}"
                );
            }
        }
    }
    assert!(input.is_empty());
}

#[test]
fn mine_room_matches_server_after_clipped_passes() {
    let start = start_nbt(12345, -31, -32).unwrap();
    let Value::List(children) = &start["Children"] else {
        panic!()
    };
    let Value::Compound(room) = &children[0] else {
        panic!()
    };
    let bounds = |value: &Value| -> Bounds {
        let Value::IntArray(bb) = value else { panic!() };
        bb[..].try_into().unwrap()
    };
    let bb = bounds(&room["BB"]);
    let Value::List(doors) = &room["Entrances"] else {
        panic!()
    };
    let doors = doors.iter().map(bounds).collect::<Vec<_>>();
    let mut world = Stone::default();
    for cx in ((bb[0] - 8) >> 4)..=((bb[3] - 8) >> 4) {
        for cz in ((bb[2] - 8) >> 4)..=((bb[5] - 8) >> 4) {
            assert!(place_room(&mut world, bb, &doors, [cx, cz]));
        }
    }
    let mut actual = Vec::new();
    for y in bb[1] - 1..=bb[4] + 1 {
        for z in bb[2] - 1..=bb[5] + 1 {
            for x in bb[0] - 1..=bb[3] + 1 {
                actual.extend(world.state([x, y, z]).to_be_bytes());
            }
        }
    }
    let mut expected = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../../FONTS EXTRAS/vectors/T2.4b-2/mine-room.gz")[..])
        .read_to_end(&mut expected)
        .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn verified_mine_starts_have_bounded_nonoverlapping_children() {
    assert!(start_nbt(12345, 0, 0).is_none());
    let mut crosses_region = false;
    for (cx, cz) in [
        (-31, -32),
        (-24, 4),
        (-22, -4),
        (-11, 30),
        (22, -4),
        (28, 29),
    ] {
        let start = start_nbt(12345, cx, cz).unwrap();
        let Value::List(children) = &start["Children"] else {
            panic!("expected pieces")
        };
        let Value::IntArray(overall) = &start["BB"] else {
            panic!("expected bounds")
        };
        let mut seen = Vec::new();
        for child in children {
            let Value::Compound(fields) = child else {
                panic!("expected compound")
            };
            let Value::IntArray(bb) = &fields["BB"] else {
                panic!("expected bounds")
            };
            let bb: Bounds = bb[..].try_into().unwrap();
            assert!(
                (0..3)
                    .all(|axis| overall[axis] <= bb[axis] && bb[axis + 3] <= overall[axis + 3])
            );
            assert!(!seen.iter().any(|&old| intersects(old, bb)));
            seen.push(bb);
            crosses_region |= bb[0] >> 9 != bb[3] >> 9 || bb[2] >> 9 != bb[5] >> 9;
        }
        assert!(seen.len() > 1);
    }
    assert!(crosses_region);
}
