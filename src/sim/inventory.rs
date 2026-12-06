use crate::net::packets::Stack;

#[derive(Clone, Default)]
struct Drag {
    button: u8,
    slots: u64,
}

#[derive(Clone)]
pub struct Inventory {
    pub slots: [Option<Stack>; 45],
    pub cursor: Option<Stack>,
    pub held: u8,
    drag: Option<Drag>,
}
impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: [const { None }; 45],
            cursor: None,
            held: 0,
            drag: None,
        }
    }
}
fn matches(a: &Stack, b: &Stack) -> bool {
    a.same_item(b)
}
pub(crate) fn limit(id: i16) -> u8 {
    match id {
        256..=259
        | 261
        | 267..=279
        | 282..=286
        | 290..=294
        | 298..=317
        | 326..=329
        | 333
        | 335
        | 342..=343
        | 346
        | 354..=355
        | 359
        | 373
        | 386
        | 398
        | 403
        | 407..=408
        | 413
        | 417..=419
        | 422
        | 2256..=2267 => 1,
        323 | 325 | 332 | 344 | 368 | 387 | 416 | 425 => 16,
        _ => 64,
    }
}
pub(crate) fn transfer(src: &mut Option<Stack>, dst: &mut Option<Stack>, max: u8) -> u8 {
    let Some(a) = src.as_mut() else { return 0 };
    if dst.as_ref().is_some_and(|b| !matches(a, b)) {
        return 0;
    }
    let n = a
        .count
        .min(limit(a.id).saturating_sub(dst.as_ref().map_or(0, |b| b.count)))
        .min(max);
    if n > 0 {
        a.count -= n;
        dst.get_or_insert_with(|| Stack {
            count: 0,
            ..a.clone()
        })
        .count += n;
        if a.count == 0 {
            *src = None;
        }
    }
    n
}
impl Inventory {
    pub fn add(&mut self, item: Stack) -> bool {
        let mut copy = self.clone();
        let mut source = Some(item);
        copy.merge_storage(&mut source, false);
        if source.is_some() {
            return false;
        }
        self.slots = copy.slots;
        true
    }
    pub(in crate::sim) fn merge_storage(&mut self, source: &mut Option<Stack>, reverse: bool) {
        for empty in [false, true] {
            for n in 9..45 {
                let index = if reverse { 53 - n } else { n };
                let dst = &mut self.slots[index];
                if dst.is_none() == empty {
                    transfer(source, dst, 64);
                }
                if source.is_none() {
                    return;
                }
            }
        }
    }
    pub fn click(&mut self, idx: i16, button: u8, mode: u8) -> bool {
        if mode == 5 {
            return self.drag(idx, button);
        }
        self.drag = None;
        if idx == 0 {
            if !matches!(mode, 0 | 1) || button > 1 {
                return false;
            }
            while let Some(item) = crate::sim::crafting::craft(&self.slots[1..5], 2) {
                if !self.take_result(item, mode == 1) {
                    break;
                }
                for s in &mut self.slots[1..5] {
                    crate::sim::crafting::consume(s);
                }
                if mode == 0 {
                    break;
                }
            }
            self.slots[0] = crate::sim::crafting::craft(&self.slots[1..5], 2);
            return true;
        }
        if !(1..=4).contains(&idx) && !(9..45).contains(&idx) {
            return false;
        }
        let i = idx as usize;
        match (mode, button) {
            (0, 0 | 1) => {
                click_one(&mut self.cursor, &mut self.slots[i], button);
                true
            }
            (1, 0 | 1) => {
                let range = if i < 36 { 36..45 } else { 9..36 };
                let mut source = self.slots[i].take();
                for empty in [false, true] {
                    for j in range.clone() {
                        if self.slots[j].is_none() == empty {
                            transfer(&mut source, &mut self.slots[j], 64);
                        }
                    }
                }
                self.slots[i] = source;
                true
            }
            (2, 0..=8) => {
                self.slots.swap(i, 36 + usize::from(button));
                true
            }
            _ => false,
        }
    }
    fn drag(&mut self, idx: i16, button: u8) -> bool {
        let kind = button / 4;
        let stage = button % 4;
        if kind > 1 || self.cursor.is_none() {
            self.drag = None;
            return false;
        }
        if stage == 0 && idx == -999 {
            self.drag = Some(Drag {
                button: kind,
                slots: 0,
            });
            return true;
        }
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        if drag.button != kind {
            return false;
        }
        if stage == 1 && (9..45).contains(&idx) {
            if self.slots[idx as usize].as_ref().is_none_or(|s| {
                self.cursor.as_ref().is_some_and(|c| matches(s, c)) && s.count < limit(s.id)
            }) {
                drag.slots |= 1u64 << idx;
            }
            self.drag = Some(drag);
            return true;
        }
        if stage != 2 || idx != -999 || drag.slots == 0 {
            return false;
        }
        let n = if kind == 0 {
            self.cursor.as_ref().map_or(0, |s| s.count) / drag.slots.count_ones() as u8
        } else {
            1
        };
        for i in 9..45 {
            if drag.slots & (1 << i) != 0 {
                transfer(&mut self.cursor, &mut self.slots[i], n);
            }
        }
        true
    }
}

pub(crate) fn click_one(cursor: &mut Option<Stack>, slot: &mut Option<Stack>, button: u8) {
    if cursor.is_none() {
        let n = if button == 0 {
            64
        } else {
            slot.as_ref().map_or(0, |v| v.count.div_ceil(2))
        };
        transfer(slot, cursor, n);
    } else if let (Some(a), Some(b)) = (cursor.as_ref(), slot.as_ref())
        && !matches(a, b)
    {
        std::mem::swap(cursor, slot);
    } else {
        transfer(cursor, slot, if button == 0 { 64 } else { 1 });
    }
}
impl Inventory {
    pub(crate) fn take_result(&mut self, item: Stack, shift: bool) -> bool {
        if shift {
            return self.add(item);
        }
        let mut src = Some(item);
        let mut cursor = self.cursor.clone();
        transfer(&mut src, &mut cursor, 64);
        if src.is_some() {
            return false;
        }
        self.cursor = cursor;
        true
    }
}
