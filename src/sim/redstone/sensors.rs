use super::*;
use crate::sim::{
    Player,
    entities::{EntityArena, EntityKind},
};

impl Circuit {
    pub(crate) fn sample(
        &mut self,
        w: &mut World,
        clock: (u64, i64, bool, i32),
        players: &[Player],
        entities: &EntityArena,
        active: impl Fn(BlockPos) -> bool,
        out: &mut Vec<(BlockPos, u16)>,
    ) {
        let (tick, time, rain, dimension) = clock;
        for i in 0..self.sensors.len() {
            let (p, next) = self.sensors[i];
            if !active(p) || tick < next {
                continue;
            }
            let state = w.block(p);
            let id = state >> 4;
            if matches!(id, 151 | 178) {
                if dimension != 0 || !tick.is_multiple_of(20) {
                    continue;
                }
                let sky = if (u16::from(p.1) + 1..=255)
                    .any(|h| registry::conductor(w.block((p.0, h as u8, p.2)) >> 4))
                {
                    0
                } else {
                    15
                };
                let value = daylight_signal(time, sky, rain, id == 178);
                self.write(w, p, id << 4 | value, out);
                continue;
            }
            if id == 146 {
                let viewers = players
                    .iter()
                    .filter(|a| {
                        matches!(a.window,Some(crate::sim::Window::Container(q,146)) if q==p)
                            && a.mode != 3
                    })
                    .count()
                    .min(15) as u16;
                if self.chest_users.get(&p).copied().unwrap_or(0) != viewers {
                    self.chest_users.insert(p, viewers);
                    self.changed(p);
                    if let Some(q) = at(p, OFFSETS[0]) {
                        self.changed(q);
                    }
                }
                continue;
            }
            if id == 28 {
                let present = entities.iter().any(|(_, e)| {
                    matches!(e.kind, EntityKind::Object { kind: 10, .. })
                        && (e.position[0] - f64::from(p.0) - 0.5).abs() < 0.8
                        && (e.position[2] - f64::from(p.2) - 0.5).abs() < 0.8
                        && e.position[1] >= f64::from(p.1) - 0.7
                        && e.position[1] < f64::from(p.1) + 0.8
                });
                self.write(w, p, (state & !8) | (u16::from(present) * 8), out);
                if present {
                    self.sensors[i].1 = tick + 20;
                }
                continue;
            }
            let overlap = |pos: [f64; 3], radius: f64, height: f64| {
                let margin = if id == 132 { 0. } else { 0.125 };
                pos[0] + radius > f64::from(p.0) + margin
                    && pos[0] - radius < f64::from(p.0) + 1. - margin
                    && pos[2] + radius > f64::from(p.2) + margin
                    && pos[2] - radius < f64::from(p.2) + 1. - margin
                    && pos[1] < f64::from(p.1) + 0.25
                    && pos[1] + height > f64::from(p.1)
            };
            let players_here = players
                .iter()
                .filter(|a| a.mode != 3 && a.hp > 0. && overlap(a.pos, 0.3, 1.8))
                .count();
            let count = players_here
                + entities
                    .iter()
                    .filter(|(_, e)| {
                        let living =
                            matches!(e.kind, EntityKind::Mob { .. } | EntityKind::Villager { .. });
                        (id != 70 || living)
                            && overlap(
                                e.position,
                                if living { 0.3 } else { 0.125 },
                                if living { 1.8 } else { 0.25 },
                            )
                    })
                    .count();
            let value = match id {
                70 | 72 => u16::from(count > 0),
                147 => count.min(15) as u16,
                148 => count.min(150).div_ceil(10) as u16,
                132 => (state & 14) | u16::from(count > 0),
                _ => continue,
            };
            self.write(w, p, id << 4 | value, out);
            if count != 0 {
                self.sensors[i].1 = tick + if matches!(id, 70 | 72) { 20 } else { 10 };
            }
        }
    }

