use crate::tree::NodeIndex;

/// What is known about a value before running the code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// Always nil.
    Nil,

    /// Always the same boolean.
    Boolean(bool),

    /// Always the same number.
    Number(f64),

    /// Always the string of a literal.
    String(NodeIndex),

    /// Function that a node creates.
    Function(NodeIndex),

    /// Table that a constructor creates.
    Table(NodeIndex),

    /// Neither false nor nil.
    Truthy,

    /// Either false or nil.
    Falsy,

    /// Anything.
    Unknown,
}

impl Value {
    /// Returns whether a condition holds for the value, if that is known.
    #[must_use]
    pub fn truthiness(self) -> Option<bool> {
        match self {
            Self::Boolean(boolean) => Some(boolean),
            Self::Nil | Self::Falsy => Some(false),

            Self::Number(_)
            | Self::String(_)
            | Self::Function(_)
            | Self::Table(_)
            | Self::Truthy => Some(true),

            Self::Unknown => None,
        }
    }

    pub(super) fn is_same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Number(left), Self::Number(right)) => left.to_bits() == right.to_bits(),
            _ => self == other,
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        if self.is_same(other) {
            return self;
        }

        match (self.truthiness(), other.truthiness()) {
            (Some(true), Some(true)) => Self::Truthy,
            (Some(false), Some(false)) => Self::Falsy,
            _ => Self::Unknown,
        }
    }
}
