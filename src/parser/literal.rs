use std::borrow::Cow;
use std::str;

pub(super) fn is_valid_number(bytes: &[u8]) -> bool {
    if bytes.iter().all(u8::is_ascii_digit) {
        return true;
    }

    let digits: Cow<'_, [u8]> = if bytes.contains(&b'_') {
        bytes.iter().copied().filter(|byte| *byte != b'_').collect()
    } else {
        bytes.into()
    };

    match &*digits {
        [b'0', b'x' | b'X', digits @ ..] => {
            !digits.is_empty() && digits.iter().all(u8::is_ascii_hexdigit)
        }

        [b'0', b'b' | b'B', digits @ ..] => {
            !digits.is_empty() && digits.iter().all(|digit| matches!(digit, b'0' | b'1'))
        }

        digits => str::from_utf8(digits).is_ok_and(|digits| digits.parse::<f64>().is_ok()),
    }
}

/// Reports whether a delimited string decodes to contain a NUL byte, or `None` for a malformed
/// escape.
pub(super) fn decodes_null(string: &[u8]) -> Option<bool> {
    let mut rest = &string[1..string.len() - 1];
    let mut has_null = false;

    while let Some(position) = rest.iter().position(|byte| *byte == b'\\') {
        let (is_null, remaining) = escape(&rest[position + 1..])?;
        has_null |= is_null;
        rest = remaining;
    }

    Some(has_null)
}

/// Decodes the escape after a backslash, returning whether it is a NUL byte and what follows it.
fn escape(bytes: &[u8]) -> Option<(bool, &[u8])> {
    match bytes {
        [b'x', digits @ ..] => {
            let (digits, rest) = digits.split_first_chunk::<2>()?;

            digits
                .iter()
                .all(u8::is_ascii_hexdigit)
                .then_some((digits == b"00", rest))
        }

        [b'u', b'{', digits @ ..] => {
            let (digits, rest) = digits.split_at(length(digits, u8::is_ascii_hexdigit));

            if digits.len() > 16 || !rest.starts_with(b"}") {
                return None;
            }

            let value = u32::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()?;

            (value < 0x0011_0000).then_some((value == 0, &rest[1..]))
        }

        [] | [0 | b'u', ..] => None,

        [b'0'..=b'9', ..] => {
            let (digits, rest) = bytes.split_at(length(bytes, u8::is_ascii_digit).min(3));

            let value = digits
                .iter()
                .fold(0, |value, digit| value * 10 + u16::from(digit - b'0'));

            (value <= 255).then_some((value == 0, rest))
        }

        [_, rest @ ..] => Some((false, rest)),
    }
}

/// Returns how many leading bytes match.
fn length(bytes: &[u8], is_match: impl Fn(&u8) -> bool) -> usize {
    bytes
        .iter()
        .position(|byte| !is_match(byte))
        .unwrap_or(bytes.len())
}
