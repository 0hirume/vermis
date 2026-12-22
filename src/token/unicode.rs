/// Decodes the code point that starts `bytes` as Luau does, returning its width and value.
///
/// The value is zero if decoding fails, where the width covers the bytes read before the failure.
pub(crate) fn decode(bytes: &[u8]) -> (usize, u32) {
    let (width, mut codepoint) = match bytes[0] {
        first @ 0x00..=0x7f => return (1, u32::from(first)),
        first @ 0xc0..=0xdf => (2, u32::from(first & 0x1f)),
        first @ 0xe0..=0xef => (3, u32::from(first & 0x0f)),
        first @ 0xf0..=0xf7 => (4, u32::from(first & 0x07)),
        _ => return (1, 0),
    };

    for position in 1..width {
        let Some(byte @ 0x80..=0xbf) = bytes.get(position) else {
            return (position, 0);
        };

        codepoint = codepoint << 6 | u32::from(byte & 0x3f);
    }

    (width, codepoint)
}
