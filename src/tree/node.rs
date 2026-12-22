use std::ops::Range;

use super::kind::Tag;
use super::storage::Extent;
use super::walk::{Children, Descendants, Elements};
use super::{NodeIndex, NodeKind, TokenIndex, Tree};
use crate::token::Span;

/// Node of a syntax tree.
#[derive(Clone, Copy, Debug)]
pub struct Node<'tree> {
    tree: &'tree Tree<'tree>,
    index: NodeIndex,
}

impl<'tree> Node<'tree> {
    #[inline]
    pub(super) fn new(tree: &'tree Tree<'_>, index: NodeIndex) -> Self {
        Self { tree, index }
    }

    /// Returns the node's kind without decoding its fields.
    #[inline]
    #[must_use]
    pub fn tag(self) -> Tag {
        self.tree.storage.record(self.index).tag
    }

    /// Returns the node's syntax.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[must_use]
    pub fn kind(self) -> NodeKind {
        self.tree.storage.kind(self.index)
    }

    /// Returns the node's source byte range.
    #[must_use]
    pub fn span(self) -> Span {
        let record = self.tree.storage.record(self.index);

        if record.tag == Tag::Root {
            return Span {
                start: 0,
                end: self.tree.source.len(),
            };
        }

        let tokens = record.tokens();
        let start = self.tree.tokens[tokens.start].span().start;

        let end = if tokens.is_empty() {
            start
        } else if record.extent == Extent::Gap {
            self.tree.tokens[tokens.end].span().start
        } else {
            self.tree.tokens[tokens.end - 1].span().end
        };

        Span { start, end }
    }

    /// Returns the node's token range.
    #[must_use]
    pub fn tokens(self) -> Range<TokenIndex> {
        let tokens = self.tree.storage.record(self.index).tokens();

        TokenIndex::new(tokens.start)..TokenIndex::new(tokens.end)
    }

    /// Returns the node's own tokens and its direct children in source order.
    #[must_use]
    pub fn elements(self) -> Elements<'tree> {
        Elements::new(&self.tree.storage, self.index)
    }

    /// Returns the node's direct children in source order.
    #[must_use]
    pub fn children(self) -> Children<'tree> {
        Children::new(&self.tree.storage, self.index)
    }

    /// Returns every node below this one, in child-before-parent order.
    #[must_use]
    pub fn descendants(self) -> Descendants {
        Descendants::new(&self.tree.storage, self.index)
    }
}
