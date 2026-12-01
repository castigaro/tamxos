//! tamxlc – seed compiler for TamXL and image builder for TamXOs.

pub mod asm;
pub mod build;
pub mod host;
pub mod image;
pub mod lang;
pub mod manifest;
pub mod stick;
pub mod x86;

pub use asm::lexer::parse_number as asm_number;
pub use asm::lexer::read_quoted as asm_quoted;
