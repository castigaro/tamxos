//! The TamXL front end and code generator.

#[cfg(test)]
mod a64_tests;
#[cfg(test)]
mod arena_tests;
#[cfg(test)]
mod assign_tests;
pub mod ast;
#[cfg(test)]
mod be_tests;
pub mod lexer;
pub mod codegen;
#[cfg(test)]
mod domain_tests;
pub mod float;
#[cfg(test)]
mod float_tests;
#[cfg(test)]
mod guest_tests;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod index_tests;
pub mod parser;
#[cfg(test)]
mod range_tests;
#[cfg(test)]
mod sandbox_tests;
pub mod sema;
#[cfg(test)]
mod sema_tests;
#[cfg(test)]
mod small_ints_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod thread_tests;
pub mod types;
#[cfg(test)]
mod wasm_tests;

/// Parses one source text into a program; `next_id` threads expression ids across files.
pub fn parse_source(src: &str, file: &str, next_id: &mut ast::ExprId) -> Result<ast::Program, String> {
    let toks = lexer::lex(src).map_err(|e| format!("{}:{}", file, e))?;
    parser::parse(&toks, file, next_id)
}
