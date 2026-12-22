use super::Parser;
use crate::token::Symbol;
use crate::tree::{self, Extent, ListEntry, Node, NodeIndex, NodeList, Syntax, TokenIndex};

/// Storage lengths to restore when discarding failed syntax.
#[derive(Clone, Copy)]
pub(super) struct Checkpoint {
    storage: tree::Checkpoint,
    pending: usize,
}

impl Parser<'_> {
    /// Returns a previously constructed node.
    pub(super) fn node(&self, index: NodeIndex) -> Node<'_> {
        self.tree.node(index)
    }

    /// Appends a node covering tokens consumed since `start`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(super) fn append_node(&mut self, start: TokenIndex, syntax: impl Syntax) -> NodeIndex {
        debug_assert!(start <= self.cursor);

        if start == self.cursor {
            self.extent = Extent::Gap;
        }

        self.tree
            .storage
            .push(syntax, start..self.cursor, self.extent)
    }

    /// Moves list entries pushed onto the pending stack since `mark` into list storage.
    pub(super) fn finish_list(&mut self, mark: usize) -> NodeList {
        let list = self.tree.storage.push_list(&self.pending[mark..]);
        self.pending.truncate(mark);

        list
    }

    /// Stores a list holding one entry without a separator.
    pub(super) fn single_list(&mut self, node: NodeIndex) -> NodeList {
        self.tree.storage.push_list(&[ListEntry {
            node,
            separator: None,
        }])
    }

    /// Pushes a list entry without a separator onto the pending stack.
    pub(super) fn push_item(&mut self, node: NodeIndex) {
        self.pending.push(ListEntry {
            node,
            separator: None,
        });
    }

    /// Parses items separated by a symbol into a list.
    pub(super) fn separated(
        &mut self,
        separator: Symbol,
        mut item: impl FnMut(&mut Self) -> NodeIndex,
    ) -> NodeList {
        let first = item(self);

        self.separated_from(first, separator, item)
    }

    /// Parses items separated by a symbol into a list that starts with an already parsed item.
    pub(super) fn separated_from(
        &mut self,
        first: NodeIndex,
        separator: Symbol,
        mut item: impl FnMut(&mut Self) -> NodeIndex,
    ) -> NodeList {
        if !self.at(separator) {
            return self.single_list(first);
        }

        let mark = self.pending.len();
        let mut node = first;

        loop {
            let separator = self.consume(separator);
            self.pending.push(ListEntry { node, separator });

            if separator.is_none() {
                return self.finish_list(mark);
            }

            node = item(self);
        }
    }

    /// Records storage lengths for a later rollback.
    #[inline]
    pub(super) fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            storage: self.tree.storage.checkpoint(),
            pending: self.pending.len(),
        }
    }

    /// Discards syntax built since the checkpoint.
    pub(super) fn rollback(&mut self, checkpoint: Checkpoint) {
        self.tree.storage.rollback(checkpoint.storage);
        self.pending.truncate(checkpoint.pending);
    }
}
