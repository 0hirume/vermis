use super::literal::{self, Segment};
use super::symbol::symbol;
use crate::token::{Keyword, Symbol, TokenKind, decode};

/// Reads any single token, tracking the braces of interpolated strings.
pub(super) struct Scanner<'source> {
    source: &'source [u8],
    braces: Vec<Brace>,
}

enum Brace {
    Normal,
    Interpolation,
}

impl<'source> Scanner<'source> {
    pub(super) fn new(source: &'source [u8]) -> Self {
        Self {
            source,
            braces: Vec::new(),
        }
    }

    /// Whether braces decide where interpolated string text resumes.
    #[inline]
    pub(super) fn is_interpolating(&self) -> bool {
        !self.braces.is_empty()
    }

    /// Reads the token at `start`, returning its kind and end.
    #[inline(never)]
    pub(super) fn scan(&mut self, start: usize) -> (TokenKind, usize) {
        match self.source[start] {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let end = literal::name(self.source, start);
                let keyword = Keyword::from_bytes(&self.source[start..end]);

                (keyword.map_or(TokenKind::Name, TokenKind::Keyword), end)
            }

            b'0'..=b'9' => (TokenKind::Number, literal::number(self.source, start)),
            b'\'' | b'"' => literal::quoted(self.source, start),

            b'`' => self.interpolated(
                start + 1,
                TokenKind::InterpolatedStringStart,
                TokenKind::InterpolatedStringSimple,
            ),

            b'{' => {
                if !self.braces.is_empty() {
                    self.braces.push(Brace::Normal);
                }

                (TokenKind::Symbol(Symbol::LeftBrace), start + 1)
            }

            b'}' => match self.braces.pop() {
                Some(Brace::Interpolation) => self.interpolated(
                    start + 1,
                    TokenKind::InterpolatedStringMiddle,
                    TokenKind::InterpolatedStringEnd,
                ),

                _ => (TokenKind::Symbol(Symbol::RightBrace), start + 1),
            },

            b'-' if self.source.get(start + 1) == Some(&b'-') => {
                literal::comment(self.source, start + 2)
            }

            b'.' if self.source.get(start + 1).is_some_and(u8::is_ascii_digit) => {
                (TokenKind::Number, literal::number(self.source, start + 1))
            }

            b'[' => literal::bracketed(self.source, start)
                .unwrap_or((TokenKind::Symbol(Symbol::LeftBracket), start + 1)),

            b'@' => self.attribute(start),

            0x80..=0xff => {
                let (width, _) = decode(&self.source[start..]);

                (TokenKind::InvalidUnicode, start + width)
            }

            byte => match symbol(&self.source[start..]) {
                Some(symbol) => (TokenKind::Symbol(symbol), start + symbol.bytes().len()),
                None => (TokenKind::InvalidCharacter { byte }, start + 1),
            },
        }
    }

    fn attribute(&self, start: usize) -> (TokenKind, usize) {
        match self.source.get(start + 1) {
            Some(b'[') => (TokenKind::Symbol(Symbol::AttributeOpen), start + 2),

            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                (TokenKind::Attribute, literal::name(self.source, start + 1))
            }

            _ => (TokenKind::Attribute, start + 1),
        }
    }

    fn interpolated(
        &mut self,
        start: usize,
        continuation: TokenKind,
        ending: TokenKind,
    ) -> (TokenKind, usize) {
        let (segment, end) = literal::interpolated(self.source, start);

        if matches!(segment, Segment::Opened | Segment::Doubled) {
            self.braces.push(Brace::Interpolation);
        }

        let kind = match segment {
            Segment::Closed => ending,
            Segment::Opened => continuation,
            Segment::Doubled => TokenKind::InvalidInterpolationDoubleBrace,
            Segment::Malformed => TokenKind::MalformedString,
        };

        (kind, end)
    }
}

/// Returns the length of the token or comment that starts `source`.
pub(crate) fn length(source: &[u8]) -> usize {
    let (_, end) = Scanner::new(source).scan(0);

    end
}
