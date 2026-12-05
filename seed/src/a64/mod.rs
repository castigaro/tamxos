//! AArch64 instruction encoder shared by the assembler and the code generator (M86, ADR 0127, ADR 0128).

pub mod encode;
#[cfg(test)]
mod tests;
pub mod text;
pub mod types;

pub use encode::{Encoded, RelKind, bitmask, encode, patch};
pub use text::text;
pub use types::*;
