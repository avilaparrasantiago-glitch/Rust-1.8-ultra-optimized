use crate::world::arena::{BlockPos, World};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

mod blast;
mod devices;
mod dispense;
mod piston;
mod power;
mod saved;
mod sensors;
use crate::world::persistence::circuit::{SavedCircuit, ScheduledBlock as Event};
mod interaction;
pub(crate) use devices::slots;
pub(crate) use interaction::{interact, placed};
#[cfg(test)]
mod device_tests;
mod registry;
#[cfg(test)]
mod tests;

const LIMIT: usize = 32768;
const OFFSETS: [(i32, i32, i32); 6] = [
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
    (-1, 0, 0),
    (1, 0, 0),
];
const FRONT: [usize; 4] = [2, 5, 3, 4];
fn at(p: BlockPos, d: (i32, i32, i32)) -> Option<BlockPos> {
    Some((
        p.0.checked_add(d.0)?,
        u8::try_from(i32::from(p.1) + d.1).ok()?,
        p.2.checked_add(d.2)?,
    ))
}

#[derive(Default)]
pub struct Circuit {
    queue: VecDeque<BlockPos>,
    queued: HashSet<BlockPos>,
    deferred: Vec<BlockPos>,
    events: BinaryHeap<Reverse<Event>>,
    sleeping: Vec<Event>,
    pending: HashMap<(BlockPos, u16), u64>,
    order: u64,
    analog: HashMap<BlockPos, u16>,
    fullness: HashMap<BlockPos, u16>,
    moving: HashMap<BlockPos, u16>,
    toggles: VecDeque<(u64, BlockPos)>,
    pub(crate) storage: HashMap<BlockPos, Vec<Option<crate::net::packets::Stack>>>,
    chest_users: HashMap<BlockPos, u16>,
    note_powered: HashSet<BlockPos>,
    sensors: Vec<(BlockPos, u64)>,
    hoppers: Vec<(BlockPos, u64)>,
    pub(super) block_actions: Vec<(BlockPos, u16, u8, u8)>,
    pub(super) inventory_updates: Vec<BlockPos>,
    gaussian_spare: Option<f64>,
    overflow: Vec<(BlockPos, crate::net::packets::Stack)>,
    pending_tnt: Vec<BlockPos>,
    random: Option<crate::world::JavaRandom>,
    blast_order: Vec<BlockPos>,
    blast_blocks: HashSet<BlockPos>,
    pub(super) devices: Vec<(BlockPos, u16)>,
}

impl Circuit {
    fn enqueue(&mut self, p: BlockPos) {
        if self.queued.insert(p) {
            self.queue.push_back(p);
        }
    }

    pub fn changed(&mut self, p: BlockPos) {
        self.enqueue(p);
        for face in [4, 5, 0, 1, 2, 3] {
            if let Some(q) = at(p, OFFSETS[face]) {
                self.enqueue(q);
            }
        }
    }

    pub(crate) fn edited(&mut self, w: &World, p: BlockPos, before: u16, after: u16) {
        if before >> 4 != after >> 4 {
            self.pending.remove(&(p, before >> 4));
            if !matches!((before >> 4, after >> 4), (149 | 150, 149 | 150)) {
                self.analog.remove(&p);
            }
            self.fullness.remove(&p);
            self.moving.remove(&p);
            self.storage.remove(&p);
            self.note_powered.remove(&p);
            self.chest_users.remove(&p);
            if matches!(before >> 4, 28 | 70 | 72 | 132 | 146..=148 | 151 | 178) {
                self.sensors.retain(|(q, _)| *q != p);
            }
            if before >> 4 == 154 {
                self.hoppers.retain(|(q, _)| *q != p);
            }
        }
        self.notify(w, p, before, after);
    }

    fn notify(&mut self, w: &World, p: BlockPos, before: u16, after: u16) {
        self.changed(p);
        if matches!(before >> 4, 131 | 132) || matches!(after >> 4, 131 | 132) {
            self.notify_hooks(w, p);
        }
        for s in [before, after] {
            let face = match s >> 4 {
                69 | 77 | 143 => Some(power::support(s)),
                28 | 70 | 72 | 147 | 148 => Some(0),
                75 | 76 => Some(1),
                93 | 94 | 131 | 149 | 150 => Some(FRONT[(s & 3) as usize]),
                _ => None,
            };
            if let Some(q) = face.and_then(|f| at(p, OFFSETS[f])) {
                self.changed(q);
            }
        }
        for (f, dir) in OFFSETS.into_iter().enumerate() {
            if let Some(q) = at(p, dir) {
                if (before >> 4 == 55 || after >> 4 == 55) && registry::conductor(w.block(q) >> 4) {
                    self.changed(q);
                }
                if f >= 2 {
                    for v in [0, 1] {
                        if let Some(r) = at(q, OFFSETS[v])
                            && w.block(r) >> 4 == 55
                        {
                            self.enqueue(r);
                        }
                    }
                }
            }
        }
    }

