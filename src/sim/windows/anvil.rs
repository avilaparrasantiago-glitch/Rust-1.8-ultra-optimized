use super::{
    registry::{ENCHANTMENTS, item},
    tags::Tags,
};
use crate::net::packets::Stack;

#[derive(Default, Clone)]
pub(super) struct Repair {
    pub result: Option<Stack>,
    pub cost: i32,
    pub materials: u8,
}

pub(super) fn preview(inputs: &[Option<Stack>; 2], name: Option<&str>, creative: bool) -> Repair {
    calculate(inputs, name, creative).unwrap_or_default()
}
fn calculate(inputs: &[Option<Stack>; 2], name: Option<&str>, creative: bool) -> Option<Repair> {
    let base = inputs[0].as_ref()?;
    let spec = item(base.id);
    let mut result = base.clone();
    let mut tags = Tags::read(base)?;
    let mut penalty = tags.penalty();
    let mut prior = penalty;
    let mut work = 0;
    let mut materials = 0;
    let mut levels = tags.enchantments(base.id == 403);
    if let Some(other) = &inputs[1] {
        let donor = Tags::read(other)?;
        let book = other.id == 403 && !donor.enchantments(true).is_empty();
        prior = prior.saturating_add(donor.penalty());
        penalty = penalty.max(donor.penalty());
        let damageable = spec.durability > 0 && !tags.unbreakable();
        if damageable && other.id == spec.material {
            while materials < other.count && result.damage > 0 {
                let restored = i32::from(result.damage).min(spec.durability / 4);
                result.damage -= restored as i16;
                materials += 1;
            }
            if materials == 0 {
                return None;
            }
            work += i32::from(materials);
        } else {
            if !book {
                if other.id != base.id || !damageable {
                    return None;
                }
                let damage = (i32::from(base.damage) + i32::from(other.damage)
                    - spec.durability
                    - spec.durability * 12 / 100)
                    .max(0);
                if damage < i32::from(base.damage) {
                    result.damage = damage as i16;
                    work += 2;
                }
            }
            for (id, lvl) in donor.enchantments(book) {
                let Some(e) = ENCHANTMENTS.iter().find(|e| e.id == id) else {
                    continue;
                };
                let old = levels.iter().find(|&&(k, _)| k == id).map_or(0, |v| v.1);
                let mut allowed = creative || spec.anvil_mask & (1 << id) != 0;
                for &(existing, _) in &levels {
                    if existing != id && existing < 64 && e.conflicts & (1 << existing) != 0 {
                        work += 1;
                        allowed = false;
                    }
                }
                if !allowed {
                    continue;
                }
                let level = (if old == lvl {
                    lvl.saturating_add(1)
                } else {
                    lvl.max(old)
                })
                .clamp(0, e.ranges.len() as i16);
                let mut multiplier = match e.weight {
                    1 => 8,
                    2 => 4,
                    5 => 2,
                    _ => 1,
                };
                if book {
                    multiplier = (multiplier / 2).max(1);
                }
                work += multiplier * i32::from(level);
                if let Some(entry) = levels.iter_mut().find(|v| v.0 == id) {
                    entry.1 = level;
                } else {
                    levels.push((id, level));
                }
            }
        }
    }
    let renamed = name.is_some_and(|s| {
        if s.trim().is_empty() {
            tags.name().is_some()
        } else {
            tags.name() != Some(s)
        }
    });
    let mut cost = prior.saturating_add(work);
    if renamed {
        tags.rename(name?);
        cost = cost.saturating_add(1);
        if work == 0 {
            cost = cost.min(39);
        }
    }
    if (!renamed && work == 0) || (!creative && cost >= 40) {
        return Some(Repair {
            cost,
            materials,
            result: None,
        });
    }
    tags.set_penalty(penalty.saturating_mul(2).saturating_add(1));
    tags.set_enchants(&levels, base.id == 403);
    tags.apply(&mut result)?;
    Some(Repair {
        result: Some(result),
        cost,
        materials,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_container_repair_on_both_servers() {
        for line in include_str!("../../../FONTS EXTRAS/vectors/T4.1/anvil.txt").lines() {
            let mut fields = line.split_whitespace();
            let [
                prior,
                creative,
                donor,
                rename,
                cost,
                materials,
                damage,
                penalty,
                sharpness,
            ] = std::array::from_fn(|_| fields.next().unwrap().parse::<i32>().unwrap());
            let mut base = Stack {
                id: 276,
                count: 1,
                damage: 900,
                tag: Default::default(),
            };
            let mut tags = Tags::default();
            tags.set_penalty(prior);
            tags.set_enchants(&[(16, 1)], false);
            tags.apply(&mut base).unwrap();
            let right = (donor != 0).then(|| {
                let mut s = Stack {
                    id: donor as i16,
                    count: if donor == 264 { 4 } else { 1 },
                    damage: if donor == 276 { 1100 } else { 0 },
                    tag: Default::default(),
                };
                if donor == 403 {
                    let mut tags = Tags::default();
                    tags.set_enchants(&[(16, 1)], true);
                    tags.apply(&mut s).unwrap();
                }
                s
            });
            let repair = preview(
                &[Some(base), right],
                (rename != 0).then_some("Blade"),
                creative != 0,
            );
            assert_eq!(
                (repair.cost, i32::from(repair.materials)),
                (cost, materials),
                "{line}"
            );
            assert_eq!(
                repair.result.as_ref().map_or(-1, |s| i32::from(s.damage)),
                damage,
                "{line}"
            );
            if let Some(result) = repair.result {
                let t = Tags::read(&result).unwrap();
                assert_eq!(t.penalty(), penalty, "{line}");
                assert_eq!(t.name(), (rename != 0).then_some("Blade"));
                assert_eq!(t.enchantments(false), [(16, sharpness as i16)]);
            }
        }
    }
}
