use std::num::NonZeroU32;

use super::kind::Fields;
use super::{NodeIndex, NodeList, TokenIndex};

/// Most words any kind of node packs into.
pub(super) const CAPACITY: usize = 11;

/// What a packed field refers to.
#[derive(Clone, Copy, Debug)]
pub(super) enum Slot {
    /// Token, or zero.
    Token,

    /// Node, or zero.
    Node,

    /// Start and end of a list.
    List,
}

impl Slot {
    /// Returns the number of words in the packed field.
    pub(super) const fn width(self) -> usize {
        match self {
            Self::Token | Self::Node => 1,
            Self::List => 2,
        }
    }

    /// Returns the number of words in all of the packed fields.
    pub(super) const fn total(mut slots: &[Self]) -> usize {
        let mut total = 0;

        while let [slot, rest @ ..] = slots {
            total += slot.width();
            slots = rest;
        }

        total
    }
}

/// Node field with a packed form.
pub(super) trait Packed: Sized {
    const SLOT: Slot;

    /// Adds the packed field to `fields`.
    fn pack(self, fields: Fields) -> Fields;

    /// Reads the field from the front of `words`, returning the rest.
    fn unpack(words: &[u32]) -> (Self, &[u32]);
}

macro_rules! index {
    ($index:ident, $slot:ident) => {
        impl Packed for $index {
            const SLOT: Slot = Slot::$slot;

            #[inline]
            fn pack(self, fields: Fields) -> Fields {
                fields.with(self.0.get())
            }

            #[inline]
            fn unpack(words: &[u32]) -> (Self, &[u32]) {
                let (index, rest) = Option::unpack(words);

                (index.expect("required field"), rest)
            }
        }

        impl Packed for Option<$index> {
            const SLOT: Slot = Slot::$slot;

            #[inline]
            fn pack(self, fields: Fields) -> Fields {
                fields.with(self.map_or(0, |index| index.0.get()))
            }

            #[inline]
            fn unpack(words: &[u32]) -> (Self, &[u32]) {
                (NonZeroU32::new(words[0]).map($index), &words[1..])
            }
        }
    };
}

index!(TokenIndex, Token);
index!(NodeIndex, Node);

impl Packed for NodeList {
    const SLOT: Slot = Slot::List;

    #[inline]
    fn pack(self, fields: Fields) -> Fields {
        fields.with(self.start).with(self.end)
    }

    #[inline]
    fn unpack(words: &[u32]) -> (Self, &[u32]) {
        let list = Self {
            start: words[0],
            end: words[1],
        };

        (list, &words[2..])
    }
}
