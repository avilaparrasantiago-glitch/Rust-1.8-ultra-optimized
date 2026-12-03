pub mod commands;
pub mod infra;
pub mod net;
pub mod scripting;
pub mod sim;
pub mod world;

/// Integer coordinates representable by a Protocol 47 block position.
pub type BlockPos = (i32, u8, i32);

#[cfg(test)]
#[path = "../tests/support/allocations.rs"]
mod allocations;
