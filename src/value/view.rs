use super::index::KnownIndex;
use super::{Definition, DefinitionIndex, Operand, Value};
use crate::flow::BlockIndex;
use crate::groups::Groups;
use crate::tree::{NodeIndex, Tree};

/// Where the variables of a file get their values, and what is known about those.
///
/// Only locals that no nested function reassigns have definitions. A nested function sees them if
/// nothing reassigns the variable at all.
#[derive(Debug, Default)]
pub struct Values {
    pub(super) definitions: Vec<Definition>,
    pub(super) operands: Groups<Operand>,
    pub(super) names: Vec<Option<DefinitionIndex>>,
    pub(super) reads: Groups<NodeIndex>,
    pub(super) used: Vec<bool>,
    pub(super) slots: Vec<Option<KnownIndex>>,
    pub(super) known: Vec<Value>,
    pub(super) executed: Vec<bool>,
}

impl Values {
    /// Returns every definition.
    pub fn definitions(
        &self,
    ) -> impl DoubleEndedIterator<Item = DefinitionIndex> + ExactSizeIterator + use<> {
        (0..self.definitions.len()).map(DefinitionIndex::new)
    }

    /// Returns a definition by index.
    #[inline]
    #[must_use]
    pub fn definition(&self, index: DefinitionIndex) -> Definition {
        self.definitions[index.get()]
    }

    /// Returns the definitions that meet at a merge, or nothing for a write.
    #[must_use]
    pub fn operands(&self, index: DefinitionIndex) -> &[Operand] {
        self.operands.get(index.get())
    }

    /// Returns the definition that a name reads, or that the node of a write step makes.
    #[inline]
    #[must_use]
    pub fn resolve(&self, node: NodeIndex) -> Option<DefinitionIndex> {
        self.names[node.get()]
    }

    /// Returns the names that read a definition directly, rather than through a merge.
    #[must_use]
    pub fn reads(&self, index: DefinitionIndex) -> &[NodeIndex] {
        self.reads.get(index.get())
    }

    /// Whether a name can read the definition, including through merges and nested functions.
    #[must_use]
    pub fn is_used(&self, index: DefinitionIndex) -> bool {
        self.used[index.get()]
    }

    /// Whether control can reach a block, given the known values.
    #[must_use]
    pub fn is_executed(&self, index: BlockIndex) -> bool {
        self.executed[index.get()]
    }

    /// Returns what is known about the first value of an expression.
    ///
    /// Returns nothing for code that never runs, for a condition's logical operators, which only
    /// choose where control goes, and for other nodes.
    #[must_use]
    pub fn value(&self, tree: &Tree<'_>, node: NodeIndex) -> Option<Value> {
        self.slots[tree.ungrouped(node).get()].map(|slot| self.known[slot.get()])
    }
}
