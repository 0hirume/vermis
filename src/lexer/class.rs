use super::symbol::symbol;
use crate::token::TokenKind;

/// What a token's first byte says about the whole token.
#[derive(Clone, Copy)]
pub(super) struct Class {
    /// Kind of the token when no exception applies.
    pub(super) kind: TokenKind,

    /// Conditions under which only the scanner can read the token.
    pub(super) exceptions: u8,
}

/// Always applies.
pub(super) const ALWAYS: u8 = 1 << 0;

/// Applies inside an interpolated string's expression.
pub(super) const INTERPOLATED: u8 = 1 << 1;

/// Applies before a byte that is neither part of a name nor whitespace.
const BEFORE_SYMBOL: u8 = 1 << 2;

/// Applies before a byte that may continue a number.
const BEFORE_FRACTION: u8 = 1 << 3;

/// Applies before a digit.
const BEFORE_DIGIT: u8 = 1 << 4;

/// Class of the token that each byte starts.
pub(super) static CLASSES: [Class; 256] = classes();

/// Conditions that each byte puts on the token before it.
pub(super) static FOLLOWING: [u8; 256] = following();

const fn classes() -> [Class; 256] {
    let mut classes = [Class {
        kind: TokenKind::Name,
        exceptions: ALWAYS,
    }; 256];

    let mut byte = 0;

    while byte < u8::MAX {
        classes[byte as usize] = class(byte);
        byte += 1;
    }

    classes
}

const fn class(byte: u8) -> Class {
    let exceptions = match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
            return Class {
                kind: TokenKind::Name,
                exceptions: 0,
            };
        }

        b'0'..=b'9' => {
            return Class {
                kind: TokenKind::Number,
                exceptions: BEFORE_FRACTION,
            };
        }

        b'(' | b')' | b']' | b',' | b';' | b'#' | b'?' | b'&' | b'|' => 0,
        b'{' | b'}' => INTERPOLATED,
        b'.' => BEFORE_SYMBOL | BEFORE_DIGIT,

        b'[' | b':' | b'/' | b'-' | b'+' | b'*' | b'%' | b'^' | b'=' | b'<' | b'>' | b'~' => {
            BEFORE_SYMBOL
        }

        _ => ALWAYS,
    };

    let kind = match symbol(&[byte]) {
        Some(symbol) => TokenKind::Symbol(symbol),
        None => TokenKind::InvalidCharacter { byte },
    };

    Class { kind, exceptions }
}

const fn following() -> [u8; 256] {
    let mut conditions = [BEFORE_SYMBOL; 256];
    let mut byte = 0;

    while byte < u8::MAX {
        conditions[byte as usize] = match byte {
            b'0'..=b'9' => BEFORE_DIGIT,
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b' ' | b'\t'..=b'\r' => 0,
            b'.' | b'+' | b'-' => BEFORE_SYMBOL | BEFORE_FRACTION,
            _ => BEFORE_SYMBOL,
        };

        byte += 1;
    }

    conditions
}
