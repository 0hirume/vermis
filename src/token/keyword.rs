/// Reserved Luau keywords.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Keyword {
    /// `and`.
    And,

    /// `break`.
    Break,

    /// `do`.
    Do,

    /// `else`.
    Else,

    /// `elseif`.
    ElseIf,

    /// `end`.
    End,

    /// `false`.
    False,

    /// `for`.
    For,

    /// `function`.
    Function,

    /// `if`.
    If,

    /// `in`.
    In,

    /// `local`.
    Local,

    /// `nil`.
    Nil,

    /// `not`.
    Not,

    /// `or`.
    Or,

    /// `repeat`.
    Repeat,

    /// `return`.
    Return,

    /// `then`.
    Then,

    /// `true`.
    True,

    /// `until`.
    Until,

    /// `while`.
    While,
}

impl Keyword {
    /// Returns the keyword's Luau spelling.
    #[must_use]
    pub const fn bytes(self) -> &'static [u8] {
        match self {
            Self::And => b"and",
            Self::Break => b"break",
            Self::Do => b"do",
            Self::Else => b"else",
            Self::ElseIf => b"elseif",
            Self::End => b"end",
            Self::False => b"false",
            Self::For => b"for",
            Self::Function => b"function",
            Self::If => b"if",
            Self::In => b"in",
            Self::Local => b"local",
            Self::Nil => b"nil",
            Self::Not => b"not",
            Self::Or => b"or",
            Self::Repeat => b"repeat",
            Self::Return => b"return",
            Self::Then => b"then",
            Self::True => b"true",
            Self::Until => b"until",
            Self::While => b"while",
        }
    }

    /// Returns the keyword spelled by `bytes`, if any.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut prefix = [0; 8];
        prefix.get_mut(..bytes.len())?.copy_from_slice(bytes);

        let packed = u64::from_le_bytes(prefix);
        let (spelling, keyword) = TABLE[slot(packed)];

        (spelling == packed).then_some(keyword)
    }

    /// Returns the only keyword that the first `length` bytes of a little-endian `prefix` may
    /// spell, and whether they do.
    #[inline]
    pub(crate) fn from_prefix(prefix: u64, length: u32) -> (Self, bool) {
        let packed = match length {
            1..=8 => prefix & u64::MAX >> (u64::BITS - length * 8),
            _ => 0,
        };

        let (spelling, keyword) = TABLE[slot(packed)];

        (keyword, spelling == packed)
    }
}

const KEYWORDS: [Keyword; 21] = [
    Keyword::And,
    Keyword::Break,
    Keyword::Do,
    Keyword::Else,
    Keyword::ElseIf,
    Keyword::End,
    Keyword::False,
    Keyword::For,
    Keyword::Function,
    Keyword::If,
    Keyword::In,
    Keyword::Local,
    Keyword::Nil,
    Keyword::Not,
    Keyword::Or,
    Keyword::Repeat,
    Keyword::Return,
    Keyword::Then,
    Keyword::True,
    Keyword::Until,
    Keyword::While,
];

/// Marks a slot that holds no keyword, as no spelling fills eight bytes with ones.
const EMPTY: (u64, Keyword) = (u64::MAX, Keyword::And);

static TABLE: [(u64, Keyword); 32] = table();

const fn slot(packed: u64) -> usize {
    (packed.wrapping_mul(0x2a3d_9f0d_57a9_2bdf) >> 59) as usize
}

const fn table() -> [(u64, Keyword); 32] {
    let mut table = [EMPTY; 32];
    let mut index = 0;

    while index < KEYWORDS.len() {
        let keyword = KEYWORDS[index];
        let bytes = keyword.bytes();
        let mut packed = 0;
        let mut position = bytes.len();

        while position > 0 {
            position -= 1;
            packed = packed << 8 | bytes[position] as u64;
        }

        assert!(table[slot(packed)].0 == EMPTY.0, "keyword slots collide");

        table[slot(packed)] = (packed, keyword);
        index += 1;
    }

    table
}
