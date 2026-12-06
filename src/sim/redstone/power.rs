use super::*;
use registry::conductor;

pub(super) fn support(meta: u16) -> usize {
    [1, 4, 5, 2, 3, 0, 0, 1][(meta & 7) as usize]
}

fn connects(w: &World, p: BlockPos, face: usize) -> bool {
    let Some(q) = at(p, OFFSETS[face]) else {
        return false;
    };
    let s = w.block(q);
    let id = s >> 4;
    if matches!(id, 93 | 94) {
        return (FRONT[(s & 3) as usize] & !1) == (face & !1);
    }
    if matches!(
        id,
        28 | 55 | 69 | 70 | 72 | 75 | 76 | 77 | 131 | 143 | 146..=152 | 178
    ) {
        return true;
    }
    wire_step(w, p, q).is_some_and(|r| w.block(r) >> 4 == 55)
}

fn wire_step(w: &World, p: BlockPos, q: BlockPos) -> Option<BlockPos> {
    if conductor(w.block(q) >> 4) {
        if at(p, OFFSETS[1]).is_some_and(|above| conductor(w.block(above) >> 4)) {
            return None;
        }
        at(q, OFFSETS[1])
    } else {
        at(q, OFFSETS[0])
    }
}

impl Circuit {
    // Face points from the source towards the receiver.
    pub(super) fn emission(
        &self,
        w: &World,
        p: BlockPos,
        face: usize,
        strong: bool,
        dust: bool,
    ) -> u16 {
        let s = w.block(p);
        let id = s >> 4;
        let m = s & 15;
        match id {
            152 if !strong => 15,
            146 if !strong || face == 0 => self.chest_users.get(&p).copied().unwrap_or(0),
            69 | 77 | 143 if m & 8 != 0 && (!strong || face == support(m)) => 15,
            131 if m & 8 != 0 && (!strong || face == FRONT[(m & 3) as usize]) => 15,
            28 if m & 8 != 0 && (!strong || face == 0) => 15,
            70 | 72 if m != 0 && (!strong || face == 0) => 15,
            147 | 148 if !strong || face == 0 => m,
            151 | 178 if !strong => m,
            76 if face != support(m) && (!strong || face == 1) => 15,
            94 if face == FRONT[(m & 3) as usize] => 15,
            149 | 150 if (id == 150 || m & 8 != 0) && face == FRONT[(m & 3) as usize] => {
                self.analog.get(&p).copied().unwrap_or(0)
            }
            55 if dust && m != 0 => {
                if face == 0 {
                    return m;
                }
                if face == 1 {
                    return 0;
                }
                let sideways = if face < 4 { [4, 5] } else { [2, 3] };
                if sideways.into_iter().any(|f| connects(w, p, f)) {
                    return 0;
                }
                if connects(w, p, face ^ 1) || !connects(w, p, face) {
                    m
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    pub(super) fn incoming(&self, w: &World, p: BlockPos, face: usize, dust: bool) -> u16 {
        let Some(q) = at(p, OFFSETS[face]) else {
            return 0;
        };
        if conductor(w.block(q) >> 4) {
            (0..6)
                .filter_map(|f| at(q, OFFSETS[f]).map(|r| self.emission(w, r, f ^ 1, true, dust)))
                .max()
                .unwrap_or(0)
        } else {
            self.emission(w, q, face ^ 1, false, dust)
        }
    }

    pub(super) fn power(&self, w: &World, p: BlockPos) -> u16 {
        (0..6)
            .map(|f| self.incoming(w, p, f, true))
            .max()
            .unwrap_or(0)
    }

    pub(super) fn wire(&self, w: &World, p: BlockPos) -> u16 {
        let direct = (0..6)
            .map(|f| self.incoming(w, p, f, false))
            .max()
            .unwrap_or(0);
        let adjacent = (2..6)
            .filter_map(|f| at(p, OFFSETS[f]))
            .flat_map(|q| [Some(q), wire_step(w, p, q)])
            .flatten()
            .map(|r| w.block(r))
            .filter(|s| s >> 4 == 55)
            .map(|s| (s & 15).saturating_sub(1))
            .max()
            .unwrap_or(0);
        direct.max(adjacent)
    }

    pub(super) fn diode_inputs(&self, w: &World, p: BlockPos, s: u16) -> (u16, u16) {
        let front = FRONT[(s & 3) as usize];
        let back = front ^ 1;
        let mut rear = self.incoming(w, p, back, true);
        let comparator = matches!(s >> 4, 149 | 150);
        if let Some(q) = at(p, OFFSETS[back]) {
            let block = w.block(q);
            if block >> 4 == 55 {
                rear = rear.max(block & 15);
            }
            if comparator {
                if let Some(v) = self.override_value(w, q) {
                    rear = v;
                } else if rear < 15
                    && conductor(block >> 4)
                    && let Some(r) = at(q, OFFSETS[back])
                    && let Some(v) = self.override_value(w, r)
                {
                    rear = v;
                }
            }
        }
        let sides = if front < 4 { [4, 5] } else { [2, 3] };
        let side = sides
            .into_iter()
            .filter_map(|f| {
                let q = at(p, OFFSETS[f])?;
                let block = w.block(q);
                Some(match block >> 4 {
                    55 if comparator => block & 15,
                    93 | 94 | 149 | 150 => self.emission(w, q, f ^ 1, true, true),
                    _ if comparator => self.emission(w, q, f ^ 1, true, true),
                    _ => 0,
                })
            })
            .max()
            .unwrap_or(0);
        (rear, side)
    }

    fn override_value(&self, w: &World, p: BlockPos) -> Option<u16> {
        let s = w.block(p);
        Some(match s >> 4 {
            54 | 146 if at(p, OFFSETS[1]).is_some_and(|q| registry::conductor(w.block(q) >> 4)) => {
                0
            }
            23 | 54 | 61 | 62 | 84 | 146 | 154 | 158 => self.fullness.get(&p).copied().unwrap_or(0),
            92 => 14u16.saturating_sub((s & 7) * 2),
            118 => s & 3,
            120 => {
                if s & 4 != 0 {
                    15
                } else {
                    0
                }
            }
            _ => return None,
        })
    }

    pub(super) fn piston_power(&self, w: &World, p: BlockPos, front: usize) -> bool {
        (0..6).any(|f| f != front && self.incoming(w, p, f, true) > 0)
            || self.emission(w, p, 1, false, true) > 0
            || at(p, OFFSETS[1])
                .is_some_and(|above| (1..6).any(|f| self.incoming(w, above, f, true) > 0))
    }
}
