pub mod packets { #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Stack { pub id: i16, pub count: u8, pub damage: i16 } }
pub mod arena {
    pub type ColumnPos = (i32, i32);
    pub(crate) fn column(pos: [f64; 3]) -> ColumnPos { (pos[0].floor() as i32 >> 4, pos[2].floor() as i32 >> 4) }
}
#[path = "C:/Users/Santiago avila parra/Documents/ChatGPT/rust 1.8/Rust-1.8-ultra-optimized/src/entities.rs"]
pub mod entities;
