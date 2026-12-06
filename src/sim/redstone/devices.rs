use super::*;
use crate::{
    net::packets::Stack,
    sim::{
        crafting::Furnace,
        entities::{Entity, EntityArena, EntityKind},
        inventory::{limit, transfer},
    },
    world::JavaRandom,
};

pub(crate) fn slots(id: u16) -> usize {
    match id {
        23 | 158 => 9,
        54 | 146 => 27,
        154 => 5,
        _ => 0,
    }
}

pub(super) fn fullness(items: &[Option<Stack>]) -> u16 {
    let mut occupied = false;
    let mut total = 0.;
    for s in items.iter().flatten() {
        occupied = true;
        total += f32::from(s.count) / f32::from(limit(s.id));
    }
    (14. * (total / items.len() as f32)) as u16 + u16::from(occupied)
}

impl Circuit {
    pub(crate) fn contents_changed(&mut self, w: &World, p: BlockPos) {
        let id = w.block(p) >> 4;
        let neighbor = if matches!(id, 54 | 146) {
            OFFSETS[2..]
                .iter()
                .filter_map(|&dir| at(p, dir))
                .find(|&q| w.block(q) >> 4 == id)
        } else {
            None
        };
        let value = if let Some(q) = neighbor {
            let mut used = false;
            let mut sum = 0.;
            for item in [p, q]
                .iter()
                .filter_map(|pos| self.storage.get(pos))
                .flatten()
                .flatten()
            {
                used = true;
                sum += f32::from(item.count) / f32::from(limit(item.id));
            }
            (sum / 54. * 14.) as u16 + u16::from(used)
        } else {
            self.storage.get(&p).map_or(0, |s| fullness(s))
        };
        self.set_fullness(w, p, value);
        if let Some(q) = neighbor {
            self.set_fullness(w, q, value);
        }
        if !self.inventory_updates.contains(&p) {
            self.inventory_updates.push(p);
        }
    }

    fn set_fullness(&mut self, w: &World, p: BlockPos, value: u16) {
        if self.fullness.get(&p).copied().unwrap_or(0) == value {
            return;
        }
        self.fullness.insert(p, value);
        for dir in &OFFSETS[2..] {
            if let Some(q) = at(p, *dir) {
                self.enqueue(q);
                if registry::conductor(w.block(q) >> 4)
                    && let Some(r) = at(q, *dir)
                {
                    self.enqueue(r);
                }
            }
        }
    }

    fn deposit(
        &mut self,
        w: &World,
        furnaces: &mut HashMap<BlockPos, Furnace>,
        p: BlockPos,
        face: usize,
        item: &Stack,
    ) -> bool {
        let id = w.block(p) >> 4;
        let mut one = Some(Stack {
            count: 1,
            ..item.clone()
        });
        if matches!(id, 61 | 62) {
            let f = furnaces.entry(p).or_default();
            if face == 0 {
                transfer(&mut one, &mut f.slots[0], 1);
            } else if face >= 2 && matches!(item.id, 263 | 5 | 17 | 280) {
                transfer(&mut one, &mut f.slots[1], 1);
            }
        } else {
            let size = slots(id);
            if size == 0 {
                return false;
            }
            let storage = self.storage.entry(p).or_insert_with(|| vec![None; size]);
            for dest in storage {
                if transfer(&mut one, dest, 1) > 0 {
                    break;
                }
            }
        }
        if one.is_none() {
            self.contents_changed(w, p);
            true
        } else {
            false
        }
    }

    fn push_one(
        &mut self,
        w: &World,
        furnaces: &mut HashMap<BlockPos, Furnace>,
        src: BlockPos,
        dest: BlockPos,
        face: usize,
    ) -> bool {
        let id = w.block(src) >> 4;
        let furnace = matches!(id, 61 | 62);
        let size = if furnace { 3 } else { slots(id) };
        for i in 0..size {
            let item = if furnace {
                if i != 2 {
                    continue;
                }
                furnaces.get(&src).and_then(|f| f.slots[i].as_ref())
            } else {
                self.storage.get(&src).and_then(|s| s[i].as_ref())
            };
            let Some(item) = item.cloned() else { continue };
            if self.deposit(w, furnaces, dest, face, &item) {
                if furnace {
                    if let Some(f) = furnaces.get_mut(&src) {
                        crate::sim::crafting::consume(&mut f.slots[i]);
                    }
                } else if let Some(s) = self.storage.get_mut(&src) {
                    crate::sim::crafting::consume(&mut s[i]);
                }
                self.contents_changed(w, src);
                return true;
            }
        }
        false
    }

