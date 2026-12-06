use super::*;
use crate::{
    net::wire::Packet,
    sim::{
        Player,
        entities::{EntityArena, EntityKind},
    },
    world::JavaRandom,
};
use bytes::BufMut;

include!("resistance.rs");

impl Circuit {
    pub(crate) fn explosions(
        &mut self,
        w: &mut World,
        entities: &mut EntityArena,
        out: &mut Vec<(BlockPos, u16)>,
        players: &mut [Player],
        active: impl Fn((i32, i32)) -> bool,
    ) {
        // Resolve vertical contact after entity integration and before checking the fuse.
        entities.retain(|_, e| {
            if !matches!(e.kind, EntityKind::PrimedTnt { .. }) || !active(e.column()) {
                return true;
            }
            let [x, y, z] = e.position;
            if e.velocity[1] < 0.
                && let Ok(h) = u8::try_from(y.floor() as i32)
                && w.block((x.floor() as i32, h, z.floor() as i32)) != 0
            {
                e.position[1] = f64::from(h) + 1.;
                e.velocity[0] *= 0.7;
                e.velocity[1] *= -0.5;
                e.velocity[2] *= 0.7;
            }
            true
        });
        loop {
            let expired = entities.iter().find_map(|(id, e)| match e.kind {
                EntityKind::PrimedTnt { fuse } if e.age > u64::from(fuse) && active(e.column()) => {
                    Some((id, e.position))
                }
                _ => None,
            });
            let Some((id, pos)) = expired else {
                break;
            };
            entities.remove(id);
            let origin = [pos[0], pos[1] + 0.98 / 16., pos[2]];
            for player in players.iter_mut() {
                let dist = crate::sim::distance(player.pos, origin).sqrt();
                if dist > 8. || player.mode == 3 {
                    continue;
                }
                let mut visible = 0;
                // Vanilla samples a 0.6 x 1.8 player bounding box at 3 x 5 x 3 points.
                for ix in 0..3 {
                    for iy in 0..5 {
                        for iz in 0..3 {
                            let point = [
                                player.pos[0] - 0.3 + (0.6 * f64::from(ix) + 0.1) / 2.2,
                                player.pos[1] + 1.8 * f64::from(iy) / 4.6,
                                player.pos[2] - 0.3 + (0.6 * f64::from(iz) + 0.1) / 2.2,
                            ];
                            visible += usize::from(crate::sim::clear_ray(w, point, origin));
                        }
                    }
                }
                let impact = (1. - dist / 8.) * visible as f64 / 45.;
                player.harm((((impact * impact + impact) * 0.5 * 7. * 8.) as i32 + 1) as f32);
                if !player.flying {
                    let delta = [
                        player.pos[0] - origin[0],
                        player.pos[1] + 1.62 - origin[1],
                        player.pos[2] - origin[2],
                    ];
                    let len = delta.iter().map(|v| v * v).sum::<f64>().sqrt();
                    if len > 0. {
                        player.send(crate::net::packets::velocity(
                            player.id,
                            delta.map(|v| v * impact / len),
                        ));
                    }
                }
            }
            let rng = self.random.get_or_insert_with(|| JavaRandom::new(0));
            self.blast_blocks.clear();
            for x in 0..16 {
                for y in 0..16 {
                    for z in 0..16 {
                        if ![x, y, z].iter().any(|&a| a == 0 || a == 15) {
                            continue;
                        }
                        let mut dir = [x, y, z].map(|a| f64::from((a as f32 / 15.) * 2. - 1.));
                        let length = dir.iter().map(|d| d * d).sum::<f64>().sqrt();
                        for d in &mut dir {
                            *d = *d / length * 0.30000001192092896;
                        }
                        let mut at = origin;
                        let mut energy =
                            4. * (0.7 + rng.bits(24) as f32 / (1u32 << 24) as f32 * 0.6);
                        while energy > 0. {
                            if let Ok(h) = u8::try_from(at[1].floor() as i32) {
                                let p = (at[0].floor() as i32, h, at[2].floor() as i32);
                                let id = w.block(p) >> 4;
                                if id != 0 {
                                    energy -=
                                        (RESISTANCE.get(id as usize).copied().unwrap_or(f32::MAX)
                                            + 0.3)
                                            * 0.3;
                                    if energy > 0. {
                                        self.blast_blocks.insert(p);
                                    }
                                }
                            }
                            for j in 0..3 {
                                at[j] += dir[j];
                            }
                            energy -= 0.22500001;
                        }
                    }
                }
            }
            // Sort before consuming random fuse draws so identical room runs agree.
            self.blast_order.clear();
            self.blast_order.extend(self.blast_blocks.drain());
            self.blast_order.sort_unstable();
            for i in 0..self.blast_order.len() {
                let p = self.blast_order[i];
                let state = w.block(p);
                if state >> 4 == 46 {
                    let fuse = self
                        .random
                        .as_mut()
                        .map_or(10, |r| 10 + r.bounded(20) as u8);
                    if entities.insert(devices::primed(p, fuse)).is_err() {
                        self.pending_tnt.push(p);
                    }
                }
                if w.set(p, 0).is_ok() {
                    out.push((p, 0));
                    self.edited(w, p, state, 0);
                }
            }
            let packet = Packet::new(0x27, |b| {
                for v in origin {
                    b.put_f32(v as f32);
                }
                b.put_f32(4.);
                b.put_i32(self.blast_order.len() as i32);
                for &(x, y, z) in &self.blast_order {
                    b.put_i8((x - origin[0] as i32) as i8);
                    b.put_i8((i32::from(y) - origin[1] as i32) as i8);
                    b.put_i8((z - origin[2] as i32) as i8);
                }
                for _ in 0..3 {
                    b.put_f32(0.);
                }
            });
            for player in players.iter() {
                if crate::sim::room::distance(player.pos, origin) < 4096. {
                    player.send(packet.clone());
                }
            }
        }
    }
}
