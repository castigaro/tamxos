//! x86 instruction encoder shared by the assembler and the code generator.

pub mod encode;
#[cfg(test)]
mod tests;
pub mod text;
pub mod types;

pub use encode::{Encoded, Field, encode};
pub use text::text;
pub use types::*;