    pub(super) fn hook(
        &mut self,
        w: &mut World,
        p: BlockPos,
        s: u16,
        out: &mut Vec<(BlockPos, u16)>,
    ) {
        // Hook metadata encodes S,W,N,E, from the mounting block toward the string.
        let face = FRONT[((s + 2) & 3) as usize];
        let mut q = p;
        let mut length = 0;
        let mut tripped = false;
        for n in 1..=41 {
            let Some(next) = at(q, OFFSETS[face]) else {
                break;
            };
            q = next;
            let block = w.block(q);
            match block >> 4 {
                131 => {
                    if n > 1 && (block & 3) == ((s + 2) & 3) {
                        length = n;
                    }
                    break;
                }
                132 => {
                    if block & 8 == 0 && block & 1 != 0 {
                        tripped = true;
                    }
                }
                _ => break,
            }
        }
        let flags = if length > 0 {
            4 | (u16::from(tripped) * 8)
        } else {
            0
        };
        self.write(w, p, (s & !12) | flags, out);
        if length > 0 {
            self.write(w, q, (w.block(q) & !12) | flags, out);
        }
        let mut strand = p;
        for _ in 1..=41 {
            let Some(next) = at(strand, OFFSETS[face]) else {
                break;
            };
            strand = next;
            let block = w.block(strand);
            if block >> 4 != 132 {
                break;
            }
            self.write(w, strand, (block & !4) | (flags & 4), out);
        }
    }

    pub(super) fn notify_hooks(&mut self, w: &World, p: BlockPos) {
        for dir in &OFFSETS[2..] {
            let mut q = p;
            for _ in 0..41 {
                let Some(next) = at(q, *dir) else {
                    break;
                };
                q = next;
                match w.block(q) >> 4 {
                    132 => continue,
                    131 => self.enqueue(q),
                    _ => {}
                }
                break;
            }
        }
    }

    pub(super) fn rail(&self, w: &World, p: BlockPos, s: u16) -> bool {
        if self.power(w, p) > 0 {
            return true;
        }
        [false, true].into_iter().any(|forward| {
            let mut pos = p;
            let mut shape = s & 7;
            for _ in 0..8 {
                let (dx, dy, dz) = match (shape, forward) {
                    (0, true) => (0, 0, 1),
                    (0, false) => (0, 0, -1),
                    (1, true) => (-1, 0, 0),
                    (1, false) => (1, 0, 0),
                    (2, true) => (-1, 0, 0),
                    (2, false) => (1, 1, 0),
                    (3, true) => (-1, 1, 0),
                    (3, false) => (1, 0, 0),
                    (4, true) => (0, 0, 1),
                    (4, false) => (0, 1, -1),
                    (5, true) => (0, 1, 1),
                    (5, false) => (0, 0, -1),
                    _ => return false,
                };
                let Some(q) = at(pos, (dx, dy, dz)) else {
                    return false;
                };
                let compatible = |r| {
                    let v = w.block(r);
                    v >> 4 == s >> 4
                        && v & 8 != 0
                        && (if dx != 0 {
                            matches!(v & 7, 1..=3)
                        } else {
                            matches!(v & 7, 0 | 4 | 5)
                        })
                };
                pos = if compatible(q) {
                    q
                } else if dy == 0
                    && let Some(lower) = at(q, OFFSETS[0])
                    && compatible(lower)
                {
                    lower
                } else {
                    return false;
                };
                if self.power(w, pos) > 0 {
                    return true;
                }
                shape = w.block(pos) & 7;
            }
            false
        })
    }
}

// MathHelper.cos indexes the server's 65536-entry sine table.
fn table_cos(angle: f32) -> f32 {
    let index = ((angle * 10430.378 + 16384.) as i32 & 65535) as f64;
    (index * std::f64::consts::TAU / 65536.).sin() as f32
}

pub(super) fn daylight_signal(time: i64, sky: i32, rain: bool, inverted: bool) -> u16 {
    let phase = ((time.rem_euclid(24000) as f32 + 1.) / 24000. - 0.25).rem_euclid(1.);
    let eased = 1. - (((f64::from(phase) * std::f64::consts::PI).cos() + 1.) * 0.5) as f32;
    let angle = (phase + (eased - phase) / 3.) * std::f32::consts::TAU;
    let brightness =
        (table_cos(angle) * 2. + 0.5).clamp(0., 1.) * (if rain { 1. - 5. / 16. } else { 1. });
    let sky = sky - ((1. - brightness) * 11.) as i32;
    let noon = if angle < std::f32::consts::PI {
        0.
    } else {
        std::f32::consts::TAU
    };
    let normal = (sky as f32 * table_cos(angle + (noon - angle) * 0.2))
        .round()
        .clamp(0., 15.) as u16;
    if inverted { 15 - normal } else { normal }
}
