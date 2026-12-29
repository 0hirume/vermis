use super::{BindingIndex, ScopeIndex};
use crate::tree::NodeIndex;

/// Whether a name stands for a value or a type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Space {
    /// Exists at runtime.
    Value,

    /// Exists while checking types.
    Type,
}

/// What introduces a name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingKind {
    /// `local` or `const` variable.
    Variable,

    /// `local`, `const` or exported function.
    Function,

    /// `local`, `const` or exported class.
    Class,

    /// Function parameter.
    Parameter,

    /// `self` in a function declared with a colon.
    Receiver,

    /// Variable of a `for` loop.
    Loop,

    /// Value from outside the file, or one that it assigns without declaring.
    Global,

    /// Type alias.
    Alias,

    /// Type function.
    TypeFunction,

    /// Type of a class's instances, which has the name of the class.
    Instance,

    /// Extern type.
    Extern,

    /// Generic type.
    Generic,

    /// Generic type pack.
    Pack,

    /// Type from outside the file.
    GlobalType,
}

impl BindingKind {
    /// Returns whether the name stands for a value or a type.
    #[must_use]
    pub fn space(self) -> Space {
        match self {
            Self::Variable
            | Self::Function
            | Self::Class
            | Self::Parameter
            | Self::Receiver
            | Self::Loop
            | Self::Global => Space::Value,

            Self::Alias
            | Self::TypeFunction
            | Self::Instance
            | Self::Extern
            | Self::Generic
            | Self::Pack
            | Self::GlobalType => Space::Type,
        }
    }

    pub(crate) fn is_variable(self) -> bool {
        self != Self::Global && self.space() == Space::Value
    }
}

/// How a file changes a variable after its declaration.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Mutability {
    /// Never.
    Fixed,

    /// Only in the function that declares it.
    Reassigned,

    /// In a nested function, which may run during any call.
    Shared,
}

/// Name that a file declares or takes from outside.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    /// Name node, which a receiver does not have. For a global, the first use.
    pub name: Option<NodeIndex>,

    /// Statement, function or generic that declares the name, which a global may lack.
    pub declaration: Option<NodeIndex>,

    /// Expression or function that alone gives the variable its first value.
    pub value: Option<NodeIndex>,

    /// Scope that the name belongs to.
    pub scope: ScopeIndex,

    /// Binding of the same name that this one hides.
    pub shadows: Option<BindingIndex>,

    /// What introduces the name.
    pub kind: BindingKind,

    /// How the file changes the variable after its declaration.
    pub mutability: Mutability,

    /// Whether reassignment is an error.
    pub is_constant: bool,

    /// Whether other modules can see the name.
    pub is_exported: bool,
}