    fn schedule(&mut self, p: BlockPos, id: u16, tick: u64, priority: i8) {
        if self.pending.contains_key(&(p, id)) {
            return;
        }
        self.order += 1;
        self.pending.insert((p, id), self.order);
        self.events.push(Reverse(Event {
            tick,
            priority,
            order: self.order,
            pos: p,
            id,
        }));
    }

    pub(crate) fn step_profile(
        &mut self,
        w: &mut World,
        tick: u64,
        out: &mut Vec<(BlockPos, u16)>,
        pistons: bool,
        active: impl Fn(BlockPos) -> bool,
    ) {
        out.clear();
        self.devices.clear();
        self.sleeping.retain(|e| {
            if active(e.pos) {
                self.events.push(Reverse(*e));
                false
            } else {
                true
            }
        });
        while self
            .toggles
            .front()
            .is_some_and(|(t, _)| tick.saturating_sub(*t) > 60)
        {
            self.toggles.pop_front();
        }
        let mut budget = LIMIT;
        // Settle external edits before running scheduled ticks, and settle each
        // tick's notifications before dispatching the next equal-time event.
        loop {
            while budget > 0
                && let Some(p) = self.queue.pop_front()
            {
                budget -= 1;
                if !active(p) || (!pistons && matches!(w.block(p) >> 4, 29 | 33)) {
                    self.deferred.push(p);
                    continue;
                }
                self.queued.remove(&p);
                self.update(w, p, tick, out);
            }
            if budget == 0 || !self.events.peek().is_some_and(|e| e.0.tick <= tick) {
                break;
            }
            let Some(Reverse(event)) = self.events.pop() else {
                break;
            };
            budget -= 1;
            if self.pending.get(&(event.pos, event.id)) != Some(&event.order) {
                continue;
            }
            if !active(event.pos) {
                self.sleeping.push(event);
                continue;
            }
            self.pending.remove(&(event.pos, event.id));
            if w.block(event.pos) >> 4 == event.id {
                self.fire(w, event.pos, tick, out);
            }
        }
        self.queue.extend(self.deferred.drain(..));
    }

    fn write(&mut self, w: &mut World, p: BlockPos, s: u16, out: &mut Vec<(BlockPos, u16)>) {
        let before = w.block(p);
        if before != s && w.set(p, s).is_ok() {
            out.push((p, s));
            self.edited(w, p, before, s);
        }
    }

