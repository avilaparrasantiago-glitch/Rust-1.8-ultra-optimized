use super::*;
use crate::{
    net::packets::Stack,
    sim::{
        entities::{Entity, EntityKind},
        inventory::transfer,
    },
    world::JavaRandom,
};

pub(super) fn gaussian(rng: &mut JavaRandom, spare: &mut Option<f64>) -> f64 {
    if let Some(v) = spare.take() {
        return v;
    }
    loop {
        let x = 2. * rng.double() - 1.;
        let y = 2. * rng.double() - 1.;
        let length = x * x + y * y;
        if length > 0. && length < 1. {
            let scale = (-2. * length.ln() / length).sqrt();
            *spare = Some(y * scale);
            return x * scale;
        }
    }
}

impl Circuit {
    pub(super) fn ejected(
        &mut self,
        w: &World,
        p: BlockPos,
        face: usize,
        item: &Stack,
        special: bool,
    ) -> Entity {
        let dir = OFFSETS[face];
        let axis = [f64::from(dir.0), f64::from(dir.1), f64::from(dir.2)];
        let center = [
            f64::from(p.0) + 0.5,
            f64::from(p.1) + 0.5,
            f64::from(p.2) + 0.5,
        ];
        let mut position = std::array::from_fn(|i| center[i] + 0.7 * axis[i]);
        let dest = at(p, dir).unwrap_or(p);
        let id = if special { item.id } else { 0 };
        let rng = self.random.get_or_insert_with(|| JavaRandom::new(0));
        let mut velocity = [0.; 3];
        let kind = match id {
            46 => return devices::primed(dest, 80),
            262 | 332 | 344 | 384 | 373 if id != 373 || item.damage & 0x4000 != 0 => {
                let (speed, inaccuracy) = if matches!(id, 373 | 384) {
                    (1.375, 3.)
                } else {
                    (1.1, 6.)
                };
                velocity = [axis[0], axis[1] + 0.1, axis[2]];
                let len = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
                for v in &mut velocity {
                    *v = (*v / len + gaussian(rng, &mut self.gaussian_spare) * 0.0075 * inaccuracy)
                        * speed;
                }
                match id {
                    262 => EntityKind::Arrow,
                    332 => EntityKind::Object { kind: 61, data: 0 },
                    344 => EntityKind::Object { kind: 62, data: 0 },
                    384 => EntityKind::Object { kind: 75, data: 0 },
                    _ => EntityKind::Object {
                        kind: 73,
                        data: i32::from(item.damage),
                    },
                }
            }
            383 if (50..=68).contains(&item.damage)
                || (90..=101).contains(&item.damage)
                || item.damage == 120 =>
            {
                position = [
                    f64::from(dest.0) + 0.5,
                    f64::from(dest.1) + 0.2,
                    f64::from(dest.2) + 0.5,
                ];
                EntityKind::Mob {
                    kind: item.damage as u8,
                }
            }
            385 => {
                for i in 0..3 {
                    position[i] += axis[i] * 0.3;
                    velocity[i] = axis[i] + gaussian(rng, &mut self.gaussian_spare) * 0.05;
                }
                EntityKind::Object { kind: 64, data: 1 }
            }
            401 => EntityKind::Object { kind: 76, data: 0 },
            333 if matches!(w.block(dest) >> 4, 8 | 9)
                || (w.block(dest) == 0
                    && at(dest, OFFSETS[0]).is_some_and(|q| matches!(w.block(q) >> 4, 8 | 9))) =>
            {
                position = std::array::from_fn(|i| center[i] + 1.125 * axis[i]);
                if w.block(dest) != 0 {
                    position[1] += 1.;
                }
                EntityKind::Object { kind: 1, data: 0 }
            }
            328 | 342 | 343 | 407 | 408 | 422
                if matches!(w.block(dest) >> 4, 27 | 28 | 66 | 157)
                    || (w.block(dest) == 0
                        && at(dest, OFFSETS[0])
                            .is_some_and(|q| matches!(w.block(q) >> 4, 27 | 28 | 66 | 157))) =>
            {
                position = std::array::from_fn(|i| center[i] + 1.125 * axis[i]);
                position[1] = f64::from(dest.1) + if w.block(dest) == 0 { -0.9 } else { 0.1 };
                EntityKind::Object {
                    kind: 10,
                    data: match id {
                        342 => 1,
                        343 => 2,
                        407 => 3,
                        408 => 5,
                        422 => 6,
                        _ => 0,
                    },
                }
            }
            _ => {
                position[1] -= if face < 2 { 0.125 } else { 0.15625 };
                let speed = rng.double() * 0.1 + 0.2;
                velocity = [axis[0] * speed, 0.2, axis[2] * speed];
                for v in &mut velocity {
                    *v += gaussian(rng, &mut self.gaussian_spare) * 0.0075 * 6.;
                }
                EntityKind::Item(Stack {
                    count: 1,
                    ..item.clone()
                })
            }
        };
        Entity {
            kind,
            position,
            velocity,
            age: 0,
        }
    }

    pub(super) fn use_tool(
        &mut self,
        w: &mut World,
        p: BlockPos,
        dest: BlockPos,
        j: usize,
        item: &Stack,
        out: &mut Vec<(BlockPos, u16)>,
    ) -> bool {
        let block = w.block(dest);
        let product = match (item.id, block >> 4) {
            (326 | 327, 0 | 6 | 8..=11 | 31 | 32 | 37..=40 | 51 | 78) => {
                self.write(w, dest, if item.id == 326 { 8 << 4 } else { 10 << 4 }, out);
                325
            }
            (325, 8..=11) if block & 15 == 0 => {
                self.write(w, dest, 0, out);
                if block >> 4 <= 9 { 326 } else { 327 }
            }
            (259, _) => {
                if block == 0 {
                    self.write(w, dest, 51 << 4, out);
                } else if block >> 4 == 46 {
                    self.write(w, dest, 0, out);
                    self.pending_tnt.push(dest);
                } else {
                    return true;
                }
                if let Some(items) = self.storage.get_mut(&p)
                    && let Some(s) = items[j].as_mut()
                {
                    s.damage += 1;
                    if s.damage > 64 {
                        items[j] = None;
                    }
                }
                self.contents_changed(w, p);
                return true;
            }
            _ => return false,
        };
        if let Some(items) = self.storage.get_mut(&p) {
            let result = Stack {
                id: product,
                count: 1,
                damage: 0,
                tag: Default::default(),
            };
            crate::sim::crafting::consume(&mut items[j]);
            let mut remaining = Some(result);
            if items[j].is_none() {
                items[j] = remaining.take();
            }
            for s in items {
                if transfer(&mut remaining, s, 1) > 0 {
                    break;
                }
            }
            if let Some(bucket) = remaining {
                self.overflow.push((p, bucket));
            }
        }
        self.contents_changed(w, p);
        true
    }
}
