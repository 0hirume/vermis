use super::build::Checkpoint;
use super::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{Extent, NodeIndex, TokenIndex, syntax};

/// Nesting depth at which statements and other syntax stop recursing.
const NESTING_LIMIT: usize = 256;

/// Nesting depth at which expressions and type annotations stop recursing.
pub(super) const EXPRESSION_NESTING_LIMIT: usize = 128;

impl Parser<'_> {
    /// Runs a parser, replacing failed syntax with a missing node.
    pub(super) fn required(&mut self, parse: impl FnOnce(&mut Self) -> Parsed) -> NodeIndex {
        let checkpoint = self.checkpoint();

        match parse(self) {
            Ok(node) => node,

            Err(message) => {
                self.rollback(checkpoint);

                self.missing(message)
            }
        }
    }

    /// Runs a parser within the syntax nesting limit.
    pub(super) fn nested(&mut self, parse: impl FnOnce(&mut Self) -> Parsed) -> Parsed {
        self.nested_within(NESTING_LIMIT, parse)
    }

    /// Runs a parser unless the nesting depth has reached `limit`.
    pub(super) fn nested_within(
        &mut self,
        limit: usize,
        parse: impl FnOnce(&mut Self) -> Parsed,
    ) -> Parsed {
        if self.depth >= limit {
            return Err("syntax nesting limit exceeded");
        }

        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;

        result
    }

    /// Reports an error and inserts a zero-width missing node at the current token.
    pub(super) fn missing(&mut self, message: &'static str) -> NodeIndex {
        self.extent = Extent::Gap;

        self.missing_at(self.cursor, message)
    }

    /// Replaces failed syntax with a missing node and returns an error node over the skipped tokens.
    pub(super) fn recover_failed(
        &mut self,
        checkpoint: Checkpoint,
        start: TokenIndex,
        message: &'static str,
        stops: &[TokenKind],
    ) -> NodeIndex {
        self.rollback(checkpoint);
        let node = self.missing_at(start, message);
        self.push_item(node);

        self.recover(start, stops)
    }

    /// Consumes one token as an error item when a list item made no progress.
    pub(super) fn skip_stalled(&mut self, start: TokenIndex) {
        if self.cursor == start {
            let token = self.take();
            let node = self.append_node(token, syntax::Error {});
            self.push_item(node);
        }
    }

    fn missing_at(&mut self, position: TokenIndex, message: &'static str) -> NodeIndex {
        self.report(message);

        self.tree
            .storage
            .push(syntax::Missing {}, position..position, Extent::Gap)
    }

    /// Consumes erroneous syntax up to a recovery boundary.
    fn recover(&mut self, start: TokenIndex, stops: &[TokenKind]) -> NodeIndex {
        while !self.at(TokenKind::EndOfFile) && !stops.contains(&self.kind) {
            if self.consume(Symbol::Semicolon).is_some() {
                break;
            }

            if self.cursor > start && (self.follows_newline() || self.at_statement()) {
                break;
            }

            self.take();
        }

        self.append_node(start, syntax::Error {})
    }

    /// Whether the current token most likely starts a statement.
    fn at_statement(&self) -> bool {
        matches!(
            self.kind,
            TokenKind::Keyword(
                Keyword::Local
                    | Keyword::Function
                    | Keyword::If
                    | Keyword::While
                    | Keyword::For
                    | Keyword::Return
            )
        )
    }
}
