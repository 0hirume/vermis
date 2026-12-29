use std::ops::Range;

use super::kind::{Syntax, Tag, load};
use super::{ListEntry, NodeIndex, NodeKind, NodeList, TokenIndex};

/// Packed nodes in child-before-parent order.
#[derive(Debug, Default)]
pub(crate) struct Storage {
    records: Vec<Record>,
    words: Vec<u32>,
    entries: Vec<ListEntry>,
}

/// Fixed-size part of a packed node.
#[derive(Clone, Copy, Debug)]
pub(super) struct Record {
    start: u32,
    end: u32,
    data: u32,
    pub(super) tag: Tag,
    pub(super) extent: Extent,
}

/// Where a node's source range ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Extent {
    /// At the end of the node's last token.
    Token,

    /// At the start of the token after the node.
    Gap,
}

/// Storage lengths to restore when discarding nodes.
#[derive(Clone, Copy)]
pub(crate) struct Checkpoint {
    records: usize,
    words: usize,
    entries: usize,
}

impl Record {
    /// Returns the positions of the node's tokens.
    pub(super) fn tokens(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

impl Storage {
    /// Removes every node, leaving room for those of a source with `tokens` tokens.
    pub(crate) fn reset(&mut self, tokens: usize) {
        self.records.clear();
        self.records.reserve(tokens);
        self.words.clear();
        self.words.reserve(tokens);
        self.entries.clear();
        self.entries.reserve(tokens / 2);
    }

    /// Appends a node covering `tokens`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn push<T: Syntax>(
        &mut self,
        syntax: T,
        tokens: Range<TokenIndex>,
        extent: Extent,
    ) -> NodeIndex {
        let index = NodeIndex::new(self.records.len());
        let data = syntax.pack(&mut self.words);

        self.records.push(Record {
            start: tokens.start.0.get() - 1,
            end: tokens.end.0.get() - 1,
            data,
            tag: T::TAG,
            extent,
        });

        index
    }

    /// Appends a list of nodes.
    pub(crate) fn push_list(&mut self, entries: &[ListEntry]) -> NodeList {
        let start = self.entries.len();
        self.entries.extend_from_slice(entries);

        NodeList::new(start, self.entries.len())
    }

    pub(crate) fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            records: self.records.len(),
            words: self.words.len(),
            entries: self.entries.len(),
        }
    }

    /// Discards everything stored since the checkpoint.
    pub(crate) fn rollback(&mut self, checkpoint: Checkpoint) {
        self.records.truncate(checkpoint.records);
        self.words.truncate(checkpoint.words);
        self.entries.truncate(checkpoint.entries);
    }

    /// Checks that every offset stored in a node fits its 32 bits.
    ///
    /// # Panics
    /// Panics if the storage has outgrown them.
    pub(crate) fn check_offsets(&self) {
        let length = self.words.len().max(self.entries.len());

        assert!(u32::try_from(length).is_ok(), "syntax storage overflow");
    }

    pub(super) fn len(&self) -> usize {
        self.records.len()
    }

    pub(super) fn entries(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub(super) fn record(&self, index: NodeIndex) -> Record {
        self.records[index.get()]
    }

    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(super) fn kind(&self, index: NodeIndex) -> NodeKind {
        let record = &self.records[index.get()];

        NodeKind::unpack(record.tag, &record.data, &self.words)
    }

    /// Returns the packed fields of a node.
    pub(super) fn fields(&self, index: NodeIndex) -> &[u32] {
        let record = &self.records[index.get()];

        load(record.tag.slots(), &record.data, &self.words)
    }

    #[inline]
    pub(super) fn list(&self, list: NodeList) -> &[ListEntry] {
        &self.entries[list.range()]
    }
}
