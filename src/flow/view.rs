use super::{Block, BlockIndex, Effects, Step};
use crate::groups::Groups;
use crate::semantic::FunctionIndex;
use crate::tree::{NodeIndex, Tag, Tree};

/// What every function of a file does, in the order it happens.
///
/// Steps follow Luau's evaluation order: a function's own local used directly as an operand is read
/// once the operands beside it have been evaluated, a method is looked up after the arguments of its
/// call, and an assignment can store such a local before evaluating the values after it.
#[derive(Debug, Default)]
pub struct Flow {
    pub(super) functions: Vec<u32>,
    pub(super) blocks: Vec<Block>,
    pub(super) steps: Vec<Step>,
    pub(super) predecessors: Groups<BlockIndex>,
    pub(super) effects: Vec<Effects>,
    pub(super) locations: Vec<Option<BlockIndex>>,
}

impl Flow {
    /// Returns the blocks of a function in source order, of which the first runs first.
    pub fn blocks(
        &self,
        function: FunctionIndex,
    ) -> impl DoubleEndedIterator<Item = BlockIndex> + ExactSizeIterator + Clone + use<> {
        let start = self.functions[function.get()] as usize;
        let end = self.functions[function.get() + 1] as usize;

        (start..end).map(BlockIndex::new)
    }

    pub(crate) fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Returns a block by index.
    #[inline]
    #[must_use]
    pub fn block(&self, index: BlockIndex) -> Block {
        self.blocks[index.get()]
    }

    /// Returns the block where a statement or expression starts to run, or where a variable or field
    /// is assigned.
    ///
    /// Returns nothing for other nodes, such as types.
    #[inline]
    #[must_use]
    pub fn locate(&self, node: NodeIndex) -> Option<BlockIndex> {
        self.locations[node.get()]
    }

    /// Returns the steps of a block in the order they run.
    #[must_use]
    pub fn steps(&self, index: BlockIndex) -> &[Step] {
        &self.steps[self.block(index).range()]
    }

    /// Returns the positions of a block's steps that can raise an error.
    ///
    /// Luau cannot handle an error in the function that raises it, so each of them leads out of the
    /// function, after the steps before it have run.
    pub fn raises(&self, index: BlockIndex) -> impl Iterator<Item = usize> {
        self.steps(index)
            .iter()
            .enumerate()
            .filter(|(_, step)| step.effects.can_raise())
            .map(|(position, _)| position)
    }

    /// Returns the blocks that can run right before a block.
    #[must_use]
    pub fn predecessors(&self, index: BlockIndex) -> &[BlockIndex] {
        self.predecessors.get(index.get())
    }

    /// Returns what running a statement or evaluating an expression may do.
    ///
    /// Creating a function does not run its body.
    #[must_use]
    pub fn effects(&self, tree: &Tree<'_>, node: NodeIndex) -> Effects {
        let first = tree.node(node).descendants().next().unwrap_or(node).get();
        let mut position = node.get() + 1;
        let mut effects = Effects::NONE;

        while position > first {
            position -= 1;
            effects |= self.effects[position];
            let node = tree.node(NodeIndex::new(position));

            if node.tag() == Tag::Function
                && let Some(first) = node.descendants().next()
            {
                position = first.get();
            }
        }

        effects
    }
}
