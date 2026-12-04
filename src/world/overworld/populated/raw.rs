use super::{ColumnPos, Overworld, Population, emission};
use fastnbt::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub(super) struct Raw {
    // A conservative mask of sections containing a light source bright enough
    // to suppress frost. Stale bits after removal only cause an extra search.
    pub(super) bright_sections: u16,
    pub(super) states: Vec<u16>,
    pub(super) biomes: [u8; 256],
    pub(super) tiles: BTreeMap<usize, Value>,
    pub(super) ticks: BTreeMap<usize, (u16, i32)>,
    pub(super) last_used: u64,
    pub(super) heightmap: [u8; 256],
    pub(super) solid_top: [u8; 256],
    // One cutoff per light level. Zero denotes an unobstructed level.
    pub(super) sky: Box<[[u16; 15]; 256]>,
}

/// Speculative owners read the whole halo but change only a few columns.
pub(super) enum ColumnAccess<'a> {
    Live(&'a mut Raw),
    Snapshot {
        base: &'a Raw,
        changed: Option<Box<Raw>>,
    },
}
impl std::ops::Deref for ColumnAccess<'_> {
    type Target = Raw;
    fn deref(&self) -> &Raw {
        match self {
            Self::Live(raw) => raw,
            Self::Snapshot { base, changed } => changed.as_deref().unwrap_or(base),
        }
    }
}
impl std::ops::DerefMut for ColumnAccess<'_> {
    fn deref_mut(&mut self) -> &mut Raw {
        match self {
            Self::Live(raw) => raw,
            Self::Snapshot { base, changed } => {
                changed.get_or_insert_with(|| Box::new((**base).clone()))
            }
        }
    }
}

pub(super) fn opacity(id: u16) -> u8 {
    match id {
        0 | 6 | 31 | 32 | 37..=40 | 50 | 78 | 83 | 106 | 111 | 175 => 0,
        18 | 161 => 1,
        8 | 9 | 79 => 3,
        _ => 15,
    }
}
pub(super) fn material_solid(id: u16) -> bool {
    !matches!(id,0|6|8..=11|31|32|37..=40|50|51|59|78|83|104..=106|111|127|141|142|175)
}
pub(super) fn surface(id: u16) -> bool {
    material_solid(id) && !matches!(id, 18 | 161)
}
impl Raw {
    fn refresh(&mut self, ray: usize, from: usize) {
        let mut cutoffs = [0; 15];
        let mut lost = 0;
        let mut height = None;
        let mut solid = None;
        for y in (0..=from).rev() {
            let id = self.states[y * 256 + ray] >> 4;
            let attenuation = opacity(id);
            if attenuation != 0 {
                height.get_or_insert(y as u8);
                let next = (lost + usize::from(attenuation)).min(15);
                cutoffs[lost..next].fill(y as u16 + 1);
                lost = next;
            }
            if surface(id) {
                solid.get_or_insert(y as u8);
            }
            if lost == 15 && solid.is_some() {
                break;
            }
        }
        self.sky[ray] = cutoffs;
        self.heightmap[ray] = height.unwrap_or(0);
        self.solid_top[ray] = solid.unwrap_or(0);
    }
    pub(super) fn write(&mut self, i: usize, state: u16) {
        if emission(state >> 4) >= 10 {
            self.bright_sections |= 1 << (i >> 12);
        }
        let old = self.states[i] >> 4;
        self.states[i] = state;
        let new = state >> 4;
        let y = i >> 8;
        let ray = i & 255;
        let old_opacity = opacity(old);
        let new_opacity = opacity(new);
        // A new top attenuates the existing light profile. Preserve all lower
        // cutoffs, including translucent leaves and water, without a ray scan.
        if old_opacity == 0 && new_opacity > 0 && y + 1 > usize::from(self.sky[ray][0]) {
            let count = usize::from(new_opacity);
            let levels = &mut self.sky[ray];
            levels.copy_within(..15 - count, count);
            levels[..count].fill(y as u16 + 1);
            self.heightmap[ray] = y as u8;
        } else if old_opacity != new_opacity && y + 1 >= usize::from(self.sky[ray][14]) {
            self.refresh(
                ray,
                y.max(usize::from(self.heightmap[ray]))
                    .max(usize::from(self.solid_top[ray])),
            );
            return;
        }
        if surface(new) {
            self.solid_top[ray] = self.solid_top[ray].max(y as u8);
        } else if surface(old) && y == usize::from(self.solid_top[ray]) {
            self.solid_top[ray] = (0..y)
                .rev()
                .find(|&below| surface(self.states[below * 256 + ray] >> 4))
                .unwrap_or(0) as u8;
        }
    }
}

impl Population {
    pub(super) fn primer_builder(
        provider: Arc<Overworld>,
        missing: &[ColumnPos],
    ) -> impl Fn(ColumnPos) -> Raw + Send + Sync + 'static {
        let region = super::primer_region::PrimerRegion::new(&provider, missing);
        move |pos: ColumnPos| {
            let (states, biomes) = match &region {
                Some(region) => region.primer(&provider, pos),
                None => provider.primer(pos.0, pos.1),
            };
            let highest = states
                .as_chunks::<256>()
                .0
                .iter()
                .rposition(|layer| layer.iter().any(|&s| s != 0))
                .unwrap_or(0);
            let mut col = Raw {
                bright_sections: states.as_chunks::<4096>().0[..=(highest / 16)]
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (i, section)| {
                        if section.iter().any(|s| emission(s >> 4) >= 10) {
                            mask | (1 << i)
                        } else {
                            mask
                        }
                    }),
                states,
                biomes,
                tiles: Default::default(),
                ticks: Default::default(),
                last_used: 0,
                heightmap: [0; 256],
                solid_top: [0; 256],
                sky: Box::new([[0; 15]; 256]),
            };
            for ray in 0..256 {
                col.refresh(ray, highest);
            }
            col
        }
    }
}
