use std::borrow::Cow;
use std::str;

pub(super) fn number(bytes: &[u8]) -> Option<f64> {
    let digits: Cow<'_, [u8]> = if bytes.contains(&b'_') {
        bytes.iter().copied().filter(|byte| *byte != b'_').collect()
    } else {
        bytes.into()
    };

    let text = str::from_utf8(&digits).ok()?;

    match *digits {
        [b'0', b'x' | b'X', ..] => integer(&text[2..], 16),
        [b'0', b'b' | b'B', ..] => integer(&text[2..], 2),
        _ => text.parse().ok(),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Luau rounds integers to the nearest number"
)]
fn integer(digits: &str, radix: u32) -> Option<f64> {
    u64::from_str_radix(digits, radix)
        .ok()
        .map(|integer| integer as f64)
}
