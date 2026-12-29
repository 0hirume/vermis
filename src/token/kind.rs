use super::{Keyword, Symbol};

/// Lexical token categories.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TokenKind {
    /// End of input.
    EndOfFile,

    /// Line comment.
    Comment,

    /// Long bracket comment.
    BlockComment,

    /// Identifier or contextual keyword.
    Name,

    /// Numeric literal.
    Number,

    /// Long bracket string.
    RawString,

    /// Single- or double-quoted string.
    QuotedString,

    /// Interpolation text before the first expression.
    InterpolatedStringStart,

    /// Interpolation text between expressions.
    InterpolatedStringMiddle,

    /// Interpolation text after the last expression.
    InterpolatedStringEnd,

    /// Backtick string without expressions.
    InterpolatedStringSimple,

    /// Attribute name, including `@`.
    Attribute,

    /// Reserved keyword.
    Keyword(Keyword),

    /// Punctuation or operator.
    Symbol(Symbol),

    /// Unterminated or malformed string.
    MalformedString,

    /// Unterminated long comment.
    MalformedComment,

    /// Non-ASCII input outside a string or comment.
    InvalidUnicode,

    /// Doubled opening brace in interpolation text.
    InvalidInterpolationDoubleBrace,

    /// Unexpected byte.
    InvalidCharacter {
        /// Unexpected source byte.
        byte: u8,
    },
}

impl TokenKind {
    /// Whether the token is a complete comment, which carries no syntax.
    #[must_use]
    pub fn is_comment(self) -> bool {
        matches!(self, Self::Comment | Self::BlockComment)
    }

    pub(crate) fn spelling(self) -> Option<&'static [u8]> {
        match self {
            Self::Keyword(keyword) => Some(keyword.bytes()),
            Self::Symbol(symbol) => Some(symbol.bytes()),
            _ => None,
        }
    }
}

impl From<Keyword> for TokenKind {
    #[inline]
    fn from(keyword: Keyword) -> Self {
        Self::Keyword(keyword)
    }
}

impl From<Symbol> for TokenKind {
    #[inline]
    fn from(symbol: Symbol) -> Self {
        Self::Symbol(symbol)
    }
}
