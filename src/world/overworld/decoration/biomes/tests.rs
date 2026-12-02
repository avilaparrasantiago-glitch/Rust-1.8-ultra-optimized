use super::*;
use crate::world::overworld::lakes::LakeWorld;
use std::collections::BTreeMap;
#[derive(Default)]
struct Ground(BTreeMap<Pos, u16>, bool);
impl LakeWorld for Ground {
    fn state(&self, p: Pos) -> u16 {
        self.0.get(&p).copied().unwrap_or(match p[1] {
            5.. => 0,
            4 if self.1 => 2 << 4,
            2..=3 if self.1 => 3 << 4,
            2..=4 => 12 << 4,
            _ => 1 << 4,
        })
    }
    fn set_state(&mut self, p: Pos, s: u16) {
        self.0.insert(p, s);
    }
    fn solid(&self, p: Pos) -> bool {
        !matches!(self.state(p) >> 4, 0 | 32)
    }
    fn liquid(&self, _: Pos) -> bool {
        false
    }
    fn skylight(&self, _: Pos) -> u8 {
        15
    }
    fn can_freeze(&self, _: Pos) -> bool {
        false
    }
    fn mycelium_surface(&self, _: Pos) -> bool {
        false
    }
}
impl PlantWorld for Ground {
    fn full_block(&self, p: Pos) -> bool {
        !matches!(
            self.state(p) >> 4,
            0 | 18 | 31 | 32 | 37..=40 | 81 | 83 | 106 | 111 | 175
        )
    }
    fn combined_light(&self, _: Pos) -> u8 {
        15
    }
}
impl DecorationWorld for Ground {
    fn top_solid_or_liquid(&self, x: i32, z: i32) -> i32 {
        self.height(x, z)
    }
}
impl BiomeWorld for Ground {
    fn height(&self, x: i32, z: i32) -> i32 {
        (4..256)
            .rev()
            .find(|&y| self.state([x, y, z]) != 0)
            .unwrap_or(3)
            + 1
    }
    fn tick_spring(&mut self, _: Pos, _: u16, _: &mut JavaRandom) {
        unreachable!("solid layers have no spring opening")
    }
}
#[test]
fn ice_spikes_and_paths_across_negative_seams() {
    // MCP 1.8.9 WorldGenIceSpike / WorldGenIcePath on a snow-covered
    // dirt shelf. Hash includes every packed block state in all four columns.
    for (seed, hash, next) in [
        (12345, 0xca379acb86bec145, -6099763786001518257),
        (0, 0x011e731cafa184a5, -9189524968491074724),
        (95, 0x5576319cff36d9f5, -997865948986671191),
    ] {
        for reverse in [false, true] {
            let mut world = Ground::default();
            for i in 0..4 {
                let n = if reverse { 3 - i } else { i };
                let x0 = (n / 2 - 1) * 16;
                let z0 = (n % 2 - 1) * 16;
                for x in x0..x0 + 16 {
                    for z in z0..z0 + 16 {
                        for y in 50..=64 {
                            let id = match y {
                                64 => 80,
                                52.. => 3,
                                _ => 1,
                            };
                            world.set_state([x, y, z], id << 4);
                        }
                    }
                }
            }
            let mut random = JavaRandom::new(seed);
            super::super::ice::decorate(&mut world, &mut random, [-8, -8]);
            let mut h = 0xcbf29ce484222325u64;
            for x in -16..16 {
                for z in -16..16 {
                    for y in 50..128 {
                        h = (h ^ u64::from(world.state([x, y, z]))).wrapping_mul(0x100000001b3);
                    }
                }
            }
            assert_eq!((h, random.long()), (hash, next));
        }
    }
}
#[test]
fn official_big_oak_reuses_its_height() {
    let mut height = 0;
    for expected in [0xe03e35bfc1593855, 0x69a321110355c195] {
        let mut w = Ground(BTreeMap::new(), true);
        let mut r = JavaRandom::new(12345);
        super::super::big_oak::generate(&mut w, &mut r, [-2, 5, -3], &mut height);
        let mut hash = 0xcbf29ce484222325u64;
        for x in -16..16 {
            for z in -16..16 {
                for y in 0..256 {
                    hash = (hash ^ u64::from(w.state([x, y, z]))).wrapping_mul(0x100000001b3);
                }
            }
        }
        assert_eq!(hash, expected);
        assert_eq!(r.long(), -1236052134575208584);
    }
}
#[test]
fn official_biome_decorators() {
    use Biome::*;
    let mut generators = DecoratorState::default();
    for (biome, hash, next) in [
        (IcePlainsSpikes, 0xfe28533208b37be3, 5460916541143391814),
        (RoofedForest, 0xb9cff21d35a4eb51, 6112916508743067375),
        (RoofedForestM, 0xb9cff21d35a4eb51, 6112916508743067375),
        (Jungle, 0x0e7e8254e9cb5947, -5671044967139637135),
        (JungleHills, 0x0e7e8254e9cb5947, -5671044967139637135),
        (JungleEdge, 0xd700aafaaec964d6, 4452241728281497773),
        (JungleM, 0x0637aa743b1a7e83, 2337671690166262963),
        (JungleEdgeM, 0x1bf413e2f2c4531b, 3364964520848539756),
        (MegaTaiga, 0x6fc25bbb16bab7fe, 9121588737154090077),
        (MegaTaigaHills, 0x6fc25bbb16bab7fe, 9121588737154090077),
        (MegaSpruceTaiga, 0x93c30fb6fa75dd25, 9121588737154090077),
        (
            MegaSpruceTaigaHills,
            0x93c30fb6fa75dd25,
            9121588737154090077,
        ),
        (MushroomIsland, 0x2c502ac79c7b07fb, -7539978330448666849),
        (MushroomIsland, 0xf05cf630a68da71f, -5946840496078021208),
        (MushroomShore, 0x2c502ac79c7b07fb, -7539978330448666849),
        (MushroomShore, 0xf05cf630a68da71f, -5946840496078021208),
        (ExtremeHills, 0x86146e202e5ec7c4, 9158717183010001236),
        (ExtremeHillsEdge, 0x2d2f08cb9595eee5, 1991537931463437436),
        (ExtremeHillsPlus, 0x2d2f08cb9595eee5, 1991537931463437436),
        (Savanna, 0x9f36a68e34dd7708, 3454130638914611354),
        (SavannaPlateau, 0x9f36a68e34dd7708, 3454130638914611354),
        (Mesa, 0x670105182165bfe0, 7282476345425584697),
        (MesaPlateauF, 0xc223e7e49726fc83, 8475289679656435228),
        (MesaPlateau, 0x670105182165bfe0, 7282476345425584697),
        (ExtremeHillsM, 0x86146e202e5ec7c4, 9158717183010001236),
        (ExtremeHillsPlusM, 0x86146e202e5ec7c4, 9158717183010001236),
        (SavannaM, 0x96a6ec5b8e50f92f, -8521376896336515338),
        (SavannaPlateauM, 0x96a6ec5b8e50f92f, -8521376896336515338),
        (MesaBryce, 0x670105182165bfe0, 7282476345425584697),
        (MesaPlateauFM, 0xc223e7e49726fc83, 8475289679656435228),
        (MesaPlateauM, 0x670105182165bfe0, 7282476345425584697),
        (Plains, 0xffd2c92c61d17a23, 3777715662547530666),
        (SunflowerPlains, 0x0f1397415ee3e1ed, 2899601499277817866),
        (FlowerForest, 0xe2aaeb5957b2ed24, -1072273557199588180),
        (Ocean, 0x86146e202e5ec7c4, -1245352112429479037),
        (River, 0x86146e202e5ec7c4, -1245352112429479037),
        (FrozenOcean, 0x86146e202e5ec7c4, -1245352112429479037),
        (FrozenRiver, 0x86146e202e5ec7c4, -1245352112429479037),
        (DeepOcean, 0x86146e202e5ec7c4, -1245352112429479037),
        (Taiga, 0x4d38f8ca796229a7, 7480494199529097750),
        (TaigaHills, 0x4d38f8ca796229a7, 7480494199529097750),
        (ColdTaiga, 0x4d38f8ca796229a7, 7480494199529097750),
        (ColdTaigaHills, 0x4d38f8ca796229a7, 7480494199529097750),
        (TaigaM, 0x0e529ffcaeda2598, -4453391631534951751),
        (ColdTaigaM, 0x0e529ffcaeda2598, -4453391631534951751),
        (Swamp, 0x135d0103d88ad934, 1285199822983936846),
        (SwampM, 0x7cfb194d0e9376f7, 3387411241529302714),
        (IcePlains, 0x86146e202e5ec7c4, -1245352112429479037),
        (IceMountains, 0x86146e202e5ec7c4, -1245352112429479037),
        (Forest, 0xd4dafdf0c60f2731, 2827415228422624813),
        (ForestHills, 0xd4dafdf0c60f2731, 2827415228422624813),
        (BirchForest, 0x47af77fe2e1119f2, -2705644398092876636),
        (BirchForestHills, 0x47af77fe2e1119f2, -2705644398092876636),
        (BirchForestM, 0x417d9d5ae69c5b1c, -7231020933443655901),
        (BirchForestHillsM, 0x417d9d5ae69c5b1c, -7231020933443655901),
        (Desert, 0xd458900a71a22f8c, -5563023718104558844),
        (DesertHills, 0xd458900a71a22f8c, -5563023718104558844),
        (DesertM, 0xd458900a71a22f8c, 1023561215819656039),
        (Beach, 0x07ef4a061a9663cc, -1245352112429479037),
        (ColdBeach, 0x07ef4a061a9663cc, -1245352112429479037),
        (StoneBeach, 0x07ef4a061a9663cc, -1245352112429479037),
    ] {
        let mut w = Ground(
            BTreeMap::new(),
            !matches!(
                biome,
                Desert | DesertHills | DesertM | Beach | StoneBeach | ColdBeach
            ),
        );
        let mut r = JavaRandom::new(12345);
        biome.decorate(&mut generators, &mut w, &mut r, [-1, -1]);
        let mut h = 0xcbf29ce484222325u64;
        for x in -16..16 {
            for z in -16..16 {
                for y in 0..256 {
                    h = (h ^ u64::from(w.state([x, y, z]))).wrapping_mul(0x100000001b3);
                }
            }
        }
        assert_eq!(h, hash, "{biome:?}");
        assert_eq!(r.long(), next);
    }
}
