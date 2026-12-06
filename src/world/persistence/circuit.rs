use crate::{BlockPos, net::packets::Stack};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct SavedCircuit {
    pub(crate) tick: u64,
    pub(crate) inventories: Vec<(BlockPos, Vec<Option<Stack>>)>,
    pub(crate) analog: Vec<(BlockPos, u16)>,
    pub(crate) moving: Vec<(BlockPos, u16)>,
    pub(crate) hoppers: Vec<(BlockPos, u64)>,
    pub(crate) sensors: Vec<(BlockPos, u64)>,
    pub(crate) toggles: VecDeque<(u64, BlockPos)>,
    pub(crate) scheduled: Vec<ScheduledBlock>,
    pub(crate) queue: VecDeque<BlockPos>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct ScheduledBlock {
    pub(crate) tick: u64,
    pub(crate) priority: i8,
    pub(crate) order: u64,
    pub(crate) pos: BlockPos,
    pub(crate) id: u16,
}
