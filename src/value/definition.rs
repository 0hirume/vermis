use super::DefinitionIndex;
use crate::flow::BlockIndex;
use crate::semantic::BindingIndex;
use crate::tree::NodeIndex;

/// Point from which a variable has a particular value.
#[derive(Clone, Copy, Debug)]
pub struct Definition {
    /// Variable that has the value.
    pub binding: BindingIndex,

    /// Where the value comes from.
    pub origin: Origin,
}

/// What gives a variable its value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    /// Step that stores into the variable, by its node.
    Write(NodeIndex),

    /// Start of a block that paths with different definitions lead to.
    Merge(BlockIndex),
}

/// Definition that one path brings to a merge.
#[derive(Clone, Copy, Debug)]
pub struct Operand {
    /// Block that the path comes from.
    pub block: BlockIndex,

    /// Definition at the end of the block, which is absent if the path skips the declaration.
    pub definition: Option<DefinitionIndex>,
}
