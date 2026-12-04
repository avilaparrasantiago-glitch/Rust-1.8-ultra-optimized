use super::*;

impl<'a> Neighbors<'a> {
    #[cfg(test)]
    pub(super) fn new(raw: &'a mut HashMap<ColumnPos, Raw>, owner: ColumnPos) -> Self {
        Self::window(raw, owner, false)
    }

    pub(super) fn window(
        raw: &'a mut HashMap<ColumnPos, Raw>,
        owner: ColumnPos,
        speculative: bool,
    ) -> Self {
        let origin = (owner.0 - 1, owner.1 - 1);
        let keys: [ColumnPos; 16] =
            std::array::from_fn(|n| (origin.0 + (n / 4) as i32, origin.1 + (n % 4) as i32));
        let columns = raw.get_disjoint_mut(keys.each_ref()).map(|slot| {
            slot.map(|base| {
                if speculative {
                    raw::ColumnAccess::Snapshot {
                        base,
                        changed: None,
                    }
                } else {
                    raw::ColumnAccess::Live(base)
                }
            })
        });
        Self {
            ore_plan: None,
            origin,
            columns,
            dirty: Default::default(),
            outside: Cell::new(false),
        }
    }
    pub(super) fn slot(&self, (x, z): ColumnPos) -> Option<usize> {
        let (dx, dz) = (
            x.wrapping_sub(self.origin.0) as usize,
            z.wrapping_sub(self.origin.1) as usize,
        );
        if dx < 4 && dz < 4 {
            Some(dx * 4 + dz)
        } else {
            None
        }
    }
    pub(super) fn get(&self, pos: ColumnPos) -> Option<&Raw> {
        self.columns[self.slot(pos)?].as_deref()
    }
    fn get_mut(&mut self, pos: ColumnPos) -> Option<&mut Raw> {
        let slot = self.slot(pos)?;
        self.columns[slot].as_deref_mut()
    }

    // Only block light >= 10 affects snow and ice. An emitter can reach the
    // target from at most five steps away, including across chunk boundaries.
    fn warm_light(&self, pos: Pos) -> bool {
        let [x, y, z] = pos;
        let sections =
            (u16::MAX << ((y - 5).max(0) >> 4)) & (u16::MAX >> (15 - ((y + 5).min(255) >> 4)));
        if !((x - 5) >> 4..=(x + 5) >> 4).any(|cx| {
            ((z - 5) >> 4..=(z + 5) >> 4).any(|cz| {
                self.get((cx, cz))
                    .is_some_and(|raw| raw.bright_sections & sections != 0)
            })
        }) {
            return false;
        }
        let mut pending = vec![(pos, 10u8)];
        let mut visited = HashMap::from([(pos, 10u8)]);
        while let Some(([x, y, z], needed)) = pending.pop() {
            let id = self.state([x, y, z]) >> 4;
            if emission(id) >= needed {
                return true;
            }
            let next = needed + crate::world::overworld::climate::block_properties(id)[0].max(1);
            if next > 15 {
                continue;
            }
            for p in [
                [x - 1, y, z],
                [x + 1, y, z],
                [x, y - 1, z],
                [x, y + 1, z],
                [x, y, z - 1],
                [x, y, z + 1],
            ] {
                if (0..256).contains(&p[1]) && visited.get(&p).is_none_or(|&old| next < old) {
                    visited.insert(p, next);
                    pending.push((p, next));
                }
            }
        }
        false
    }

