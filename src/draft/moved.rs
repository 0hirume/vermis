use std::ops::Range;

use super::edit::Change;
use super::spacing::Spacing;
use super::task::Task;
use super::writer::Writer;
use crate::token::{Symbol, TokenKind};
use crate::tree::{NodeIndex, Tag, TokenIndex};

impl Writer<'_, '_, '_> {
    pub(super) fn moved_leading(&mut self, node: NodeIndex) {
        if let Some(tokens) = self.moved_tokens(node) {
            self.leading_comments(tokens.start);
        }
    }

    pub(super) fn moved_trailing(&mut self, parent: Tag, node: NodeIndex) {
        let Some(tokens) = self.moved_tokens(node) else {
            return;
        };

        let is_separated = match self.draft.layer.token(tokens.end).0 {
            TokenKind::Symbol(Symbol::Comma) => true,

            TokenKind::Symbol(Symbol::Semicolon) => {
                matches!(parent, Tag::Block | Tag::Table | Tag::TypeTable)
            }

            _ => false,
        };

        let separator = is_separated.then_some(tokens.end);
        let trailing = tokens.end.previous().into_iter().chain(separator);
        self.pending.extend(trailing.map(Task::Trailing));
    }

    pub(super) fn leading_comments(&mut self, token: TokenIndex) {
        for (comment, ends_line) in self.draft.comments(token) {
            let spacing = if ends_line {
                Spacing::Line
            } else {
                Spacing::Space
            };

            self.pending
                .extend([Task::Comment(comment), Task::Space(spacing)]);
        }
    }

    fn moved_tokens(&self, node: NodeIndex) -> Option<Range<TokenIndex>> {
        let is_removed = matches!(self.edit(node)?.change, Change::Remove);

        self.draft.tokens(node).filter(|_| is_removed)
    }
}
