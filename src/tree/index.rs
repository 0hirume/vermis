use std::num::NonZeroU32;

use crate::index::index;

index!(
    /// Index into a tree's node storage.
    pub NodeIndex,
    "node index overflow"
);

index!(
    /// Index into a tree's token storage.
    pub TokenIndex,
    "token index overflow"
);

impl TokenIndex {
    /// Returns the index after this one.
    #[inline]
    pub(crate) fn next(self) -> Self {
        Self(self.0.checked_add(1).expect("token index overflow"))
    }

    /// Returns the index before this one, if any.
    pub(crate) fn previous(self) -> Option<Self> {
        NonZeroU32::new(self.0.get() - 1).map(Self)
    }
}