    pub(super) fn surface_weather(&mut self, (cx, cz): ColumnPos) {
        for x in cx * 16 + 8..cx * 16 + 24 {
            for z in cz * 16 + 8..cz * 16 + 24 {
                let Some(biome) = self.loaded_biome(x, z) else {
                    continue;
                };
                let mut y = self.height(x, z);
                while y > 0 {
                    let block = [x, y - 1, z];
                    if crate::world::overworld::climate::block_properties(self.state(block) >> 4)[2]
                        & 4
                        != 0
                    {
                        break;
                    }
                    y -= 1;
                }
                let below = [x, y - 1, z];
                if self.can_freeze(below) {
                    self.set_state(below, 79 << 4);
                }
                let pos = [x, y, z];
                if y >= 256
                    || self.state(pos) != 0
                    || crate::world::overworld::climate::temperature(biome, pos) > 0.15
                {
                    continue;
                }
                let support = self.state(below);
                let holds_snow = match support >> 4 {
                    78 => support & 7 == 7,
                    id => crate::world::overworld::climate::block_properties(id)[2] & 1 != 0,
                };
                if holds_snow && !self.warm_light(pos) {
                    self.set_state(pos, 78 << 4);
                }
            }
        }
    }
}
impl LakeWorld for Neighbors<'_> {
    fn state(&self, p: Pos) -> u16 {
        if !(0..256).contains(&p[1]) {
            return 0;
        }
        match self.get(column(p)) {
            Some(c) => c.states[index(p)],
            None => {
                self.outside.set(true);
                0
            }
        }
    }
    fn set_state(&mut self, p: Pos, s: u16) {
        if !(0..256).contains(&p[1]) {
            return;
        }
        let pos = column(p);
        let Some(slot) = self.slot(pos) else {
            self.outside.set(true);
            return;
        };
        let Some(c) = self.columns[slot].as_deref_mut() else {
            self.outside.set(true);
            return;
        };
        let i = index(p);
        if c.states[i] != s {
            if c.states[i] >> 4 != s >> 4 {
                c.tiles.remove(&i);
                c.ticks.remove(&i);
            }
            self.dirty[slot].mark(i);
            c.write(i, s);
        }
    }
    fn solid(&self, p: Pos) -> bool {
        material_solid(self.state(p) >> 4)
    }
    fn liquid(&self, p: Pos) -> bool {
        matches!(self.state(p) >> 4, 8..=11)
    }
    fn skylight(&self, [x, y, z]: Pos) -> u8 {
        let p = [x, 0, z];
        if let Some(c) = self.get(column(p)) {
            let y = y.max(0);
            c.sky[index(p)]
                .iter()
                .filter(|&&h| i32::from(h) <= y)
                .count() as u8
        } else {
            self.outside.set(true);
            15
        }
    }
    fn mycelium_surface(&self, p: Pos) -> bool {
        self.get(column(p))
            .is_some_and(|c| matches!(c.biomes[index([p[0], 0, p[2]])], 14 | 15))
    }
    fn can_freeze(&self, p: Pos) -> bool {
        matches!(self.state(p), 128 | 144)
            && self.get(column(p)).is_some_and(|c| {
                crate::world::overworld::climate::temperature(c.biomes[index([p[0], 0, p[2]])], p)
                    <= 0.15
            })
            && !self.warm_light(p)
    }
}
impl DungeonWorld for Neighbors<'_> {
    fn loaded_biome(&self, x: i32, z: i32) -> Option<u8> {
        self.get((x >> 4, z >> 4))
            .map(|c| c.biomes[index([x, 0, z])])
    }
    fn full_block(&self, p: Pos) -> bool {
        PlantWorld::full_block(self, p)
    }
    fn set_tile(&mut self, p: Pos, nbt: Value) {
        if let Some(slot) = self.slot(column(p))
            && let Some(c) = self.columns[slot].as_deref_mut()
        {
            c.tiles.insert(index(p), nbt);
            self.dirty[slot].mark(index(p));
        }
    }
}
impl PlantWorld for Neighbors<'_> {
    fn combined_light(&self, p: Pos) -> u8 {
        self.skylight(p)
    }
    fn full_block(&self, p: Pos) -> bool {
        self.solid(p)
            && !matches!(
                self.state(p) >> 4,
                44 | 52 | 53 | 54 | 60 | 81 | 85 | 96 | 101 | 102 | 109 | 128 | 134
                    ..=136 | 139 | 156 | 163 | 164 | 171 | 182
            )
    }
}
impl DecorationWorld for Neighbors<'_> {
    fn place_ores(&mut self, random: &mut JavaRandom, chunk: [i32; 2]) {
        if let Some(plan) = self.ore_plan
            && plan.apply(self, random)
        {
            return;
        }
        let highest = self
            .columns
            .iter()
            .flatten()
            .flat_map(|col| col.solid_top.iter())
            .copied()
            .max()
            .unwrap_or(0);
        crate::world::overworld::ores::populate_ores(
            random,
            chunk,
            i32::from(highest),
            |pos, ore| self.replace_stone(pos, ore),
        );
    }

    fn replace_stone(&mut self, p: Pos, ore: u16) {
        if !(0..256).contains(&p[1]) {
            return;
        }
        let Some(slot) = self.slot(column(p)) else {
            self.outside.set(true);
            return;
        };
        let Some(c) = self.columns[slot].as_deref_mut() else {
            self.outside.set(true);
            return;
        };
        let i = index(p);
        if c.states[i] >> 4 == 1 && c.states[i] != ore {
            // Stone, its variants, and all DEFAULT ore replacements are opaque
            // solid blocks with neither tile entities nor scheduled fluid ticks.
            c.states[i] = ore;
            self.dirty[slot].mark(i);
        }
    }

    fn top_solid_or_liquid(&self, x: i32, z: i32) -> i32 {
        let p = [x, 0, z];
        if let Some(c) = self.get(column(p)) {
            let ray = index(p);
            let top = c.solid_top[ray];
            i32::from(top) + i32::from(top != 0 || surface(c.states[ray] >> 4))
        } else {
            self.outside.set(true);
            0
        }
    }
}
impl BiomeWorld for Neighbors<'_> {
    fn height(&self, x: i32, z: i32) -> i32 {
        let p = [x, 0, z];
        if let Some(c) = self.get(column(p)) {
            let ray = index(p);
            let top = c.heightmap[ray];
            i32::from(top) + i32::from(top != 0 || opacity(c.states[ray] >> 4) != 0)
        } else {
            self.outside.set(true);
            0
        }
    }
    fn tick_spring(&mut self, p: Pos, fluid: u16, _: &mut JavaRandom) {
        let delay = if fluid == 8 { 5 } else { 30 };
        let [x, y, z] = p;
        self.set_state(p, (fluid + 1) << 4);
        for dest in [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]] {
            if self.state(dest) == 0 {
                self.set_state(dest, (fluid << 4) | if fluid == 8 { 1 } else { 2 });
                if let Some(c) = self.get_mut(column(dest)) {
                    c.ticks.insert(index(dest), (fluid, delay));
                }
            }
        }
    }
}
