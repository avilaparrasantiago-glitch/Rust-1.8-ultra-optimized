use super::Player;
use crate::net::wire::WriteWire;
use bytes::BufMut;

impl Player {
    pub(crate) fn add_xp(&mut self, points: i32) {
        let total = self.xp.saturating_add(points).max(0);
        if let Some(bar) = &mut self.xp_bar_points {
            *bar = (*bar + f64::from(total - self.xp)).clamp(0., f64::from(i32::MAX));
        }
        self.xp = total;
        self.send_xp();
    }

    pub(super) fn spend_levels(&mut self, cost: i32) {
        let level = self.level();
        let next = (level - cost).max(0);
        let progress = (self.bar_points() - xp_for_level(level))
            / (xp_for_level(level + 1) - xp_for_level(level));
        if cost > level {
            self.xp = 0;
            self.xp_bar_points = None;
        } else {
            // Container costs change the level and preserve fractional progress and lifetime XP.
            self.xp_bar_points =
                Some(xp_for_level(next) + progress * (xp_for_level(next + 1) - xp_for_level(next)));
        }
        self.send_xp();
    }

    pub(crate) fn send_xp(&self) {
        let level = self.level();
        let progress = ((self.bar_points() - xp_for_level(level))
            / (xp_for_level(level + 1) - xp_for_level(level))) as f32;
        self.send(crate::net::wire::Packet::new(0x1f, |w| {
            w.put_f32(progress);
            w.var(level);
            w.var(self.xp);
        }));
    }

    fn bar_points(&self) -> f64 {
        self.xp_bar_points.unwrap_or(f64::from(self.xp))
    }

    pub fn level(&self) -> i32 {
        let xp = self.bar_points();
        if xp < 352. {
            ((xp + 9.).sqrt() - 3.).floor() as i32
        } else if xp < 1507. {
            ((40.5 + (40.5_f64.powi(2) - 10. * (360. - xp)).sqrt()) / 5.).floor() as i32
        } else {
            ((162.5 + (162.5_f64.powi(2) - 18. * (2220. - xp)).sqrt()) / 9.).floor() as i32
        }
    }
}
fn xp_for_level(l: i32) -> f64 {
    let l = l as f64;
    if l <= 16. {
        l * l + 6. * l
    } else if l <= 31. {
        2.5 * l * l - 40.5 * l + 360.
    } else {
        4.5 * l * l - 162.5 * l + 2220.
    }
}
