use crate::world::arena::{Column, Section};
use std::{collections::BTreeMap, sync::OnceLock};

fn attenuate(level: u8, state: u16) -> u8 {
    match state >> 4 {
        0 | 111 => level,
        8 | 9 | 79 => level.saturating_sub(3),
        18 => level.saturating_sub(1),
        _ => 0,
    }
}

fn write_sky(blocks: &[u16], sky: &mut [u8; 256], plane: &mut [u8; 2048]) {
    for (layer, row) in blocks.rchunks_exact(256).zip(plane.rchunks_exact_mut(128)) {
        if sky.iter().all(|&level| level == 0) {
            break;
        }
        for ((pair, levels), byte) in layer
            .as_chunks::<2>()
            .0
            .iter()
            .zip(sky.as_chunks_mut::<2>().0)
            .zip(row)
        {
            levels[0] = attenuate(levels[0], pair[0]);
            levels[1] = attenuate(levels[1], pair[1]);
            *byte = levels[0] | (levels[1] << 4);
        }
    }
}

pub(crate) fn pack(states: &[u16], biomes: [u8; 256]) -> Column {
    let mut sections = BTreeMap::new();
    let mut sky = [15u8; 256];
    for (sy, blocks) in states.as_chunks::<4096>().0.iter().enumerate().rev() {
        if blocks.iter().all(|v| *v == 0) {
            continue;
        }
        let mut seen = [0u64; 1024];
        let mut palette = Vec::new();
        for &state in blocks {
            let word = &mut seen[usize::from(state) >> 6];
            let mask = 1u64 << (state & 63);
            if *word & mask == 0 {
                palette.push(state);
                *word |= mask;
            }
        }
        palette.sort_unstable();
        let width = (usize::BITS - (palette.len() - 1).leading_zeros()) as usize;
        let mut indices = Vec::with_capacity(512 * width);
        if width != 0 {
            let mut slots = vec![0u16; usize::from(*palette.last().unwrap()) + 1];
            for (slot, &state) in palette.iter().enumerate() {
                slots[usize::from(state)] = slot as u16;
            }
            let mut word = 0u32;
            let mut bits = 0;
            for &state in blocks {
                word |= u32::from(slots[usize::from(state)]) << bits;
                bits += width;
                while bits >= 8 {
                    indices.push(word as u8);
                    word >>= 8;
                    bits -= 8;
                }
            }
        }
        let mut light = Box::new([[0u8; 2048]; 2]);
        write_sky(blocks, &mut sky, &mut light[1]);
        sections.insert(
            sy as u8,
            Section {
                palette,
                indices,
                light: Some(light),
            },
        );
    }
    Column {
        spawners: Vec::new(),
        skylight: true,
        sections,
        biomes,
        packet: OnceLock::new(),
        nbt: Vec::new(),
    }
}
