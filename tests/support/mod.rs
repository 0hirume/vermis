//! Shared syntax assertions.

pub(crate) mod fixtures;
pub(crate) mod oracle;
mod queries;
mod validation;

pub(crate) use self::fixtures::{fixture, fixtures};
pub(crate) use self::queries::{accepted, fields, first, messages, rejected, spelling};
pub(crate) use self::validation::{Lexeme, check, lexemes};
