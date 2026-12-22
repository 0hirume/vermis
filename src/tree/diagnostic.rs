use crate::token::Span;

/// Parse error and its source range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    /// Source byte range.
    pub span: Span,

    /// Diagnostic message.
    pub message: &'static str,
}
