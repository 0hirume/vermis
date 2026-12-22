use super::Parser;
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{ListEntry, NodeIndex, Tag, syntax};

/// Keywords that end a nested block.
pub(super) const BLOCK_ENDS: &[TokenKind] = &[
    TokenKind::Keyword(Keyword::End),
    TokenKind::Keyword(Keyword::Else),
    TokenKind::Keyword(Keyword::ElseIf),
    TokenKind::Keyword(Keyword::Until),
];

impl Parser<'_> {
    pub(super) fn block(&mut self, stops: &[Keyword]) -> NodeIndex {
        let scope = self.scopes.enter();
        let block = self.unscoped_block(stops);
        self.scopes.leave(scope);

        block
    }

    /// Parses a block whose locals stay in scope after it ends.
    pub(super) fn unscoped_block(&mut self, stops: &[Keyword]) -> NodeIndex {
        self.block_depth += 1;
        let start = self.position();
        let mark = self.pending.len();
        let mut terminal = false;

        while !self.is_block_complete(stops) {
            if terminal {
                self.report("statement follows a block-ending statement");
            }

            terminal = self.block_item(stops);
        }

        let statements = self.finish_list(mark);
        self.block_depth -= 1;

        self.append_node(start, syntax::Block { statements })
    }

    pub(super) fn at_block_end(&self) -> bool {
        self.at(TokenKind::EndOfFile) || BLOCK_ENDS.contains(&self.kind)
    }

    fn is_block_complete(&self, stops: &[Keyword]) -> bool {
        match self.kind {
            TokenKind::EndOfFile => true,

            TokenKind::Keyword(keyword) => {
                stops.contains(&keyword) || (!stops.is_empty() && self.at_block_end())
            }

            _ => false,
        }
    }

    /// Parses a statement onto the pending stack, returning whether it must end its block.
    fn block_item(&mut self, stops: &[Keyword]) -> bool {
        let start = self.position();
        let checkpoint = self.checkpoint();

        let terminal = match self.statement() {
            Ok(node) => {
                let separator = self.consume(Symbol::Semicolon);
                self.pending.push(ListEntry { node, separator });

                matches!(
                    self.node(node).tag(),
                    Tag::Return | Tag::Break | Tag::Continue
                )
            }

            Err(message) => {
                let stops = if stops.is_empty() { &[] } else { BLOCK_ENDS };

                let node = self.recover_failed(checkpoint, start, message, stops);
                self.push_item(node);

                false
            }
        };

        self.skip_stalled(start);

        terminal
    }
}
