use super::ScopeIndex;
use crate::tree::NodeIndex;

/// What code does with a name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    /// Uses the value.
    Read,

    /// Uses the value to reach a field that it assigns.
    Mutate,

    /// Replaces the value.
    Write,

    /// Replaces the value with one computed from it.
    Update,

    /// Uses only the type.
    Inspect,
}

impl Access {
    /// Whether the variable has another value afterwards.
    #[must_use]
    pub fn is_reassignment(self) -> bool {
        matches!(self, Self::Write | Self::Update)
    }
}

/// Use of a name apart from its declaration.
#[derive(Clone, Copy, Debug)]
pub struct Reference {
    /// Name node.
    pub node: NodeIndex,

    /// Scope that the name appears in.
    pub scope: ScopeIndex,

    /// What the code does with the name.
    pub access: Access,
}
