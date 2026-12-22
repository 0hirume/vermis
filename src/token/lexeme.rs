use std::str::{self, Utf8Error};

use super::{Span, TokenKind, decode};

/// Token category and source range.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Token {
    start: u32,
    end: u32,

    /// Lexical category.
    pub kind: TokenKind,
}

impl Token {
    #[inline]
    pub(crate) fn new(kind: TokenKind, start: u32, end: u32) -> Self {
        Self { start, end, kind }
    }

    /// Returns the token's source byte range.
    #[must_use]
    pub fn span(self) -> Span {
        Span {
            start: self.start as usize,
            end: self.end as usize,
        }
    }

    /// Returns the token's source bytes.
    #[must_use]
    pub fn bytes(self, source: &[u8]) -> &[u8] {
        self.span().bytes(source)
    }

    /// Decodes the token's source bytes as UTF-8.
    ///
    /// # Errors
    /// Returns an error if the token is not valid UTF-8.
    pub fn utf8(self, source: &[u8]) -> Result<&str, Utf8Error> {
        str::from_utf8(self.bytes(source))
    }

    /// Returns the code point of an invalid Unicode token, or zero if decoding it fails.
    #[must_use]
    pub fn codepoint(self, source: &[u8]) -> Option<u32> {
        (self.kind == TokenKind::InvalidUnicode).then(|| decode(self.bytes(source)).1)
    }

    /// Returns the range used when reporting a lexical error.
    #[must_use]
    pub fn diagnostic_span(self) -> Span {
        let Span { start, end } = self.span();

        if self.kind == TokenKind::InvalidInterpolationDoubleBrace {
            Span {
                start,
                end: end - 2,
            }
        } else {
            Span { start, end }
        }
    }
}
