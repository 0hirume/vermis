use std::iter::FusedIterator;
use std::ops::Range;
use std::slice::Iter;

use super::field::{Packed, Slot};
use super::storage::Storage;
use super::{ListEntry, NodeIndex, NodeList, TokenIndex};

/// Direct part of a node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Element {
    /// Token that belongs to the node itself.
    Token(TokenIndex),

    /// Child node.
    Node(NodeIndex),
}

#[derive(Clone, Copy)]
pub(crate) enum Part {
    Token(TokenIndex),
    Node(NodeIndex),
    List(NodeList),
}

#[derive(Clone, Debug)]
pub(crate) struct Parts<'tree> {
    slots: Iter<'static, Slot>,
    fields: &'tree [u32],
}

impl<'tree> Parts<'tree> {
    pub(super) fn new(storage: &'tree Storage, index: NodeIndex) -> Self {
        Self {
            slots: storage.record(index).tag.slots().iter(),
            fields: storage.fields(index),
        }
    }

    fn take<T: Packed>(&mut self) -> T {
        let (field, rest) = T::unpack(self.fields);
        self.fields = rest;

        field
    }
}

impl Iterator for Parts<'_> {
    type Item = Option<Part>;

    #[inline]
    fn next(&mut self) -> Option<Option<Part>> {
        Some(match self.slots.next()? {
            Slot::Token => self.take::<Option<_>>().map(Part::Token),
            Slot::Node => self.take::<Option<_>>().map(Part::Node),
            Slot::List => Some(Part::List(self.take())),
        })
    }
}

/// Tokens and children of a node in source order.
#[derive(Clone, Debug)]
pub struct Elements<'tree> {
    storage: &'tree Storage,
    parts: Parts<'tree>,
    entries: Iter<'tree, ListEntry>,

    /// Separator after the list entry that was returned last.
    separator: Option<TokenIndex>,
}

impl<'tree> Elements<'tree> {
    pub(super) fn new(storage: &'tree Storage, index: NodeIndex) -> Self {
        Self {
            storage,
            parts: Parts::new(storage, index),
            entries: [].iter(),
            separator: None,
        }
    }
}

impl Iterator for Elements<'_> {
    type Item = Element;

    fn next(&mut self) -> Option<Element> {
        loop {
            if let Some(separator) = self.separator.take() {
                return Some(Element::Token(separator));
            }

            if let Some(entry) = self.entries.next() {
                self.separator = entry.separator;

                return Some(Element::Node(entry.node));
            }

            match self.parts.next()? {
                Some(Part::Token(token)) => return Some(Element::Token(token)),
                Some(Part::Node(node)) => return Some(Element::Node(node)),
                Some(Part::List(list)) => self.entries = self.storage.list(list).iter(),
                None => {}
            }
        }
    }
}

impl FusedIterator for Elements<'_> {}

/// Direct children of a node in source order.
#[derive(Clone, Debug)]
pub struct Children<'tree>(Elements<'tree>);

impl<'tree> Children<'tree> {
    pub(super) fn new(storage: &'tree Storage, index: NodeIndex) -> Self {
        Self(Elements::new(storage, index))
    }
}

impl Iterator for Children<'_> {
    type Item = NodeIndex;

    fn next(&mut self) -> Option<NodeIndex> {
        self.0.find_map(|element| match element {
            Element::Node(node) => Some(node),
            Element::Token(_) => None,
        })
    }
}

impl FusedIterator for Children<'_> {}

/// Nodes below a node, in child-before-parent order.
#[derive(Clone, Debug)]
pub struct Descendants(Range<usize>);

impl Descendants {
    pub(super) fn new(storage: &Storage, index: NodeIndex) -> Self {
        let mut first = index;

        while let Some(child) = Children::new(storage, first).next() {
            first = child;
        }

        Self(first.get()..index.get())
    }
}

impl Iterator for Descendants {
    type Item = NodeIndex;

    fn next(&mut self) -> Option<NodeIndex> {
        self.0.next().map(NodeIndex::new)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for Descendants {
    fn next_back(&mut self) -> Option<NodeIndex> {
        self.0.next_back().map(NodeIndex::new)
    }
}

impl ExactSizeIterator for Descendants {}

impl FusedIterator for Descendants {}
