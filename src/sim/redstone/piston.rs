use super::*;

struct Movement {
    blocks: [(BlockPos, u16); 12],
    len: usize,
    broken: Option<BlockPos>,
}

impl Movement {
    // All destinations are validated before the first write, including slime branches.
    fn attach(
        &mut self,
        w: &World,
        p: BlockPos,
        face: usize,
        base: BlockPos,
        required: bool,
    ) -> bool {
        if p == base {
            return !required;
        }
        if !w.contains((p.0 >> 4, p.2 >> 4)) {
            return !required;
        }
        let s = w.block(p);
        if s == 0 || self.blocks[..self.len].iter().any(|&(q, _)| q == p) {
            return true;
        }
        if !registry::pushable(s >> 4) || (matches!(s >> 4, 29 | 33) && s & 8 != 0) {
            return !required;
        }
        let Some(next) = at(p, OFFSETS[face]) else {
            return false;
        };
        if self.len == 12 {
            return false;
        }
        self.blocks[self.len] = (p, s);
        self.len += 1;
        if !registry::breakable(w.block(next) >> 4) && !self.attach(w, next, face, base, true) {
            return false;
        }
        if s >> 4 == 165 {
            for (side, dir) in OFFSETS.into_iter().enumerate() {
                if side != face
                    && let Some(q) = at(p, dir)
                    && !self.attach(w, q, face, base, false)
                {
                    return false;
                }
            }
        }
        true
    }
}

impl Circuit {
    pub(super) fn piston(
        &mut self,
        w: &mut World,
        p: BlockPos,
        s: u16,
        extend: bool,
        tick: u64,
        out: &mut Vec<(BlockPos, u16)>,
    ) {
        let face = (s & 7) as usize;
        let Some(dir) = OFFSETS.get(face).copied() else {
            return;
        };
        let Some(head) = at(p, dir) else { return };
        if !w.contains((head.0 >> 4, head.2 >> 4)) {
            return;
        }
        let sticky = s >> 4 == 29;
        let mut plan = Movement {
            blocks: [((0, 0, 0), 0); 12],
            len: 0,
            broken: None,
        };
        if extend {
            if registry::breakable(w.block(head) >> 4) {
                plan.broken = Some(head);
            } else if !plan.attach(w, head, face, p, true) {
                return;
            }
        } else {
            // A sticky piston that retracts during extension finishes the moving block in place.
            let in_flight = self.moving.remove(&head).is_some();
            self.write(w, head, 0, out);
            if sticky && let Some(src) = at(head, dir) {
                if in_flight && let Some(&state) = self.moving.get(&src) {
                    self.moving.remove(&src);
                    self.write(w, src, state, out);
                } else if !plan.attach(w, src, face ^ 1, p, false) {
                    plan.len = 0;
                }
            }
        }
        self.block_actions
            .push((p, s >> 4, if extend { 0 } else { 1 }, face as u8));
        if let Some(q) = plan.broken {
            self.write(w, q, 0, out);
        }
        for &(src, _) in &plan.blocks[..plan.len] {
            self.write(w, src, 0, out);
        }
        let movement = if extend { face } else { face ^ 1 };
        for &(src, state) in &plan.blocks[..plan.len] {
            if let Some(dest) = at(src, OFFSETS[movement]) {
                self.start_move(w, dest, face, state, tick, out);
            }
        }
        if extend {
            self.start_move(
                w,
                head,
                face,
                (34 << 4) | (s & 7) | if sticky { 8 } else { 0 },
                tick,
                out,
            );
            self.write(w, p, s | 8, out);
        } else {
            self.start_move(w, p, face, s & !8, tick, out);
        }
    }

    fn start_move(
        &mut self,
        w: &mut World,
        p: BlockPos,
        face: usize,
        state: u16,
        tick: u64,
        out: &mut Vec<(BlockPos, u16)>,
    ) {
        self.write(w, p, (36 << 4) | face as u16, out);
        self.moving.insert(p, state);
        self.schedule(p, 36, tick + 2, 0);
    }
}
