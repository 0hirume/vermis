macro_rules! index {
    ($(#[$description:meta])* $visibility:vis $index:ident, $overflow:literal) => {
        $(#[$description])*
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        #[repr(transparent)]
        $visibility struct $index(pub(crate) std::num::NonZeroU32);

        impl $index {
            /// Creates an index from a zero-based position.
            ///
            /// # Panics
            /// Panics if `index` is `u32::MAX` or larger.
            #[must_use]
            $visibility fn new(index: usize) -> Self {
                Self(
                    u32::try_from(index)
                        .ok()
                        .and_then(|index| std::num::NonZeroU32::MIN.checked_add(index))
                        .expect($overflow),
                )
            }

            /// Returns the zero-based position.
            #[must_use]
            $visibility fn get(self) -> usize {
                self.0.get() as usize - 1
            }
        }
    };
}

pub(crate) use index;
