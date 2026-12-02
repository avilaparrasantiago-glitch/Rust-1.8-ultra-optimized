use super::*;
use sha2::{Digest, Sha256};
#[test]
fn fortress_spawn_bounds_from_official_piece_boxes() {
    for (cx, cz, expected) in [
        (
            20,
            -54,
            "1aebc1b8ca43c9112484761a9f83e306c4d008ba235e478c51fc2cde5bb661b3",
        ),
        (
            -25,
            -41,
            "df0325bbcac3eb3493117a95c8d8941579198d8cf216d6d64b96712fd2a159ec",
        ),
    ] {
        let mut hash = Sha256::new();
        let mut row = [0u8; 16];
        for z in cz - 9..=cz + 9 {
            for x in cx - 9..=cx + 9 {
                let area = FortressSpawnArea::for_column(12345, x, z);
                for y in 0..128 {
                    for dz in 0..16 {
                        for (dx, byte) in row.iter_mut().enumerate() {
                            let pos = [16 * x + dx as i32, y, 16 * z + dz];
                            *byte = u8::from(area.uses_fortress_monsters(pos, 112 << 4))
                                | (u8::from(area.uses_fortress_monsters(pos, 87 << 4)) << 1);
                        }
                        hash.update(row);
                    }
                }
            }
        }
        assert_eq!(format!("{:x}", hash.finalize()), expected);
    }
}
#[test]
fn official_fortress_blocks_in_negative_region() {
    let provider =
        crate::world::nether::ChunkProviderHell::new(12345);
    for (x, z, expected) in [
        (
            17,
            -57,
            "d4c0137095e88235be1733d7cb58d177a42a2fbeb91bb76a8d1805d809d494bd",
        ),
        (
            -27,
            -48,
            "12368f5986ec8648a3ad78d7c667b6b8b38baf9c417b56f4748846eb3ba63fb0",
        ),
    ] {
        let mut hash = Sha256::new();
        for cz in z..z + 8 {
            for cx in x..x + 8 {
                let mut blocks = provider.provide(cx, cz);
                paint_column(12345, cx, cz, &mut blocks);
                for s in &blocks[..32768] {
                    hash.update(s.to_be_bytes());
                }
            }
        }
        assert_eq!(format!("{:x}", hash.finalize()), expected);
    }
}
#[test]
fn official_fortress_piece_layouts() {
    let mut hash = Sha256::new();
    for z in -64..64 {
        for x in -64..64 {
            for p in fortress_pieces(12345, x, z) {
                let [a, b, c, d, e, f] = p.bounds;
                hash.update(format!(
                    "{x} {z} {} {} {} {a} {b} {c} {d} {e} {f} {} {}\n",
                    p.kind.id(),
                    p.facing,
                    p.depth,
                    i32::from(p.chest),
                    p.rubble_seed
                ));
            }
        }
    }
    assert_eq!(
        format!("{:x}", hash.finalize()),
        "19c2945f20432773ed7ea543d64a3607a78bf519bfae82fa64781026a7fb0bd0"
    );
}
