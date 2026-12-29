use super::{FunctionIndex, ScopeIndex};
use crate::tree::NodeIndex;

/// Part of a file whose declarations are not visible outside it.
#[derive(Clone, Copy, Debug)]
pub struct Scope {
    /// Enclosing scope, which that of the module lacks.
    pub parent: Option<ScopeIndex>,

    /// Statement, function, expression or type that the scope covers.
    pub node: NodeIndex,

    /// Innermost function around the scope.
    pub function: FunctionIndex,
}

/// Module, or function with a body.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// Function node, or the root for the module.
    pub node: NodeIndex,

    /// Enclosing function, which the module lacks.
    pub parent: Option<FunctionIndex>,
}
