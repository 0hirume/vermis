use super::class::{ALWAYS, CLASSES, FOLLOWING, INTERPOLATED};
use super::scanner::Scanner;
use super::window::Window;
use crate::token::{Keyword, Token, TokenKind};

/// Tokens and comments of a source.
#[derive(Debug, Default)]
pub struct Lexemes {
    /// Tokens in source order, ending in end-of-input.
    pub tokens: Vec<Token>,

    /// Comments in source order.
    pub comments: Vec<Token>,
}

/// Splits source bytes into tokens and comments.
///
/// Bytes outside both are whitespace.
///
/// # Panics
/// Panics if `source` is 4 GiB or larger.
#[must_use]
pub fn lex(source: &[u8]) -> Lexemes {
    lex_into(source, Lexemes::default())
}

/// Splits source bytes into tokens and comments, replacing those in `lexemes`.
pub(crate) fn lex_into(source: &[u8], mut lexemes: Lexemes) -> Lexemes {
    lexemes.tokens.clear();
    lexemes.tokens.reserve(source.len() / 4 + 1);
    lexemes.comments.clear();

    let length = u32::try_from(source.len()).expect("source is 4 GiB or larger");

    let mut stream = Stream {
        source,
        scanner: Scanner::new(source),
        lexemes,
    };

    let mut position = 0;

    while position < length {
        position = stream.window(position);
    }

    let end_of_file = Token::new(TokenKind::EndOfFile, length, length);
    stream.lexemes.tokens.push(end_of_file);

    stream.lexemes
}

struct Stream<'source> {
    source: &'source [u8],
    scanner: Scanner<'source>,
    lexemes: Lexemes,
}

impl Stream<'_> {
    /// Reads the tokens in the window at `base`, returning where the next window starts.
    #[inline]
    fn window(&mut self, base: u32) -> u32 {
        let source = &self.source[base as usize..];
        let window = Window::new(source);
        let mut starts = window.starts;
        let mut context = self.context();

        while starts != 0 {
            let start = starts.trailing_zeros();
            let end = window.end(start);

            if let Some(end) = end
                && !is_exception(&window, start, end, context)
            {
                let kind = kind(&window, source, start, end);
                let token = Token::new(kind, base + start, base + end);
                self.lexemes.tokens.push(token);
                starts &= starts - 1;

                continue;
            }

            if end.is_none() && start > 0 {
                return base + start;
            }

            let end = self.scan(base + start);
            context = self.context();

            starts = match u64::MAX.checked_shl(end - base) {
                Some(remaining) => starts & remaining,
                None => return end,
            };
        }

        base + u64::BITS
    }

    /// Reads any single token or comment, returning its end.
    fn scan(&mut self, start: u32) -> u32 {
        let (kind, end) = self.scanner.scan(start as usize);
        let end = end as u32;
        let token = Token::new(kind, start, end);

        if kind.is_comment() {
            self.lexemes.comments.push(token);
        } else {
            self.lexemes.tokens.push(token);
        }

        end
    }

    /// Returns the conditions that hold for every token until the next scan.
    #[inline]
    fn context(&self) -> u8 {
        if self.scanner.is_interpolating() {
            ALWAYS | INTERPOLATED
        } else {
            ALWAYS
        }
    }
}

/// Whether only the scanner can read the token between `start` and `end`.
#[inline]
fn is_exception(window: &Window, start: u32, end: u32, context: u8) -> bool {
    let conditions = FOLLOWING[window.byte(end)] | context;

    CLASSES[window.byte(start)].exceptions & conditions != 0
}

/// Returns the kind of the name, number or single-byte symbol between `start` and `end`.
#[inline]
fn kind(window: &Window, source: &[u8], start: u32, end: u32) -> TokenKind {
    let plain = CLASSES[window.byte(start)].kind;

    let Some(prefix) = source[start as usize..].first_chunk() else {
        let bytes = &source[start as usize..end as usize];

        return Keyword::from_bytes(bytes).map_or(plain, TokenKind::Keyword);
    };

    let (keyword, is_match) = Keyword::from_prefix(u64::from_le_bytes(*prefix), end - start);

    if is_match {
        TokenKind::Keyword(keyword)
    } else {
        plain
    }
}
