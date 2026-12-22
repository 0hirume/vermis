use super::{Diagnostic, Storage};
use crate::lexer::Lexemes;

/// Memory of a finished tree, kept to parse the next source without allocating.
#[derive(Debug, Default)]
pub struct Buffers {
    pub(crate) lexemes: Lexemes,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) storage: Storage,
    pub(crate) chains: Vec<u32>,
}
