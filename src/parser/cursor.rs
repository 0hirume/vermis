use super::Parser;
use crate::token::{Token, TokenKind};
use crate::tree::{Diagnostic, Extent, TokenIndex};

impl<'source> Parser<'source> {
    /// Returns the current token index.
    #[inline]
    pub(super) fn position(&self) -> TokenIndex {
        self.cursor
    }

    /// Returns the current token.
    #[inline]
    pub(super) fn current(&self) -> Token {
        self.tree.token(self.cursor)
    }

    /// Returns the next token, staying at end-of-input.
    pub(super) fn lookahead(&self) -> Token {
        if self.at(TokenKind::EndOfFile) {
            self.current()
        } else {
            self.tree.token(self.cursor.next())
        }
    }

    /// Tests the current token kind.
    #[inline]
    pub(super) fn at(&self, kind: impl Into<TokenKind>) -> bool {
        self.kind == kind.into()
    }

    /// Tests the next token kind.
    pub(super) fn lookahead_at(&self, kind: impl Into<TokenKind>) -> bool {
        self.lookahead().kind == kind.into()
    }

    /// Tests whether the current token is the given name.
    pub(super) fn named(&self, name: &[u8]) -> bool {
        self.at(TokenKind::Name) && self.is_name(self.current(), name)
    }

    /// Tests whether the next token is the given name.
    pub(super) fn lookahead_named(&self, name: &[u8]) -> bool {
        self.is_name(self.lookahead(), name)
    }

    /// Consumes the current token, staying at end-of-input.
    #[inline]
    pub(super) fn take(&mut self) -> TokenIndex {
        let index = self.cursor;

        if !self.at(TokenKind::EndOfFile) {
            self.cursor = index.next();
            self.kind = self.current().kind;
            self.extent = Extent::Token;
        }

        index
    }

    /// Consumes the current token if its kind matches.
    #[inline]
    pub(super) fn consume(&mut self, kind: impl Into<TokenKind>) -> Option<TokenIndex> {
        self.at(kind).then(|| self.take())
    }

    /// Consumes a matching token or records the given diagnostic.
    pub(super) fn expect(
        &mut self,
        kind: impl Into<TokenKind>,
        message: &'static str,
    ) -> Option<TokenIndex> {
        let token = self.consume(kind);

        if token.is_none() {
            self.report(message);
        }

        token
    }

    /// Reports an error at the current token, preferring lexical errors.
    pub(super) fn report(&mut self, message: &'static str) {
        let token = self.current();

        self.diagnose(Diagnostic {
            span: token.diagnostic_span(),
            message: match token.kind {
                TokenKind::MalformedString => "unterminated string",
                TokenKind::MalformedComment => "unterminated comment",

                TokenKind::InvalidUnicode | TokenKind::InvalidCharacter { .. } => {
                    "unexpected character"
                }

                TokenKind::InvalidInterpolationDoubleBrace => "invalid interpolation delimiter",
                _ => message,
            },
        });
    }

    /// Appends a diagnostic in emission order.
    pub(super) fn diagnose(&mut self, diagnostic: Diagnostic) {
        self.tree.diagnostics.push(diagnostic);
    }

    /// Whether a line ends between the syntax read so far and the current token.
    pub(super) fn follows_newline(&self) -> bool {
        let Some(previous) = self.cursor.previous() else {
            return false;
        };

        let start = self.tree.token(previous).span().end;
        let end = self.current().span().start;

        self.extent == Extent::Token && self.tree.source[start..end].contains(&b'\n')
    }

    /// Returns a token's source bytes.
    pub(super) fn text(&self, token: TokenIndex) -> &'source [u8] {
        self.tree.token(token).bytes(self.tree.source)
    }

    fn is_name(&self, token: Token, name: &[u8]) -> bool {
        token.kind == TokenKind::Name && token.bytes(self.tree.source) == name
    }
}
