//! Lossless Luau parsing with indexed syntax and diagnostics.

/// Tables that several variables hold, and which of them other code can reach.
pub mod alias;

/// New syntax and changes to a tree.
pub mod draft;

/// Typed Luau output.
pub mod emitter;

/// Evaluation order, effects and control flow.
pub mod flow;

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

/// Definitions of variables, and values known before running the code.
pub mod value;

pub use self::parser::{parse, parse_with};
