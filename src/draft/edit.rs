use super::Draft;
use crate::tree::NodeIndex;

#[derive(Debug, Default)]
pub(super) struct Edit {
    pub(super) change: Change,
    pub(super) before: Vec<NodeIndex>,
    pub(super) after: Vec<NodeIndex>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Change {
    #[default]
    Keep,

    Replace(NodeIndex),
    Remove,
}

impl Edit {
    pub(super) fn is_empty(&self) -> bool {
        matches!(self.change, Change::Keep) && self.before.is_empty() && self.after.is_empty()
    }
}

impl Draft<'_, '_> {
    /// Puts another node in a node's place, instead of any earlier replacement.
    ///
    /// Inside the replacement, the replaced node stands for itself, so that it can be wrapped. Nodes
    /// that replace each other trade places.
    pub fn replace(&mut self, node: NodeIndex, replacement: NodeIndex) {
        self.edit(node).change = if node == replacement {
            Change::Keep
        } else {
            Change::Replace(replacement)
        };
    }

    /// Removes a statement or another list entry, along with its separator and the comments that
    /// lead up to it or share its last line.
    ///
    /// Comments at the start of the file stay. A removed node that is inserted elsewhere moves there
    /// with its comments.
    pub fn remove(&mut self, node: NodeIndex) {
        self.edit(node).change = Change::Remove;
    }

    /// Inserts a statement or another list entry before one, after any inserted there earlier.
    ///
    /// This has no effect on a node outside a list. Replace an empty list's node to fill it.
    pub fn insert_before(&mut self, node: NodeIndex, inserted: NodeIndex) {
        self.edit(node).before.push(inserted);
    }

    /// Inserts a statement or another list entry after one, after any inserted there earlier.
    ///
    /// This has no effect on a node outside a list. Replace an empty list's node to fill it.
    pub fn insert_after(&mut self, node: NodeIndex, inserted: NodeIndex) {
        self.edit(node).after.push(inserted);
    }

    fn edit(&mut self, node: NodeIndex) -> &mut Edit {
        self.edits.entry(node).or_default()
    }
}
