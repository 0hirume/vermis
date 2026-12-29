use std::ops::{BitOr, BitOrAssign};

pub(super) const FALLIBLE: Effects = Effects::METAMETHODS.union(Effects::RAISES);

pub(super) const LOADS: Effects = Effects::READS.union(FALLIBLE);

pub(super) const STORES: Effects = Effects::WRITES.union(FALLIBLE);

/// What code may do besides computing a value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Effects(u8);

impl Effects {
    /// Nothing.
    pub const NONE: Self = Self(0);

    /// Depends on a variable or table that other code can change.
    pub const READS: Self = Self(1 << 0);

    /// Changes a variable or table.
    pub const WRITES: Self = Self(1 << 1);

    /// Creates a table, function or class, which differs from any other.
    pub const ALLOCATES: Self = Self(1 << 2);

    /// Raises an error for some operands.
    pub const RAISES: Self = Self(1 << 3);

    /// Runs a metamethod if an operand has one.
    pub const METAMETHODS: Self = Self(1 << 4);

    /// Runs other code.
    pub const CALLS: Self = Self(1 << 5);

    /// Contains a `return`, `break` or `continue` statement.
    pub const EXITS: Self = Self(1 << 6);

    /// Everything that unknown code may do.
    pub const ANY: Self = Self(u8::MAX);

    /// Whether every one of the given effects is possible.
    #[must_use]
    pub const fn contains(self, effects: Self) -> bool {
        self.0 & effects.0 == effects.0
    }

    /// Whether any of the given effects is possible.
    #[must_use]
    pub const fn intersects(self, effects: Self) -> bool {
        self.0 & effects.0 != 0
    }

    /// Whether the code can raise an error, on its own or through other code that it runs.
    #[must_use]
    pub const fn can_raise(self) -> bool {
        self.intersects(Self::RAISES.union(Self::METAMETHODS).union(Self::CALLS))
    }

    /// Whether the code only computes a value.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns the effects of code that does both.
    #[must_use]
    pub const fn union(self, effects: Self) -> Self {
        Self(self.0 | effects.0)
    }
}

impl BitOr for Effects {
    type Output = Self;

    fn bitor(self, effects: Self) -> Self {
        self.union(effects)
    }
}

impl BitOrAssign for Effects {
    fn bitor_assign(&mut self, effects: Self) {
        *self = self.union(effects);
    }
}
