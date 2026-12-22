//! Typed Luau output using existing syntax and fixed token kinds.

use std::borrow::Cow;
use std::ops::Range;
use std::{iter, ptr};

use crate::lexer;
use crate::token::{Keyword, Span, Symbol, Token, TokenKind};
use crate::tree::Tree;

/// Line ending used for emitted newlines.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum LineEnding {
    /// Line feed.
    LineFeed,

    /// Carriage return followed by line feed.
    CarriageReturnLineFeed,
}

/// Builds Luau output from typed tokens and original syntax.
pub struct Emitter<'source> {
    source: Option<&'source [u8]>,
    matched_bytes: usize,
    output: Vec<u8>,
    previous: Option<EmittedToken<'source>>,
    previous_source: Option<(&'source [u8], usize)>,
    separated: bool,
    line_break_since_previous: bool,
    line_ending: LineEnding,
}

impl<'source> Emitter<'source> {
    /// Creates an emitter with the requested line ending.
    #[must_use]
    pub fn new(line_ending: LineEnding) -> Self {
        Self {
            source: None,
            matched_bytes: 0,
            output: Vec::new(),
            previous: None,
            previous_source: None,
            separated: false,
            line_break_since_previous: false,
            line_ending,
        }
    }

    /// Creates an emitter that borrows identical output from the original tree.
    #[must_use]
    pub fn from_tree(tree: &Tree<'source>, line_ending: LineEnding) -> Self {
        Self {
            source: Some(tree.source),
            ..Self::new(line_ending)
        }
    }

    /// Emits a reserved keyword with its Luau spelling.
    pub fn keyword(&mut self, keyword: Keyword) {
        self.append(TokenKind::Keyword(keyword), keyword.bytes(), None);
    }

    /// Emits punctuation or an operator with its Luau spelling.
    pub fn symbol(&mut self, symbol: Symbol) {
        self.append(TokenKind::Symbol(symbol), symbol.bytes(), None);
    }

    /// Emits an original token or comment without changing its spelling.
    pub fn token(&mut self, tree: &Tree<'source>, token: Token) {
        let span = token.span();

        self.append(
            token.kind,
            span.bytes(tree.source),
            Some((tree.source, span)),
        );
    }

    /// Emits the tokens, comments and whitespace in a byte range that splits none of them.
    pub fn source(&mut self, tree: &Tree<'source>, range: Range<usize>) {
        let within = |tokens: &[Token]| {
            let start = tokens.partition_point(|token| token.span().start < range.start);
            let end = tokens.partition_point(|token| token.span().start < range.end);

            start..end
        };

        let tokens = &tree.tokens[within(&tree.tokens)];
        let mut comments = tree.comments[within(&tree.comments)].iter().peekable();
        let mut tokens = tokens.iter().peekable();
        let mut end = range.start;

        while let Some(token) = comments
            .next_if(|comment| {
                tokens
                    .peek()
                    .is_none_or(|token| comment.span().start < token.span().start)
            })
            .or_else(|| tokens.next())
        {
            let span = token.span();
            self.whitespace(&tree.source[end..span.start]);
            self.token(tree, *token);
            end = span.end;
        }

        self.whitespace(&tree.source[end..range.end]);
    }

    /// Emits original whitespace.
    pub fn whitespace(&mut self, bytes: &[u8]) {
        self.write(bytes);
        self.separated |= !bytes.is_empty();

        self.line_break_since_previous |= bytes.iter().any(|byte| matches!(*byte, b'\r' | b'\n'));
    }

    /// Emits the requested number of spaces.
    pub fn spaces(&mut self, count: usize) {
        self.write_repeated(b' ', count);
        self.separated |= count > 0;
    }

    /// Emits the requested number of tabs.
    pub fn tabs(&mut self, count: usize) {
        self.write_repeated(b'\t', count);
        self.separated |= count > 0;
    }

