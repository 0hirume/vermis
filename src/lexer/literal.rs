use crate::token::TokenKind;

/// How one segment of an interpolated string ends.
pub(super) enum Segment {
    /// At the closing backtick.
    Closed,

    /// At an opening brace.
    Opened,

    /// At a doubled opening brace.
    Doubled,

    /// Before its closing delimiter.
    Malformed,
}

/// Returns the end of the name at `start`.
pub(super) fn name(source: &[u8], start: usize) -> usize {
    skip(source, start, |byte| {
        byte.is_ascii_alphanumeric() || byte == b'_'
    })
}

/// Returns the end of the number at `start`.
pub(super) fn number(source: &[u8], start: usize) -> usize {
    let mut end = skip(source, start, |byte| {
        byte.is_ascii_digit() || matches!(byte, b'.' | b'_')
    });

    if matches!(source.get(end), Some(b'e' | b'E')) {
        end += 1;

        if matches!(source.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
    }

    name(source, end)
}

/// Scans the single- or double-quoted string at `start`.
pub(super) fn quoted(source: &[u8], start: usize) -> (TokenKind, usize) {
    let quote = source[start];
    let mut position = start + 1;

    loop {
        position = skip(source, position, |byte| {
            byte != quote && !matches!(byte, b'\\' | b'\r' | b'\n' | 0)
        });

        match source.get(position) {
            Some(b'\\') => position = escape(source, position),
            Some(byte) if *byte == quote => return (TokenKind::QuotedString, position + 1),
            _ => return (TokenKind::MalformedString, position),
        }
    }
}

/// Scans interpolated string text from `position`, past its opening delimiter.
pub(super) fn interpolated(source: &[u8], mut position: usize) -> (Segment, usize) {
    loop {
        position = skip(source, position, |byte| {
            !matches!(byte, b'`' | b'\\' | b'{' | b'\r' | b'\n' | 0)
        });

        match source[position..] {
            [b'\\', b'u', b'{', ..] => position += 3,
            [b'\\', ..] => position = escape(source, position),
            [b'`', ..] => return (Segment::Closed, position + 1),
            [b'{', b'{', ..] => return (Segment::Doubled, position + 2),
            [b'{', ..] => return (Segment::Opened, position + 1),
            _ => return (Segment::Malformed, position),
        }
    }
}

/// Scans the string or symbol that an opening bracket at `start` begins.
pub(super) fn bracketed(source: &[u8], start: usize) -> Option<(TokenKind, usize)> {
    match delimiter(source, start) {
        (level, end) if source.get(end) == Some(&b'[') => {
            Some(match long(source, end + 1, level) {
                Ok(end) => (TokenKind::RawString, end),
                Err(end) => (TokenKind::MalformedString, end),
            })
        }

        (0, _) => None,
        (_, end) => Some((TokenKind::MalformedString, end)),
    }
}

/// Scans the comment whose text begins at `start`, after its two hyphens.
pub(super) fn comment(source: &[u8], start: usize) -> (TokenKind, usize) {
    if source.get(start) == Some(&b'[')
        && let (level, end) = delimiter(source, start)
        && source.get(end) == Some(&b'[')
    {
        return match long(source, end + 1, level) {
            Ok(end) => (TokenKind::BlockComment, end),
            Err(end) => (TokenKind::MalformedComment, end),
        };
    }

    let end = skip(source, start, |byte| !matches!(byte, b'\r' | b'\n' | 0));

    (TokenKind::Comment, end)
}

/// Counts the equals signs after the bracket at `start`, returning where they end.
fn delimiter(source: &[u8], start: usize) -> (usize, usize) {
    let end = skip(source, start + 1, |byte| byte == b'=');

    (end - start - 1, end)
}

/// Returns the end of long bracket text from `position`, or where an unclosed one stops.
fn long(source: &[u8], mut position: usize, level: usize) -> Result<usize, usize> {
    loop {
        position = skip(source, position, |byte| !matches!(byte, b']' | 0));

        if source.get(position) != Some(&b']') {
            return Err(position);
        }

        let (closing, end) = delimiter(source, position);

        if closing == level && source.get(end) == Some(&b']') {
            return Ok(end + 1);
        }

        position = end;
    }
}

/// Returns the end of the escape sequence at `start`.
fn escape(source: &[u8], start: usize) -> usize {
    match source[start + 1..] {
        [] | [0, ..] => start + 1,
        [b'\r', b'\n', ..] => start + 3,
        [b'z', ..] => skip(source, start + 2, is_whitespace),
        _ => start + 2,
    }
}

fn skip(source: &[u8], start: usize, is_skipped: impl Fn(u8) -> bool) -> usize {
    source[start..]
        .iter()
        .position(|byte| !is_skipped(*byte))
        .map_or(source.len(), |length| start + length)
}

fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}
