use std::iter::Flatten;
use std::{array, ops::Range};

use super::BlockIndex;
use crate::tree::NodeIndex;

/// Steps that run one after another, and where control goes next.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub(super) start: u32,
    pub(super) end: u32,

    /// How the block ends.
    pub exit: Exit,

    /// Whether some path leads from the start of the function to the block.
    pub is_reachable: bool,
}

impl Block {
    pub(super) fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// How a block ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Exit<Target = BlockIndex> {
    /// Continues in another block.
    Jump(Target),

    /// Continues depending on whether a value is truthy.
    Branch {
        /// Expression that decides.
        condition: NodeIndex,

        /// Where control goes unless the value is false or nil.
        truthy: Target,

        /// Where control goes if the value is false or nil.
        falsy: Target,
    },

    /// Continues depending on whether a `for` loop has another round.
    Loop {
        /// Start of the body.
        body: Target,

        /// Code after the loop.
        after: Target,
    },

    /// Leaves the function through a return statement, or at its end if there is none.
    Return(Option<NodeIndex>),

    /// Raises an error through a call to `error`.
    Raise(NodeIndex),
}

impl<Target> Exit<Target> {
    /// Returns every block that can run next.
    pub fn successors(self) -> Flatten<array::IntoIter<Option<Target>, 2>> {
        let successors = match self {
            Self::Jump(target) => [Some(target), None],
            Self::Branch { truthy, falsy, .. } => [Some(truthy), Some(falsy)],
            Self::Loop { body, after } => [Some(body), Some(after)],
            Self::Return(_) | Self::Raise(_) => [None, None],
        };

        successors.into_iter().flatten()
    }

    pub(super) fn map<Other>(self, target: impl Fn(Target) -> Other) -> Exit<Other> {
        match self {
            Self::Jump(next) => Exit::Jump(target(next)),

            Self::Branch {
                condition,
                truthy,
                falsy,
            } => Exit::Branch {
                condition,
                truthy: target(truthy),
                falsy: target(falsy),
            },

            Self::Loop { body, after } => Exit::Loop {
                body: target(body),
                after: target(after),
            },

            Self::Return(statement) => Exit::Return(statement),
            Self::Raise(call) => Exit::Raise(call),
        }
    }
}
