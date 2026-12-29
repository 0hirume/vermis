use super::GroupIndex;
use super::sets::Sets;
use crate::groups::Groups;
use crate::semantic::BindingIndex;
use crate::tree::{NodeIndex, Tree};

/// Which variables and expressions of a file may hold the same table.
///
/// Each belongs to a group, whatever the order that the code runs in. Values in different groups are
/// different tables unless both groups escape.
#[derive(Debug, Default)]
pub struct Aliases {
    pub(super) sets: Sets,
    pub(super) numbers: Vec<Option<GroupIndex>>,
    pub(super) variables: Vec<Option<GroupIndex>>,
    pub(super) expressions: Vec<Option<GroupIndex>>,
    pub(super) escaped: Vec<bool>,
    pub(super) bindings: Groups<BindingIndex>,
    pub(super) tables: Groups<NodeIndex>,
    pub(super) writes: Groups<NodeIndex>,
}

impl Aliases {
    /// Returns every group.
    pub fn groups(
        &self,
    ) -> impl DoubleEndedIterator<Item = GroupIndex> + ExactSizeIterator + use<> {
        (0..self.escaped.len()).map(GroupIndex::new)
    }

    /// Returns the group of a variable, which globals and types lack.
    #[inline]
    #[must_use]
    pub fn variable(&self, binding: BindingIndex) -> Option<GroupIndex> {
        self.variables[binding.get()]
    }

    /// Returns the group of an expression's first value, or nothing if that is never a table.
    #[must_use]
    pub fn expression(&self, tree: &Tree<'_>, node: NodeIndex) -> Option<GroupIndex> {
        self.expressions[tree.ungrouped(node).get()]
    }

    /// Returns the variables that may hold a table of the group.
    #[must_use]
    pub fn bindings(&self, group: GroupIndex) -> &[BindingIndex] {
        self.bindings.get(group.get())
    }

    /// Returns the constructors whose tables belong to the group.
    #[must_use]
    pub fn tables(&self, group: GroupIndex) -> &[NodeIndex] {
        self.tables.get(group.get())
    }

    /// Returns the nodes that assign a field of a table in the group, apart from its constructor.
    #[must_use]
    pub fn writes(&self, group: GroupIndex) -> &[NodeIndex] {
        self.writes.get(group.get())
    }

    /// Whether code can reach tables of the group without its variables.
    ///
    /// That is the case once a table comes from a call or another table, or is passed, returned or
    /// stored in one. Such a table can also change without any of the group's writes.
    #[must_use]
    pub fn escapes(&self, group: GroupIndex) -> bool {
        self.escaped[group.get()]
    }

    /// Whether a table of one group may be the same as a table of the other.
    #[must_use]
    pub fn may_alias(&self, first: GroupIndex, second: GroupIndex) -> bool {
        first == second || self.escapes(first) && self.escapes(second)
    }
}
