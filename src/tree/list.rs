use std::ops::Range;

use super::{NodeIndex, TokenIndex};

/// Range of entries in a tree's list storage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NodeList {
    pub(super) start: u32,
    pub(super) end: u32,
}

impl NodeList {
    pub(crate) const EMPTY: Self = Self { start: 0, end: 0 };

    pub(super) fn new(start: usize, end: usize) -> Self {
        Self {
            start: start as u32,
            end: end as u32,
        }
    }

    /// Returns the number of entries.
    #[must_use]
    pub fn len(self) -> usize {
        self.range().len()
    }

    /// Whether the list has no entries.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    pub(super) fn offset(self, count: usize) -> Self {
        Self::new(self.start as usize + count, self.end as usize + count)
    }

    pub(super) fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// Node and its trailing separator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ListEntry {
    /// List element node.
    pub node: NodeIndex,

    /// Trailing separator token.
    pub separator: Option<TokenIndex>,
}