    pub(crate) fn tick_devices(
        &mut self,
        w: &mut World,
        tick: u64,
        furnaces: &mut HashMap<BlockPos, Furnace>,
        entities: &mut EntityArena,
        out: &mut Vec<(BlockPos, u16)>,
        active: impl Fn(BlockPos) -> bool,
    ) {
        for i in 0..self.devices.len() {
            let (p, id) = self.devices[i];
            if id == 46 {
                let entity = primed(p, 80);
                if entities.insert(entity).is_err() {
                    self.pending_tnt.push(p);
                }
                continue;
            }
            let face = (w.block(p) & 7) as usize;
            let Some(dest) = OFFSETS.get(face).and_then(|d| at(p, *d)) else {
                continue;
            };
            let Some(items) = self.storage.get(&p) else {
                continue;
            };
            let rng = self
                .random
                .get_or_insert_with(|| JavaRandom::new(tick as i64));
            let mut selected = None;
            let mut seen = 0;
            for (j, slot) in items.iter().enumerate() {
                if slot.is_some() {
                    seen += 1;
                    if rng.bounded(seen) == 0 {
                        selected = Some(j);
                    }
                }
            }
            let Some(j) = selected else { continue };
            let Some(item) = items[j].clone() else {
                continue;
            };
            if id == 23 && self.use_tool(w, p, dest, j, &item, out) {
                continue;
            }
            if id == 158 && (slots(w.block(dest) >> 4) > 0 || matches!(w.block(dest) >> 4, 61 | 62))
            {
                if !self.deposit(w, furnaces, dest, face, &item) {
                    continue;
                }
            } else {
                let entity = self.ejected(w, p, face, &item, id == 23);
                if entities.insert(entity).is_err() {
                    continue;
                }
            }
            if let Some(s) = self.storage.get_mut(&p) {
                crate::sim::crafting::consume(&mut s[j]);
            }
            self.contents_changed(w, p);
        }
        while let Some((p, item)) = self.overflow.pop() {
            let face = (w.block(p) & 7).min(5) as usize;
            if entities
                .insert(self.ejected(w, p, face, &item, false))
                .is_err()
            {
                self.overflow.push((p, item));
                break;
            }
        }
        self.pending_tnt
            .retain(|p| entities.insert(primed(*p, 80)).is_err());
        for i in 0..self.hoppers.len() {
            let (p, due) = self.hoppers[i];
            if !active(p) || due > tick {
                continue;
            }
            let state = w.block(p);
            if state >> 4 != 154 || state & 8 != 0 {
                continue;
            }
            let face = (state & 7) as usize;
            let mut moved = false;
            if let Some(dest) = OFFSETS.get(face).and_then(|d| at(p, *d)) {
                let empty = self
                    .storage
                    .get(&dest)
                    .is_none_or(|s| s.iter().all(Option::is_none));
                moved = self.push_one(w, furnaces, p, dest, face);
                if moved
                    && empty
                    && let Some((_, due)) = self.hoppers.iter_mut().find(|(q, _)| *q == dest)
                {
                    *due = tick + 8;
                }
            }
            if let Some(above) = at(p, OFFSETS[1]) {
                if slots(w.block(above) >> 4) > 0 || matches!(w.block(above) >> 4, 61 | 62) {
                    moved |= self.push_one(w, furnaces, above, p, 0);
                } else {
                    entities.retain(|_, e| {
                        if let EntityKind::Item(s) = &mut e.kind
                            && e.position[0].floor() == f64::from(p.0)
                            && e.position[2].floor() == f64::from(p.2)
                            && (f64::from(p.1)..f64::from(p.1) + 2.).contains(&e.position[1])
                        {
                            let storage = self.storage.entry(p).or_insert_with(|| vec![None; 5]);
                            let mut remaining = Some(s.clone());
                            for dest in storage {
                                transfer(&mut remaining, dest, 64);
                            }
                            self.contents_changed(w, p);
                            if let Some(item) = remaining {
                                moved |= item.count != s.count;
                                *s = item;
                            } else {
                                moved = true;
                                return false;
                            }
                        }
                        true
                    });
                }
            }
            if moved {
                self.hoppers[i].1 = tick + 8;
            }
        }
        for (&p, f) in furnaces.iter() {
            self.set_fullness(w, p, fullness(&f.slots));
        }
    }
}

pub(super) fn primed(p: BlockPos, fuse: u8) -> Entity {
    Entity {
        kind: EntityKind::PrimedTnt { fuse },
        position: [f64::from(p.0) + 0.5, f64::from(p.1), f64::from(p.2) + 0.5],
        velocity: [0., 0.2, 0.],
        age: 0,
    }
}
