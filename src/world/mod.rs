pub mod anvil;
pub mod arena;
pub mod end;
mod generation;
pub(crate) use generation::JavaRandom;
pub mod legacy_terrain;
pub mod nether;
pub mod overworld;
pub mod persistence;

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dimension {
    Nether,
    End,
}

pub enum DimensionTerrain {
    Nether(nether::ChunkProviderHell),
    End(end::ChunkProviderEnd),
}

impl DimensionTerrain {
    pub fn new(seed: i64, kind: Dimension) -> Self {
        match kind {
            Dimension::Nether => Self::Nether(nether::ChunkProviderHell::new(seed)),
            Dimension::End => Self::End(end::ChunkProviderEnd::new(seed)),
        }
    }

    pub fn provide(&self, cx: i32, cz: i32) -> Vec<u16> {
        match self {
            Self::Nether(hell) => hell.provide(cx, cz),
            Self::End(end) => end.provide(cx, cz),
        }
    }

    pub(crate) fn column(&self, cx: i32, cz: i32) -> arena::Column {
        match self {
            Self::Nether(hell) => hell.column(cx, cz),
            Self::End(end) => end.column(cx, cz),
        }
    }

    pub fn spikes(&self) -> &[end::EndSpike] {
        match self {
            Self::Nether(_) => &[],
            Self::End(end) => end.spikes(),
        }
    }

    pub(crate) fn use_undecorated_terrain(&mut self) {
        match self {
            Self::Nether(hell) => hell.use_undecorated_terrain(),
            Self::End(end) => end.use_undecorated_terrain(),
        }
    }

    /// Unpopulated primer in section wire order, before surface replacement or carving.
    pub fn terrain(&self, cx: i32, cz: i32) -> Vec<u16> {
        match self {
            Self::Nether(hell) => hell.terrain(cx, cz),
            Self::End(end) => end.terrain(cx, cz),
        }
    }
}
