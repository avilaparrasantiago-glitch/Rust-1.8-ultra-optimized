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

fn pack_eight<const WIDTH: usize>(blocks: &[u16], slots: &[u16], indices: &mut Vec<u8>) {
    indices.resize(blocks.len() / 8 * WIDTH, 0);
    for (group, bytes) in blocks
        .as_chunks::<8>()
        .0
        .iter()
        .zip(indices.as_chunks_mut::<WIDTH>().0.iter_mut())
    {
        let mut word = 0u64;
        for (i, &state) in group.iter().enumerate() {
            word |= u64::from(slots[usize::from(state)]) << (i * WIDTH);
        }
        bytes.copy_from_slice(&word.to_le_bytes()[..WIDTH]);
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
            match width {
                1 => pack_eight::<1>(blocks, &slots, &mut indices),
                2 => pack_eight::<2>(blocks, &slots, &mut indices),
                3 => pack_eight::<3>(blocks, &slots, &mut indices),
                4 => pack_eight::<4>(blocks, &slots, &mut indices),
                5 => pack_eight::<5>(blocks, &slots, &mut indices),
                6 => pack_eight::<6>(blocks, &slots, &mut indices),
                7 => pack_eight::<7>(blocks, &slots, &mut indices),
                8 => pack_eight::<8>(blocks, &slots, &mut indices),
                _ => {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packing_preserves_each_slot_for_all_palette_widths() {
        let mut states = vec![0; 65536];
        for width in 0..=12 {
            let count = 1usize << width;
            for (i, s) in states[..4096].iter_mut().enumerate() {
                *s = (((i * 199 + 13) % count) as u16)
                    .wrapping_mul(13)
                    .wrapping_add(1);
            }
            let col = pack(&states, [1; 256]);
            let section = &col.sections[&0];
            assert_eq!(section.indices.len(), 512 * width);
            for (i, &expected) in states[..4096].iter().enumerate() {
                assert_eq!(section.state(i), expected, "width {width}, offset {i}");
            }
        }
    }
}
