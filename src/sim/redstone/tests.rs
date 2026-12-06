use super::*;
use crate::world::arena::Template;
use std::sync::Arc;

pub(super) fn world() -> World {
    World::new("circuits".into(), Arc::new(Template::flat(1)))
}

#[test]
fn strong_power_crosses_one_conductor_and_lamp_waits_four_ticks() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    let lever = (2, 8, 0);
    let lamp = (0, 8, 0);
    for (p, s) in [(lever, 69 << 4 | 9), ((1, 8, 0), 16), (lamp, 123 << 4)] {
        w.set(p, s).unwrap();
        c.changed(p);
    }
    c.step_profile(&mut w, 0, &mut out, true, |_| true);
    assert_eq!(w.block(lamp), 124 << 4);
    w.set(lever, 69 << 4 | 1).unwrap();
    c.edited(&w, lever, 69 << 4 | 9, 69 << 4 | 1);
    for t in 1..=5 {
        c.step_profile(&mut w, t, &mut out, true, |_| true);
        assert_eq!(
            w.block(lamp),
            (if t < 5 { 124 } else { 123 }) << 4,
            "tick {t}"
        );
    }
}

const VECTORS: &str = include_str!("../../../FONTS EXTRAS/vectors/T4.2/components.txt");

#[test]
fn dedicated_server_component_vectors() {
    let mut w = world();
    let mut c = Circuit::default();
    let p = (0, 8, 0);
    for line in VECTORS.lines() {
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        let v: Vec<u32> = fields.map(|s| s.parse().unwrap()).collect();
        let a = v[0] as u16;
        match kind {
            "B" => assert_eq!(
                (
                    registry::conductor(a),
                    registry::pushable(a),
                    registry::pushable(a) || registry::breakable(a)
                ),
                (v[1] != 0, v[2] != 0, v[3] != 0),
                "{line}"
            ),
            "P" => {
                let state = a << 4 | v[1] as u16;
                w.set(p, state).unwrap();
                for face in 0..6 {
                    for strong in [false, true] {
                        assert_eq!(
                            u32::from(c.emission(&w, p, face, strong, true)),
                            v[2 + 2 * face + usize::from(strong)],
                            "{line} face {face}"
                        );
                    }
                }
            }
            "D" => {
                c = Circuit::default();
                let state = 93 << 4 | a;
                w.set(p, state).unwrap();
                let rear = at(p, OFFSETS[FRONT[(a & 3) as usize] ^ 1]).unwrap();
                w.set(rear, 152 << 4).unwrap();
                c.update(&mut w, p, 10, &mut Vec::new());
                assert_eq!(c.events.peek().unwrap().0.tick, 10 + u64::from(v[1]));
                w.set(rear, 0).unwrap();
            }
            "C" => {
                let state = 149 << 4 | a;
                w.set(p, state).unwrap();
                w.set((0, 8, 1), 55 << 4 | v[1] as u16).unwrap();
                w.set((1, 8, 0), 55 << 4 | v[2] as u16).unwrap();
                c.fire(&mut w, p, 0, &mut Vec::new());
                assert_eq!(c.analog.get(&p), Some(&(v[3] as u16)), "{line}");
                assert_eq!(w.block(p) & 8 != 0, v[4] != 0, "{line}");
            }
            "R" => assert_eq!(blast::RESISTANCE[a as usize].to_bits(), v[1]),
            _ => panic!("unknown vector {line}"),
        }
    }
}

#[test]
fn piston_quasi_connectivity_slime_and_push_limit() {
    for (count, slime, extends) in [
        (12, false, true),
        (13, false, false),
        (11, true, true),
        (12, true, false),
    ] {
        let mut w = world();
        let mut c = Circuit::default();
        let mut out = Vec::new();
        let base = (0, 8, 0);
        w.set(base, 33 << 4 | 5).unwrap();
        w.set((0, 10, 0), 152 << 4).unwrap();
        for x in 1..=count {
            w.set((x, 8, 0), if x == 1 && slime { 165 << 4 } else { 16 })
                .unwrap();
        }
        if slime {
            w.set((1, 8, 1), 16).unwrap();
        }
        c.changed(base);
        for tick in 0..=3 {
            c.step_profile(&mut w, tick, &mut out, true, |_| true);
        }
        assert_eq!(w.block(base) & 8 != 0, extends);
        assert_eq!(w.block((count + 1, 8, 0)), if extends { 16 } else { 0 });
        if slime {
            assert_eq!(w.block((2, 8, 1)), if extends { 16 } else { 0 });
        }
    }
}

