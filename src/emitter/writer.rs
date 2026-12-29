use std::borrow::Cow;
use std::iter;
use std::ops::Range;

use super::joint::needs_space;
use super::{LineEnding, Map};
use crate::token::{Keyword, Span, Symbol, Token, TokenKind};
use crate::tree::Tree;

/// Luau code, and where it comes from.
#[derive(Debug)]
pub struct Output<'source> {
    /// Code, which borrows the source if nothing changed.
    pub text: Cow<'source, [u8]>,

    /// Source of each part of the code.
    pub map: Map,
}

/// Builds Luau code from new tokens and those of a tree.
///
/// Tokens that would be read differently next to each other are kept apart.
pub struct Emitter<'tree, 'source> {
    tree: &'tree Tree<'source>,
    line_ending: LineEnding,
    matched_bytes: usize,
    output: Vec<u8>,
    map: Map,
    origin: Option<Span>,
    previous: Option<Previous<'tree>>,
    is_separated: bool,
    is_line_ended: bool,
}

#[derive(Clone, Copy)]
struct Previous<'tree> {
    kind: TokenKind,
    bytes: &'tree [u8],
    end: Option<usize>,
}

impl<'tree, 'source> Emitter<'tree, 'source> {
    /// Creates an emitter for code based on a tree.
    #[must_use]
    pub fn new(tree: &'tree Tree<'source>, line_ending: LineEnding) -> Self {
        Self {
            tree,
            line_ending,
            matched_bytes: 0,
            output: Vec::new(),
            map: Map::default(),
            origin: None,
            previous: None,
            is_separated: false,
            is_line_ended: false,
        }
    }

    /// Sets which part of the source the following new tokens stand for, if any.
    pub fn attribute(&mut self, origin: Option<Span>) {
        self.origin = origin;
    }

    /// Emits a reserved keyword.
    pub fn keyword(&mut self, keyword: Keyword) {
        self.generated(keyword.into(), keyword.bytes());
    }

    /// Emits punctuation or an operator.
    pub fn symbol(&mut self, symbol: Symbol) {
        self.generated(symbol.into(), symbol.bytes());
    }

    /// Emits a new token or comment with the given spelling.
    pub fn generated(&mut self, kind: TokenKind, bytes: &'tree [u8]) {
        self.append(kind, bytes, None);
    }

    /// Emits a token or comment of the tree.
    pub fn token(&mut self, token: Token) {
        self.append(
            token.kind,
            token.bytes(self.tree.source),
            Some(token.span()),
        );
    }

    /// Emits the tokens, comments and whitespace in a source range that splits none of them.
    pub fn source(&mut self, range: Range<usize>) {
        let tree = self.tree;
        let bounds = [&tree.tokens, &tree.comments].map(|tokens| within(tokens, &range));

        let first = bounds
            .iter()
            .filter_map(|tokens| tokens.first())
            .min_by_key(|token| token.span().start);

        let last = bounds
            .iter()
            .filter_map(|tokens| tokens.last())
            .max_by_key(|token| token.span().start);

        let Some((first, last)) = first.zip(last) else {
            return self.copy_whitespace(range);
        };

        let start = first.span().start;
        let end = last.span().end;
        self.copy_whitespace(range.start..start);
        self.separate(first.bytes(tree.source), Some(start));
        self.copy(Span { start, end });

        self.finish_token(Previous {
            kind: last.kind,
            bytes: last.bytes(tree.source),
            end: Some(end),
        });

        self.copy_whitespace(end..range.end);
    }

    /// Emits whitespace.
    pub fn whitespace(&mut self, bytes: &[u8]) {
        self.write(bytes);
        self.finish_whitespace(bytes);
    }

    /// Emits the requested number of spaces.
    pub fn spaces(&mut self, count: usize) {
        self.write_repeated(b' ', count);
    }

    /// Emits the requested number of tabs.
    pub fn tabs(&mut self, count: usize) {
        self.write_repeated(b'\t', count);
    }