    /// Emits a line ending.
    pub fn newline(&mut self) {
        let bytes: &[u8] = match self.line_ending {
            LineEnding::LineFeed => b"\n",
            LineEnding::CarriageReturnLineFeed => b"\r\n",
        };

        self.write(bytes);
        self.separated = true;
        self.line_break_since_previous = true;
    }

    /// Returns the emitted bytes, borrowing unchanged source when available.
    #[must_use]
    pub fn finish(self) -> Cow<'source, [u8]> {
        match self.source {
            Some(source) if self.output.is_empty() && self.matched_bytes == source.len() => {
                Cow::Borrowed(source)
            }

            Some(source) if self.output.is_empty() => {
                Cow::Owned(source[..self.matched_bytes].to_vec())
            }

            _ => Cow::Owned(self.output),
        }
    }

    fn append(
        &mut self,
        kind: TokenKind,
        bytes: &'source [u8],
        source: Option<(&'source [u8], Span)>,
    ) {
        if bytes.is_empty() {
            return;
        }

        if let Some(previous) = self.previous {
            if previous.kind == TokenKind::Comment && !self.line_break_since_previous {
                self.newline();
            } else if !self.separated
                && !self.previous_source.zip(source).is_some_and(
                    |((previous_source, previous_end), (source, span))| {
                        ptr::eq(previous_source, source) && previous_end == span.start
                    },
                )
                && could_merge(previous.kind, previous.bytes, bytes)
            {
                let mut joined = Vec::with_capacity(previous.bytes.len() + bytes.len());
                joined.extend_from_slice(previous.bytes);
                joined.extend_from_slice(bytes);

                if lexer::length(&joined) != previous.bytes.len() {
                    self.spaces(1);
                }
            }
        }

        self.write(bytes);
        self.previous = Some(EmittedToken { kind, bytes });
        self.previous_source = source.map(|(bytes, span)| (bytes, span.end));
        self.separated = false;
        self.line_break_since_previous = false;
    }

    fn write(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }

        if self.output.is_empty()
            && let Some(source) = self.source
            && source
                .get(self.matched_bytes..)
                .is_some_and(|remaining| remaining.starts_with(bytes))
        {
            self.matched_bytes += bytes.len();
        } else {
            self.materialize();
            self.output.extend_from_slice(bytes);
        }
    }

    fn write_repeated(&mut self, byte: u8, count: usize) {
        if count == 0 {
            return;
        }

        if self.output.is_empty()
            && let Some(source) = self.source
            && source
                .get(self.matched_bytes..)
                .and_then(|remaining| remaining.get(..count))
                .is_some_and(|bytes| bytes.iter().all(|candidate| *candidate == byte))
        {
            self.matched_bytes += count;
        } else {
            self.materialize();
            self.output.extend(iter::repeat_n(byte, count));
        }
    }

    fn materialize(&mut self) {
        if self.output.is_empty()
            && let Some(source) = self.source
        {
            self.output = Vec::with_capacity(source.len());
            self.output.extend_from_slice(&source[..self.matched_bytes]);
        }
    }
}

#[derive(Copy, Clone)]
struct EmittedToken<'source> {
    kind: TokenKind,
    bytes: &'source [u8],
}

fn could_merge(kind: TokenKind, previous: &[u8], next: &[u8]) -> bool {
    let Some((last, first)) = previous.last().copied().zip(next.first().copied()) else {
        return false;
    };

    match kind {
        TokenKind::InterpolatedStringEnd => return false,
        TokenKind::InterpolatedStringMiddle => return first == b'{',
        _ => {}
    }

    (is_name(last) && is_name(first))
        || (last.is_ascii_punctuation() && first.is_ascii_punctuation())
        || (last == b'.' && first.is_ascii_digit())
        || (last.is_ascii_digit() && first == b'.')
        || (kind == TokenKind::Number && last == b'.' && is_name(first))
        || (last == b'@' && is_name(first))
        || (matches!(last, b'e' | b'E') && matches!(first, b'+' | b'-'))
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
