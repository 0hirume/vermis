use crate::lexer;
use crate::token::TokenKind;

pub(super) fn needs_space(kind: TokenKind, previous: &[u8], next: &[u8]) -> bool {
    if !could_merge(kind, previous, next) {
        return false;
    }

    let mut joined = Vec::with_capacity(previous.len() + next.len());
    joined.extend_from_slice(previous);
    joined.extend_from_slice(next);

    lexer::length(&joined) != previous.len()
}

fn could_merge(kind: TokenKind, previous: &[u8], next: &[u8]) -> bool {
    let Some((last, first)) = previous.last().copied().zip(next.first().copied()) else {
        return false;
    };

    match kind {
        TokenKind::InterpolatedStringEnd => return false,
        TokenKind::InterpolatedStringMiddle => return first == b'{',
        _ => {}
    }

    (is_name(last) && is_name(first))
        || (last.is_ascii_punctuation() && first.is_ascii_punctuation())
        || (last == b'.' && first.is_ascii_digit())
        || (last.is_ascii_digit() && first == b'.')
        || (kind == TokenKind::Number && last == b'.' && is_name(first))
        || (last == b'@' && is_name(first))
        || (matches!(last, b'e' | b'E') && matches!(first, b'+' | b'-'))
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