    /// Emits a line ending.
    pub fn newline(&mut self) {
        self.whitespace(self.line_ending.bytes());
    }

    /// Returns the code, borrowing the source if nothing changed.
    #[must_use]
    pub fn finish(mut self) -> Output<'source> {
        self.map.index();
        let source = self.tree.source;

        let text = if !self.output.is_empty() {
            Cow::Owned(self.output)
        } else if self.matched_bytes == source.len() {
            Cow::Borrowed(source)
        } else {
            Cow::Owned(source[..self.matched_bytes].to_vec())
        };

        Output {
            text,
            map: self.map,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.position() == 0
    }

    pub(crate) fn is_in_comment(&self) -> bool {
        !self.is_line_ended
            && self
                .previous
                .is_some_and(|previous| previous.kind == TokenKind::Comment)
    }

    pub(crate) fn is_line_ended(&self) -> bool {
        self.is_line_ended
    }

    fn append(&mut self, kind: TokenKind, bytes: &'tree [u8], source: Option<Span>) {
        if bytes.is_empty() {
            return;
        }

        self.separate(bytes, source.map(|span| span.start));

        if let Some(source) = source {
            self.copy(source);
        } else {
            let start = self.position();
            self.write(bytes);
            let end = self.position();

            if let Some(origin) = self.origin {
                self.map.push(Span { start, end }, origin, false);
            }
        }

        self.finish_token(Previous {
            kind,
            bytes,
            end: source.map(|span| span.end),
        });
    }

    fn separate(&mut self, bytes: &[u8], start: Option<usize>) {
        let Some(previous) = self.previous else {
            return;
        };

        if previous.kind == TokenKind::Comment {
            if !self.is_line_ended {
                self.newline();
            }

            return;
        }

        let is_adjacent = start.is_some() && previous.end == start;

        if !self.is_separated && !is_adjacent && needs_space(previous.kind, previous.bytes, bytes) {
            self.spaces(1);
        }
    }

    fn copy_whitespace(&mut self, range: Range<usize>) {
        let span = Span {
            start: range.start,
            end: range.end,
        };

        let bytes = span.bytes(self.tree.source);

        if self.is_in_comment() && !matches!(bytes, [b'\r' | b'\n', ..]) {
            return;
        }

        self.copy(span);
        self.finish_whitespace(bytes);
    }

    fn copy(&mut self, source: Span) {
        if source.is_empty() {
            return;
        }

        let start = self.position();
        self.write(source.bytes(self.tree.source));
        let end = self.position();
        self.map.push(Span { start, end }, source, true);
    }

    fn finish_token(&mut self, token: Previous<'tree>) {
        self.previous = Some(token);
        self.is_separated = false;
        self.is_line_ended = false;
    }

    fn finish_whitespace(&mut self, bytes: &[u8]) {
        self.is_separated |= !bytes.is_empty();
        self.is_line_ended |= bytes.iter().any(|byte| matches!(*byte, b'\r' | b'\n'));
    }

    fn position(&self) -> usize {
        self.matched_bytes.max(self.output.len())
    }

    fn write(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }

        if self.output.is_empty() && self.tree.source[self.matched_bytes..].starts_with(bytes) {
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

        self.is_separated = true;

        let is_match = self.output.is_empty()
            && self.tree.source[self.matched_bytes..]
                .get(..count)
                .is_some_and(|bytes| bytes.iter().all(|candidate| *candidate == byte));

        if is_match {
            self.matched_bytes += count;
        } else {
            self.materialize();
            self.output.extend(iter::repeat_n(byte, count));
        }
    }

    fn materialize(&mut self) {
        if self.output.is_empty() {
            let source = self.tree.source;
            self.output.reserve(source.len());
            self.output.extend_from_slice(&source[..self.matched_bytes]);
        }
    }
}

fn within<'tree>(tokens: &'tree [Token], range: &Range<usize>) -> &'tree [Token] {
    let start = tokens.partition_point(|token| token.span().start < range.start);
    let end = tokens.partition_point(|token| token.span().start < range.end);

    &tokens[start..end]
}
