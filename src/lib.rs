//! Lossless Luau parsing with indexed syntax and diagnostics.

/// Typed Luau output.
pub mod emitter;

mod groups;

mod index;

/// Byte-oriented tokenization.
pub mod lexer;

mod names;

/// Parsing and syntax construction.
mod parser;

/// Names, what they refer to, and which functions share them.
pub mod semantic;

/// Tokens and source ranges.
pub mod token;

/// Indexed syntax storage.
pub mod tree;

pub use self::parser::{parse, parse_with};
