//! Shared syntax assertions.

pub(crate) mod oracle;
mod queries;
mod validation;

pub(crate) use self::queries::{accepted, first};
pub(crate) use self::validation::check;
