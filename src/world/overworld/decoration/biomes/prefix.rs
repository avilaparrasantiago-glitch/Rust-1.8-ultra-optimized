use super::{Biome, BiomeWorld, JavaRandom, column, flower_noise};
impl Biome {
    pub(in crate::world::overworld) fn before_ores(
        self,
        w: &mut impl BiomeWorld,
        r: &mut JavaRandom,
        chunk: [i32; 2],
    ) -> (u8, bool) {
        let owner = match self {
            Self::DesertM => 2,
            Self::JungleM => 21,
            Self::JungleEdgeM => 23,
            Self::SwampM => 6,
            Self::TaigaM => 5,
            Self::ColdTaigaM => 30,
            Self::BirchForestM => 27,
            Self::BirchForestHillsM => 28,
            Self::RoofedForestM => 29,
            _ => self as u8,
        };
        let base = chunk.map(|n| n.wrapping_mul(16).wrapping_add(8));
        let forest = matches!(owner, 4 | 18 | 27 | 28 | 29 | 132);
        if owner == 29 {
            super::super::roofed::grove(w, r, base);
        }
        let mutated = matches!(self, Self::BirchForestM | Self::BirchForestHillsM);
        if forest && !mutated {
            super::super::forest::double_flowers(w, r, base, if owner == 132 { 2 } else { 0 });
        }
        let plains = matches!(self, Self::Plains | Self::SunflowerPlains);
        let tulips = plains && flower_noise(base[0], base[1], 200.) < -0.8;
        if plains && !tulips {
            for _ in 0..7 {
                super::super::forest::double_patch(w, r, base, 2);
            }
        }
        if matches!(self, Self::SunflowerPlains) {
            for _ in 0..10 {
                super::super::forest::double_patch(w, r, base, 0);
            }
        }
        let mega = matches!(owner, 32 | 33 | 160 | 161);
        let taiga = mega || matches!(owner, 5 | 19 | 30 | 31);
        if mega {
            for _ in 0..r.bounded(3) {
                let [x, z] = column(r, base);
                super::super::huge::mossy_rock(w, r, [x, w.height(x, z), z]);
            }
        }
        if matches!(self, Self::IcePlainsSpikes) {
            super::super::ice::decorate(w, r, base);
        }
        if taiga && !matches!(self, Self::TaigaM | Self::ColdTaigaM) {
            for _ in 0..7 {
                super::super::forest::double_patch(w, r, base, 3);
            }
        }
        if matches!(owner, 35 | 36) {
            for _ in 0..7 {
                super::super::forest::double_patch(w, r, base, 2);
            }
        }
        (owner, tulips)
    }
}
