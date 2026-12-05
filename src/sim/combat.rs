use super::{
    drops,
    room::{Player, Room, distance, solid},
};
use crate::{ net::packets as p, net::wire::Packet, world::arena::World };
use bytes::BufMut;

impl Player {
    pub fn harm(&mut self, amount: f32) {
        if amount <= 0. {
            return;
        }
        if self.hp <= 0.
            || matches!(self.mode, 1 | 3)
            || (self.last_hit != 0 && self.age.saturating_sub(self.last_hit) < 10)
        {
            return;
        }
        self.last_hit = self.age.max(1);
        self.hp = (self.hp - amount).max(0.);
        self.send(p::health(self.hp, 20, 5.));
        if self.hp == 0. {
            self.deaths = self.deaths.saturating_add(1);
        }
    }
}

impl Room {
    pub(super) fn attack(&mut self, i: usize, id: i32) {
        let Some(j) = self.players.iter().position(|a| a.id == id) else {
            return;
        };
        let a = &self.players[i];
        let b = &self.players[j];
        if i == j
            || a.hp <= 0.
            || a.mode == 3
            || b.hp <= 0.
            || matches!(b.mode, 1 | 3)
            || distance(a.pos, b.pos) > 16.
            || !line_clear(&self.world, a.pos, b.pos)
        {
            return;
        }
        let dx = b.pos[0] - a.pos[0];
        let dz = b.pos[2] - a.pos[2];
        let d = dx.hypot(dz).max(0.001);
        let k = if a.sprint { 0.8 } else { 0.4 };
        let crit = a.fall > 0. && !a.ground && !a.flying;
        let dmg = match a.inv.slots[36 + usize::from(a.inv.held)].as_ref().map(|s| s.id) {
            Some(276) => 8.,
            Some(267) => 7.,
            Some(272) => 6.,
            Some(268 | 283) => 5.,
            _ => 1.,
        };
        let before = b.hp;
        let b = &mut self.players[j];
        b.harm(if crit { dmg * 1.5 } else { dmg });
        if b.hp < before {
            b.send(p::velocity(id, [dx / d * k, 0.4, dz / d * k]));
            let dead = b.hp == 0.;
            self.players[i].sprint = false;
            if dead {
                drops::drop_xp(&mut self.entities, &mut self.players[j]);
                self.players[i].kills += 1;
                self.notify_script(i, "kill", 0);
                self.notify_script(j, "death", 0);
            }
            self.broadcast(Packet::new(0x1a, |w| {
                w.put_i32(id);
                w.put_u8(if dead { 3 } else { 2 });
            }));
        }
    }
}

pub(super) fn line_clear(w: &World, a: [f64; 3], b: [f64; 3]) -> bool {
    clear_ray(w, [a[0], a[1] + 1.5, a[2]], [b[0], b[1] + 1.5, b[2]])
}

pub(crate) fn clear_ray(w: &World, a: [f64; 3], b: [f64; 3]) -> bool {
    let steps = (distance(a, b).sqrt() * 2.).ceil() as usize;
    (1..steps).all(|i| {
        let t = i as f64 / steps as f64;
        !solid(
            w,
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ],
        )
    })
}