#[test]
fn repeater_keeps_short_pulse_and_respects_side_lock() {
    let p = (0, 8, 0);
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    w.set(p, 93 << 4 | 12).unwrap();
    w.set((0, 8, 1), 152 << 4).unwrap();
    c.changed(p);
    for t in 0..=17 {
        if t == 1 {
            w.set((0, 8, 1), 0).unwrap();
            c.changed(p);
        }
        c.step_profile(&mut w, t, &mut out, true, |_| true);
        assert_eq!(
            w.block(p) >> 4,
            if (8..16).contains(&t) { 94 } else { 93 },
            "tick {t}"
        );
    }
    w.set((0, 8, 1), 152 << 4).unwrap();
    w.set((1, 8, 0), 94 << 4 | 3).unwrap();
    w.set((2, 8, 0), 152 << 4).unwrap();
    c.changed(p);
    for t in 18..=30 {
        c.step_profile(&mut w, t, &mut out, true, |_| true);
    }
    assert_eq!(w.block(p) >> 4, 93);
}

#[test]
fn torch_burns_out_on_eighth_shutdown_and_retries_after_160_ticks() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    let torch = (0, 9, 0);
    let lever = (1, 8, 0);
    w.set(torch, 76 << 4 | 5).unwrap();
    w.set((0, 8, 0), 16).unwrap();
    for t in 0..=204 {
        if t <= 45 && t % 3 == 0 {
            let before = w.block(lever);
            let next = 69 << 4 | if t % 6 == 0 { 9 } else { 1 };
            w.set(lever, next).unwrap();
            c.edited(&w, lever, before, next);
        }
        c.step_profile(&mut w, t, &mut out, true, |_| true);
        if (44..204).contains(&t) {
            assert_eq!(w.block(torch) >> 4, 75, "tick {t}");
        }
    }
    assert_eq!(w.block(torch) >> 4, 76);
}

#[test]
fn official_scheduled_pulse_traces() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    for line in include_str!("../../../FONTS EXTRAS/vectors/T4.2/pulses.txt").lines() {
        let v: Vec<u16> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let p = (0, 8, 0);
        if v[3] == 0 {
            w = world();
            c = Circuit::default();
            w.set(p, v[0] << 4 | v[1]).unwrap();
            w.set((0, 7, 0), 16).unwrap();
            w.set((0, 8, 1), 152 << 4).unwrap();
            c.changed(p);
        }
        if v[3] == v[2] {
            w.set((0, 8, 1), 0).unwrap();
            c.changed((0, 8, 1));
        }
        c.step_profile(&mut w, u64::from(v[3]), &mut out, true, |_| true);
        assert_eq!(w.block(p), v[4], "{line}");
    }
}

#[test]
fn warmed_repeater_and_lamp_circuit_allocates_nothing() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::with_capacity(64);
    let lever = (0, 8, 2);
    for (p, s) in [
        ((0, 8, 0), 93 << 4),
        ((0, 8, 1), 55 << 4),
        (lever, 69 << 4 | 5),
        ((0, 8, -1), 123 << 4),
    ] {
        w.set(p, s).unwrap();
        c.changed(p);
    }
    for t in 0..400 {
        if t == 128 {
            crate::allocations::ALLOCATIONS.with(|a| a.set(Some(0)));
        }
        if t % 12 == 0 {
            let old = w.block(lever);
            w.set(lever, old ^ 8).unwrap();
            c.edited(&w, lever, old, old ^ 8);
        }
        c.step_profile(&mut w, t, &mut out, true, |_| true);
    }
    assert_eq!(
        crate::allocations::ALLOCATIONS.with(|a| a.replace(None)),
        Some(0)
    );
}

