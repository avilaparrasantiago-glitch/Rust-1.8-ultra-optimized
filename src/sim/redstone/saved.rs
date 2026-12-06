use super::*;
use crate::{
    net::packets::Stack,
    world::{
        JavaRandom,
        arena::{Column, ColumnPos},
    },
};
use fastnbt::Value;
fn named_item(name: &str) -> Option<i16> {
    static IDS: std::sync::OnceLock<HashMap<&str, i16>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        include_str!("../../../FONTS EXTRAS/vectors/T4.2/items.txt")
            .lines()
            .filter_map(|row| {
                let mut fields = row.split_whitespace();
                let id = fields.next()?.parse().ok()?;
                Some((fields.next()?, id))
            })
            .collect()
    })
    .get(name)
    .copied()
}

fn container_items(
    tag: &std::collections::HashMap<String, Value>,
    size: usize,
) -> Vec<Option<Stack>> {
    let mut slots = vec![None; size];
    if let Some(Value::List(list)) = tag.get("Items") {
        for item in list {
            let Value::Compound(fields) = item else {
                continue;
            };
            let Some(Value::Byte(i)) = fields.get("Slot") else {
                continue;
            };
            let Some(slot) = slots.get_mut(*i as usize) else {
                continue;
            };
            let id = match fields.get("id") {
                Some(Value::Short(id)) => *id,
                Some(Value::String(name)) => {
                    let Some(id) = named_item(name) else {
                        continue;
                    };
                    id
                }
                _ => continue,
            };
            let Some(Value::Byte(count)) = fields.get("Count") else {
                continue;
            };
            if *count <= 0 {
                continue;
            }
            let damage = match fields.get("Damage") {
                Some(Value::Short(n)) => *n,
                _ => 0,
            };
            let tag = fields
                .get("tag")
                .and_then(|tag| fastnbt::to_bytes(tag).ok())
                .unwrap_or_default()
                .into();
            *slot = Some(Stack {
                id,
                count: *count as u8,
                damage,
                tag,
            });
        }
    }
    slots
}

impl Circuit {
    pub(crate) fn snapshot(&self, tick: u64) -> SavedCircuit {
        SavedCircuit {
            tick,
            inventories: self.storage.iter().map(|(p, s)| (*p, s.clone())).collect(),
            analog: self.analog.iter().map(|(p, s)| (*p, *s)).collect(),
            moving: self.moving.iter().map(|(p, s)| (*p, *s)).collect(),
            hoppers: self.hoppers.clone(),
            sensors: self.sensors.clone(),
            toggles: self.toggles.clone(),
            scheduled: self
                .events
                .iter()
                .map(|r| &r.0)
                .chain(&self.sleeping)
                .filter(|e| self.pending.get(&(e.pos, e.id)) == Some(&e.order))
                .copied()
                .collect(),
            queue: self.queue.clone(),
        }
    }

    pub(crate) fn load(w: &World, saved: Option<SavedCircuit>, seed: i64) -> Self {
        let mut c = Self {
            random: Some(JavaRandom::new(seed)),
            ..Self::default()
        };
        if let Some(s) = saved {
            c.storage
                .extend(s.inventories.into_iter().filter(|(p, items)| {
                    let size = slots(w.block(*p) >> 4);
                    (size == items.len() || !w.contains((p.0 >> 4, p.2 >> 4)))
                        && matches!(items.len(), 5 | 9 | 27)
                }));
            c.analog.extend(s.analog);
            c.moving.extend(s.moving);
            c.hoppers = s.hoppers;
            c.sensors = s.sensors;
            c.toggles = s.toggles;
            for e in s.scheduled {
                c.order = c.order.max(e.order);
                c.pending.insert((e.pos, e.id), e.order);
                c.events.push(Reverse(e));
            }
            for p in s.queue {
                c.enqueue(p);
            }
        }
        for (&pos, col) in &w.template.columns {
            c.discover(pos, col);
        }
        for edits in w.edits.values() {
            for &p in edits.keys() {
                c.enqueue(p);
            }
        }
        c.fullness
            .extend(c.storage.iter().map(|(p, s)| (*p, devices::fullness(s))));
        c
    }

    pub(crate) fn discover(&mut self, pos: ColumnPos, col: &Column) {
        let component = |state: u16| matches!(state>>4,23|25|27..=29|33|36|46|55|64|69..=72|75..=77|93..=94|96|107|123..=124|131..=132|143|146..=151|154|157..=158|167|178|183..=187|193..=197);
        let mut tiles = false;
        for (&y, section) in &col.sections {
            if !section
                .palette
                .iter()
                .any(|&s| component(s) || slots(s >> 4) > 0)
            {
                continue;
            }
            tiles |= section.palette.iter().any(|s| slots(s >> 4) > 0);
            for i in 0..4096 {
                if component(section.state(i)) {
                    self.enqueue((
                        pos.0 * 16 + (i & 15) as i32,
                        y * 16 + (i >> 8) as u8,
                        pos.1 * 16 + ((i >> 4) & 15) as i32,
                    ));
                }
            }
        }
        if tiles
            && !col.nbt.is_empty()
            && let Ok(Value::Compound(mut root)) = fastnbt::from_bytes(&col.nbt)
            && let Some(Value::Compound(mut level)) = root.remove("Level")
            && let Some(Value::List(tiles)) = level.remove("TileEntities")
        {
            for tile in tiles {
                let Value::Compound(tag) = tile else { continue };
                let (Some(Value::Int(x)), Some(Value::Int(y)), Some(Value::Int(z))) =
                    (tag.get("x"), tag.get("y"), tag.get("z"))
                else {
                    continue;
                };
                let Ok(y) = u8::try_from(*y) else { continue };
                if (*x >> 4, *z >> 4) != pos {
                    continue;
                }
                let Some(section) = col.sections.get(&(y >> 4)) else {
                    continue;
                };
                let index =
                    ((y as usize & 15) << 8) | ((*z as usize & 15) << 4) | (*x as usize & 15);
                let n = slots(section.state(index) >> 4);
                if n > 0 {
                    let p = (*x, y, *z);
                    let s = self
                        .storage
                        .entry(p)
                        .or_insert_with(|| container_items(&tag, n));
                    self.fullness.insert(p, devices::fullness(s));
                }
            }
        }
    }
}
