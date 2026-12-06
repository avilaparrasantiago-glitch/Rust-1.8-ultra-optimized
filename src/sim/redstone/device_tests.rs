use super::tests::world;
use super::*;
use crate::{
    net::packets::Stack,
    sim::entities::{EntityArena, EntityKind},
};

fn item(id: i16, count: u8) -> Option<Stack> {
    Some(Stack {
        id,
        count,
        damage: 0,
        tag: Default::default(),
    })
}

#[test]
fn dedicated_server_device_traces() {
    let mut c = Circuit::default();
    let mut w = world();
    let mut out = Vec::new();
    let mut entities = EntityArena::with_capacity(16);
    let mut furnaces = HashMap::new();
    let p = (0, 64, 0);
    for line in include_str!("../../../FONTS EXTRAS/vectors/T4.2/devices.txt").lines() {
        let mut parts = line.split_whitespace();
        let kind = parts.next().unwrap();
        let v: Vec<i32> = parts.map(|s| s.parse().unwrap()).collect();
        match kind {
            "Q" => {
                let q = at(p, (v[1], v[2], v[3])).unwrap();
                w.set(p, 33 << 4 | v[0] as u16).unwrap();
                w.set(q, 152 << 4).unwrap();
                assert_eq!(c.piston_power(&w, p, v[0] as usize), v[4] != 0, "{line}");
                w.set(q, 0).unwrap();
            }
            "P" => {
                w = world();
                c = Circuit::default();
                w.set(p, 33 << 4 | 5).unwrap();
                for x in 1..=v[0] {
                    w.set((x, 64, 0), if x == 1 && v[1] == 1 { 165 << 4 } else { 16 })
                        .unwrap();
                }
                if v[1] == 1 {
                    w.set((1, 64, 1), 16).unwrap();
                }
                c.piston(&mut w, p, 33 << 4 | 5, true, 0, &mut out);
                assert_eq!(w.block(p) & 8 != 0, v[2] != 0, "{line}");
                assert_eq!(c.moving.len(), (v[3] + v[2]) as usize, "{line}");
            }
            "S" => assert_eq!(
                i32::from(sensors::daylight_signal(
                    i64::from(v[3]),
                    v[2],
                    v[1] != 0,
                    v[0] == 178
                )),
                v[4],
                "{line}"
            ),
            "W" => {
                w = world();
                w.set(p, 55 << 4 | 13).unwrap();
                for (face, &dir) in OFFSETS.iter().enumerate().skip(2) {
                    if v[0] & (1 << (face - 2)) != 0 {
                        w.set(at(p, dir).unwrap(), 55 << 4).unwrap();
                    }
                }
                for face in 0..6 {
                    assert_eq!(
                        i32::from(c.emission(&w, p, face, false, true)),
                        v[face + 1],
                        "{line}"
                    );
                }
            }
            "O" => {
                c = Circuit::default();
                for (i, priority) in [0, -1, -3, -1, -2, 0].into_iter().enumerate() {
                    c.schedule((i as i32, 64, 0), 93, if i == 4 { 3 } else { 2 }, priority);
                }
                let actual: Vec<_> = std::iter::from_fn(|| c.events.pop())
                    .map(|e| e.0.pos.0)
                    .collect();
                assert_eq!(actual, v);
            }
            "T" => {
                let tick = v[0] as u64;
                let lever = (1, 63, 0);
                if tick == 0 {
                    w = world();
                    c = Circuit::default();
                    w.set(p, 76 << 4 | 5).unwrap();
                    w.set((0, 63, 0), 16).unwrap();
                }
                if tick <= 45 && tick.is_multiple_of(3) {
                    let before = w.block(lever);
                    let s = 69 << 4 | if tick.is_multiple_of(6) { 9 } else { 1 };
                    w.set(lever, s).unwrap();
                    c.edited(&w, lever, before, s);
                }
                c.step_profile(&mut w, tick, &mut out, true, |_| true);
                assert_eq!(w.block(p) >> 4, v[1] as u16, "{line}");
            }
            "H" => {
                let tick = v[0] as u64;
                let above = (0, 65, 0);
                let below = (0, 63, 0);
                if tick == 0 {
                    w = world();
                    c = Circuit::default();
                    for (q, id) in [(p, 154), (above, 23), (below, 23)] {
                        w.set(q, id << 4).unwrap();
                        c.changed(q);
                    }
                    let mut slots = vec![None; 9];
                    slots[0] = item(1, 5);
                    c.storage.insert(above, slots);
                }
                if tick == 10 || tick == 22 {
                    w.set(p, 154 << 4 | if tick == 10 { 8 } else { 0 }).unwrap();
                }
                c.step_profile(&mut w, tick, &mut out, true, |_| true);
                c.tick_devices(&mut w, tick, &mut furnaces, &mut entities, &mut out, |_| {
                    true
                });
                for (i, q) in [above, p, below].iter().enumerate() {
                    let count: i32 = c
                        .storage
                        .get(q)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|s| i32::from(s.count))
                        .sum();
                    assert_eq!(count, v[i + 1], "{line}");
                }
            }
            "D" => {
                let id = v[0] as u16;
                let tick = v[2] as u64;
                let rear = (0, 64, 1);
                if tick == 0 {
                    w = world();
                    c = Circuit::default();
                    entities = EntityArena::with_capacity(16);
                    w.set(p, id << 4 | 5).unwrap();
                    w.set(rear, 152 << 4).unwrap();
                    c.changed(p);
                    let mut slots = vec![None; 9];
                    slots[0] = item(v[1] as i16, 2);
                    c.storage.insert(p, slots);
                } else if tick == 1 {
                    w.set(rear, 0).unwrap();
                    c.changed(rear);
                }
                c.step_profile(&mut w, tick, &mut out, true, |_| true);
                c.tick_devices(&mut w, tick, &mut furnaces, &mut entities, &mut out, |_| {
                    true
                });
                assert_eq!(w.block(p) & 15, v[3] as u16, "{line}");
                assert_eq!(
                    c.storage[&p][0].as_ref().unwrap().count,
                    v[4] as u8,
                    "{line}"
                );
                assert_eq!(entities.iter().len(), v[5] as usize, "{line}");
                if let Some((_, e)) = entities.iter().next() {
                    let fuse = match e.kind {
                        EntityKind::PrimedTnt { fuse } => i32::from(fuse),
                        _ => -1,
                    };
                    assert_eq!(fuse, v[6], "{line}");
                }
            }
            _ => panic!("{line}"),
        }
    }
}