#[test]
fn stepped_dust_attenuates_and_updates_the_entire_line() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    let source = (0, 8, 0);
    for (p, s) in [
        (source, 152 << 4),
        ((1, 8, 0), 55 << 4),
        ((2, 8, 0), 16),
        ((2, 9, 0), 55 << 4),
        ((3, 9, 0), 55 << 4),
    ] {
        w.set(p, s).unwrap();
        c.changed(p);
    }
    c.step_profile(&mut w, 0, &mut out, true, |_| true);
    for (p, expected) in [((1, 8, 0), 15), ((2, 9, 0), 14), ((3, 9, 0), 13)] {
        assert_eq!(w.block(p) & 15, expected);
    }
    w.set(source, 0).unwrap();
    c.changed(source);
    c.step_profile(&mut w, 1, &mut out, true, |_| true);
    for p in [(1, 8, 0), (2, 9, 0), (3, 9, 0)] {
        assert_eq!(w.block(p) & 15, 0);
    }
}

#[test]
fn active_rail_range_tripwire_and_weighted_plate() {
    use crate::sim::entities::{Entity, EntityArena, EntityKind};
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    let mut entities = EntityArena::with_capacity(2);
    w.set((0, 7, 0), 152 << 4).unwrap();
    for x in 0..11 {
        w.set((x, 8, 0), 27 << 4 | 1).unwrap();
        c.changed((x, 8, 0));
    }
    let plate = (3, 8, 2);
    w.set(plate, 147 << 4).unwrap();
    c.changed(plate);
    for (p, s) in [
        ((0, 8, 5), 131 << 4 | 3),
        ((1, 8, 5), 132 << 4),
        ((2, 8, 5), 132 << 4),
        ((3, 8, 5), 131 << 4 | 1),
    ] {
        w.set(p, s).unwrap();
        c.changed(p);
    }
    for position in [[3.5, 8., 2.5], [1.5, 8., 5.5]] {
        entities
            .insert(Entity {
                kind: EntityKind::Mob { kind: 90 },
                position,
                velocity: [0.; 3],
                age: 0,
            })
            .unwrap();
    }
    c.step_profile(&mut w, 0, &mut out, true, |_| true);
    c.sample(
        &mut w,
        (0, 6000, false, 0),
        &[],
        &entities,
        |_| true,
        &mut out,
    );
    c.step_profile(&mut w, 1, &mut out, true, |_| true);
    assert_eq!(w.block(plate) & 15, 1);
    for x in 0..11 {
        assert_eq!(w.block((x, 8, 0)) & 8 != 0, x <= 8, "rail {x}");
    }
    assert_eq!(w.block((0, 8, 5)) & 12, 12);
    assert_eq!(w.block((3, 8, 5)) & 12, 12);
    entities.retain(|_, _| false);
    c.sample(
        &mut w,
        (10, 6000, false, 0),
        &[],
        &entities,
        |_| true,
        &mut out,
    );
    c.step_profile(&mut w, 10, &mut out, true, |_| true);
    assert_eq!(w.block((0, 8, 5)) & 12, 4);
    assert_eq!(w.block(plate) & 15, 0);
}

#[test]
fn dedicated_server_wire_repeater_lamp_line() {
    let mut w = world();
    let mut c = Circuit::default();
    let mut out = Vec::new();
    for x in 1..=5 {
        w.set(
            (x, 64, 0),
            match x {
                3 => 93 << 4 | 5,
                5 => 123 << 4,
                _ => 55 << 4,
            },
        )
        .unwrap();
        w.set((x, 63, 0), 16).unwrap();
    }
    for line in include_str!("../../../FONTS EXTRAS/vectors/T4.2/lines.txt").lines() {
        let v: Vec<u16> = line
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let t = v[0];
        if matches!(t, 0 | 1 | 12 | 24) {
            let p = (0, 64, 0);
            let before = w.block(p);
            w.set(p, v[1]).unwrap();
            c.edited(&w, p, before, v[1]);
        }
        c.step_profile(&mut w, u64::from(t), &mut out, true, |_| true);
        for x in 0..=5 {
            assert_eq!(w.block((x, 64, 0)), v[1 + x as usize], "{line}, x={x}");
        }
    }
}
