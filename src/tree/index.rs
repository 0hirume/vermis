use std::num::NonZeroU32;

macro_rules! index {
    ($(#[$description:meta])* $index:ident, $overflow:literal) => {
        $(#[$description])*
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        #[repr(transparent)]
        pub struct $index(pub(super) NonZeroU32);

        impl $index {
            /// Creates an index from a zero-based position.
            ///
            /// # Panics
            /// Panics if `index` is `u32::MAX` or larger.
            #[must_use]
            pub fn new(index: usize) -> Self {
                Self(
                    u32::try_from(index)
                        .ok()
                        .and_then(|index| NonZeroU32::MIN.checked_add(index))
                        .expect($overflow),
                )
            }

            /// Returns the zero-based position.
            #[must_use]
            pub fn get(self) -> usize {
                self.0.get() as usize - 1
            }
        }
    };
}

index!(
    /// Index into a tree's node storage.
    NodeIndex,
    "node index overflow"
);

index!(
    /// Index into a tree's token storage.
    TokenIndex,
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