    fn update(&mut self, w: &mut World, p: BlockPos, tick: u64, out: &mut Vec<(BlockPos, u16)>) {
        let s = w.block(p);
        let id = s >> 4;
        let m = s & 15;
        match id {
            28 | 70 | 72 | 132 | 146 | 147 | 148 | 151 | 178 => {
                if !self.sensors.iter().any(|(q, _)| *q == p) {
                    self.sensors.push((p, 0));
                }
            }
            25 => {
                if self.power(w, p) > 0 {
                    if self.note_powered.insert(p)
                        && at(p, OFFSETS[1]).is_some_and(|q| w.block(q) == 0)
                    {
                        let below = at(p, OFFSETS[0]).map_or(0, |q| w.block(q) >> 4);
                        let instrument = match below {
                            5
                            | 17
                            | 25
                            | 47
                            | 53
                            | 54
                            | 58
                            | 84
                            | 85
                            | 107
                            | 125
                            | 126
                            | 134..=136
                            | 162..=164 => 4,
                            12 | 13 => 2,
                            20 | 95 | 102 | 160 => 3,
                            b if registry::conductor(b) => 1,
                            _ => 0,
                        };
                        self.block_actions.push((p, 25, instrument, 0));
                    }
                } else {
                    self.note_powered.remove(&p);
                }
            }
            131 => self.hook(w, p, s, out),
            27 | 157 => {
                let powered = self.rail(w, p, s);
                self.write(w, p, (s & !8) | (u16::from(powered) * 8), out);
            }
            55 => self.write(w, p, 55 << 4 | self.wire(w, p), out),
            93 | 94 | 149 | 150 => {
                let (rear, side) = self.diode_inputs(w, p, s);
                let front = FRONT[(m & 3) as usize];
                let chained = at(p, OFFSETS[front]).is_some_and(|q| {
                    let next = w.block(q);
                    matches!(next >> 4, 93 | 94 | 149 | 150) && next & 3 != m & 3
                });
                if id <= 94 {
                    if side == 0 && (rear > 0) != (id == 94) {
                        let priority = if chained {
                            -3
                        } else if id == 94 {
                            -2
                        } else {
                            -1
                        };
                        self.schedule(p, id, tick + 2 * (1 + u64::from(m >> 2)), priority);
                    }
                } else {
                    let output = if m & 4 == 0 {
                        rear
                    } else {
                        rear.saturating_sub(side)
                    };
                    if self.analog.get(&p).copied().unwrap_or(0) != output
                        || (rear > 0 && rear >= side) != (id == 150 || m & 8 != 0)
                    {
                        self.schedule(p, id, tick + 2, if chained { -1 } else { 0 });
                    }
                }
            }
            75 | 76 => {
                let off = self.incoming(w, p, power::support(m), true) > 0;
                let burned = self.toggles.iter().filter(|(_, q)| *q == p).count() >= 8;
                if (id == 76 && off) || (id == 75 && !off && !burned) {
                    self.schedule(p, id, tick + 2, 0);
                }
            }
            77 | 143 if m & 8 != 0 => {
                self.schedule(p, id, tick + if id == 77 { 20 } else { 30 }, 0)
            }
            123 if self.power(w, p) > 0 => self.write(w, p, 124 << 4, out),
            124 if self.power(w, p) == 0 => self.schedule(p, id, tick + 4, 0),
            29 | 33 if m & 7 < 6 => {
                let powered = self.piston_power(w, p, (m & 7) as usize);
                if powered != (m & 8 != 0) {
                    self.piston(w, p, s, powered, tick, out);
                }
            }
            154 => {
                if !self.hoppers.iter().any(|(q, _)| *q == p) {
                    self.hoppers.push((p, 0));
                }
                let disabled = self.power(w, p) > 0;
                self.write(w, p, (s & !8) | (u16::from(disabled) * 8), out);
            }
            23 | 158 => {
                let powered =
                    self.power(w, p) > 0 || at(p, OFFSETS[1]).is_some_and(|q| self.power(w, q) > 0);
                if powered != (m & 8 != 0) {
                    if powered {
                        self.schedule(p, id, tick + 4, 0);
                    }
                    self.write(w, p, s ^ 8, out);
                }
            }
            46 if self.power(w, p) > 0 => {
                self.write(w, p, 0, out);
                self.devices.push((p, id));
            }
            64 | 71 | 193..=197 => {
                let base = if m & 8 == 0 {
                    Some(p)
                } else {
                    at(p, OFFSETS[0])
                };
                if let Some(base) = base
                    && let Some(top) = at(base, OFFSETS[1])
                {
                    let upper = w.block(top);
                    if upper >> 4 == id && upper & 8 != 0 {
                        let powered = self.power(w, base) > 0 || self.power(w, top) > 0;
                        if powered != (upper & 2 != 0) {
                            self.write(w, top, (upper & !2) | (u16::from(powered) * 2), out);
                            self.write(
                                w,
                                base,
                                (w.block(base) & !4) | (u16::from(powered) * 4),
                                out,
                            );
                        }
                    }
                }
            }
            96 | 167 | 107 | 183..=187 => {
                let powered = self.power(w, p) > 0;
                self.write(w, p, (s & !4) | (u16::from(powered) * 4), out);
            }
            _ => {}
        }
    }

    fn fire(&mut self, w: &mut World, p: BlockPos, tick: u64, out: &mut Vec<(BlockPos, u16)>) {
        let s = w.block(p);
        let id = s >> 4;
        let m = s & 15;
        match id {
            36 => {
                if let Some(state) = self.moving.remove(&p) {
                    self.write(w, p, state, out);
                }
            }
            23 | 158 => self.devices.push((p, id)),
            77 | 143 => self.write(w, p, s & !8, out),
            124 if self.power(w, p) == 0 => self.write(w, p, 123 << 4, out),
            93 | 94 => {
                let (rear, lock) = self.diode_inputs(w, p, s);
                if lock == 0 && (id == 93 || rear == 0) {
                    self.write(w, p, ((187 - id) << 4) | m, out);
                    if id == 93 && rear == 0 {
                        self.schedule(p, 94, tick + 2 * (1 + u64::from(m >> 2)), -1);
                    }
                }
            }
            149 | 150 => {
                let (rear, side) = self.diode_inputs(w, p, s);
                let output = if m & 4 == 0 {
                    rear
                } else {
                    rear.saturating_sub(side)
                };
                let old = self.analog.insert(p, output);
                self.write(
                    w,
                    p,
                    (149 << 4) | (m & 7) | (u16::from(rear > 0 && rear >= side) * 8),
                    out,
                );
                if old != Some(output) {
                    self.notify(w, p, s, s);
                }
            }
            75 | 76 => {
                let off = self.incoming(w, p, power::support(m), true) > 0;
                if id == 76 && off {
                    self.write(w, p, (75 << 4) | m, out);
                    self.toggles.push_back((tick, p));
                    if self.toggles.iter().filter(|(_, q)| *q == p).count() >= 8 {
                        self.schedule(p, 75, tick + 160, 0);
                    }
                } else if id == 75
                    && !off
                    && self.toggles.iter().filter(|(_, q)| *q == p).count() < 8
                {
                    self.write(w, p, (76 << 4) | m, out);
                }
            }
            _ => {}
        }
    }
}