#[test]
fn machine_inventory_and_scheduled_pulse_resume_after_save() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    let p = (0, 64, 0);
    w.set(p, 93 << 4 | 12).unwrap();
    w.set((0, 64, 1), 152 << 4).unwrap();
    let hopper = (4, 64, 0);
    w.set(hopper, 154 << 4).unwrap();
    let mut slots = vec![None; 5];
    slots[0] = item(264, 3);
    c.storage.insert(hopper, slots);
    c.changed(p);
    c.step_profile(&mut w, 250, &mut out, true, |_| true);
    let data = serde_json::to_vec(&c.snapshot(250)).unwrap();
    let mut c = Circuit::load(&w, Some(serde_json::from_slice(&data).unwrap()), 42);
    assert_eq!(c.storage[&hopper][0], item(264, 3));
    for t in 251..259 {
        c.step_profile(&mut w, t, &mut out, true, |_| true);
        assert_eq!(w.block(p) >> 4, if t == 258 { 94 } else { 93 });
    }
}

#[test]
fn sticky_retraction_and_short_pulse_have_distinct_results() {
    for (id, cut, pulled) in [(33, 4, false), (29, 4, true), (29, 1, false)] {
        let mut w = world();
        let mut c = Circuit::default();
        let mut out = Vec::new();
        let base = (0, 8, 0);
        let head = (1, 8, 0);
        let source = (0, 8, 1);
        for (p, s) in [(base, id << 4 | 5), (head, 16), (source, 152 << 4)] {
            w.set(p, s).unwrap();
            c.changed(p);
        }
        for t in 0..=8 {
            if t == cut {
                w.set(source, 0).unwrap();
                c.changed(source);
            }
            c.step_profile(&mut w, t, &mut out, true, |_| true);
        }
        assert_eq!(w.block(base), id << 4 | 5);
        assert_eq!(w.block(head), if pulled { 16 } else { 0 });
        assert_eq!(w.block((2, 8, 0)), if pulled { 0 } else { 16 });
    }
}

#[test]
fn primed_tnt_expires_in_active_world_and_preserves_bedrock() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut entities = EntityArena::with_capacity(8);
    let mut out = Vec::new();
    let mut furnaces = HashMap::new();
    let p = (0, 4, 0);
    for (q, state) in [
        (p, 46 << 4),
        ((1, 4, 0), 152 << 4),
        ((0, 3, 0), 7 << 4),
        ((0, 4, 1), 20 << 4),
    ] {
        w.set(q, state).unwrap();
        c.changed(q);
    }
    c.step_profile(&mut w, 0, &mut out, true, |_| true);
    c.tick_devices(&mut w, 0, &mut furnaces, &mut entities, &mut out, |_| true);
    assert_eq!(w.block(p), 0);
    for t in 1..=81 {
        entities.tick();
        c.explosions(&mut w, &mut entities, &mut out, &mut [], |_| true);
        assert_eq!(entities.iter().len(), usize::from(t < 81));
    }
    assert_eq!(w.block((0, 4, 1)), 0);
    assert_eq!(w.block((0, 3, 0)), 7 << 4);
}
