use super::{
    registry::{ENCHANTMENTS, item},
    tags::Tags,
};
use crate::{
    net::packets::Stack,
    world::{
        JavaRandom,
        arena::{BlockPos, World},
    },
};

#[derive(Clone)]
pub(super) struct Offer {
    pub cost: i32,
    pub clue: i16,
    pub list: Vec<(u8, i16)>,
}
impl Default for Offer {
    fn default() -> Self {
        Self {
            cost: 0,
            clue: -1,
            list: Vec::new(),
        }
    }
}

pub(super) fn shelves(world: &World, (x, y, z): BlockPos) -> i32 {
    let block = |dx, dy, dz| {
        y.checked_add(dy)
            .map_or(0, |h| world.block((x + dx, h, z + dz)) >> 4)
    };
    let mut shelves = 0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            if (dx == 0 && dz == 0) || block(dx, 0, dz) != 0 || block(dx, 1, dz) != 0 {
                continue;
            }
            for dy in [0, 1] {
                shelves += i32::from(block(2 * dx, dy, 2 * dz) == 47);
                if dx != 0 && dz != 0 {
                    shelves += i32::from(block(2 * dx, dy, dz) == 47)
                        + i32::from(block(dx, dy, 2 * dz) == 47);
                }
            }
        }
    }
    shelves.min(15)
}

pub(super) fn offers(stack: Option<&Stack>, seed: i32, shelves: i32) -> [Offer; 3] {
    let mut offers = <[Offer; 3]>::default();
    let Some(s) = stack else { return offers };
    let spec = item(s.id);
    if spec.enchantability == 0 || Tags::read(s).is_none_or(|t| t.enchanted()) {
        return offers;
    }
    let mut costs = JavaRandom::new(seed.into());
    for (slot, offer) in offers.iter_mut().enumerate() {
        let base = 1 + costs.bounded(8) + (shelves >> 1) + costs.bounded(shelves + 1);
        let cost = match slot {
            0 => (base / 3).max(1),
            1 => base * 2 / 3 + 1,
            _ => base.max(shelves * 2),
        };
        if cost <= slot as i32 {
            continue;
        }
        let mut r = JavaRandom::new(seed.wrapping_add(slot as i32).into());
        let bound = 1 + spec.enchantability / 4;
        let base = cost + 1 + r.bounded(bound) + r.bounded(bound);
        let float = |r: &mut JavaRandom| r.bits(24) as f32 / 16_777_216.;
        let modifier = (float(&mut r) + float(&mut r) - 1.) * 0.15;
        let mut level = ((base as f32 * (1. + modifier) + 0.5) as i32).max(1);
        let mut candidates: Vec<_> = ENCHANTMENTS
            .iter()
            .filter(|e| spec.table_mask & (1 << e.id) != 0)
            .filter_map(|e| {
                e.ranges
                    .iter()
                    .rposition(|&(lo, hi)| (lo..=hi).contains(&level))
                    .map(|i| (e, i as i16 + 1))
            })
            .collect();
        // Java 8 HashMap traverses integer keys by bucket, preserving insertion order within each bucket.
        let buckets = if candidates.len() > 24 {
            64
        } else if candidates.len() > 12 {
            32
        } else {
            16
        };
        candidates.sort_by_key(|(e, _)| e.id & (buckets - 1));
        offer.cost = cost;
        if candidates.is_empty() {
            continue;
        }
        loop {
            if !candidates.is_empty() {
                let mut draw = r.bounded(candidates.iter().map(|(e, _)| e.weight).sum());
                if let Some(&(e, lvl)) = candidates.iter().find(|(e, _)| {
                    draw -= e.weight;
                    draw < 0
                }) {
                    offer.list.push((e.id, lvl));
                    candidates.retain(|(other, _)| e.conflicts & (1 << other.id) == 0);
                }
            }
            if r.bounded(50) > level {
                break;
            }
            // The first continuation tests the original modified level.
            level >>= 1;
        }
        if s.id == 340 && offer.list.len() > 1 {
            offer
                .list
                .remove(r.bounded(offer.list.len() as i32) as usize);
        }
        if !offer.list.is_empty() {
            let (id, lvl) = offer.list[r.bounded(offer.list.len() as i32) as usize];
            offer.clue = i16::from(id) | (lvl << 8);
        }
    }
    offers
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelves_need_clear_lower_and_upper_gaps() {
        use crate::world::arena::Template;
        let mut world = World::new("table".into(), std::sync::Arc::new(Template::flat(0)));
        let pos = (8, 10, 8);
        for x in 6i32..=10 {
            for z in 6i32..=10 {
                if (x - 8).abs().max((z - 8).abs()) == 2 {
                    world.set((x, 10, z), 47 << 4).unwrap();
                }
            }
        }
        assert_eq!(shelves(&world, pos), 15);
        world.set((9, 11, 9), 1 << 4).unwrap();
        assert_eq!(shelves(&world, pos), 13);
        world.set((9, 10, 8), 1 << 4).unwrap();
        assert_eq!(shelves(&world, pos), 12);
        world.set((6, 11, 8), 47 << 4).unwrap();
        assert_eq!(shelves(&world, pos), 13);
    }
    #[test]
    fn matches_both_official_servers() {
        for line in include_str!("../../../FONTS EXTRAS/vectors/T4.1/offers.txt").lines() {
            let mut fields = line.split_whitespace();
            let [id, seed, shelves, slot, cost, clue] =
                std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
            let item = Stack {
                id: id as i16,
                count: 1,
                damage: 0,
                tag: Default::default(),
            };
            let all = offers(Some(&item), seed, shelves);
            let result = &all[slot as usize];
            let expected: Vec<_> = fields
                .map(|v| {
                    let (id, lvl) = v.split_once(':').unwrap();
                    (id.parse().unwrap(), lvl.parse().unwrap())
                })
                .collect();
            assert_eq!(
                (result.cost, i32::from(result.clue), &result.list),
                (cost, clue, &expected),
                "{line}"
            );
        }
    }
}
