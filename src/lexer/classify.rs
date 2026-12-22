#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_min_epu8, _mm_movemask_epi8, _mm_or_si128, _mm_set_epi64x,
    _mm_set1_epi8, _mm_sub_epi8,
};

use super::window::WIDTH;

/// Returns the bytes that belong to names and numbers, and those where a token may start.
#[inline]
pub(super) fn classify(bytes: &[u8; WIDTH]) -> (u64, u64) {
    let (names, spaces) = masks(bytes);

    (names, !spaces & !(names & names << 1))
}

/// Returns the bytes that belong to names and numbers, and those that are whitespace.
#[cfg(target_arch = "x86_64")]
#[inline]
fn masks(bytes: &[u8; WIDTH]) -> (u64, u64) {
    let (lanes, _) = bytes.as_chunks();

    lanes.iter().rev().fold((0, 0), |(names, spaces), lane| {
        // SAFETY: Every x86-64 processor supports SSE2.
        let (name, space) = unsafe { lane_masks(*lane) };

        (
            names << 16 | u64::from(name),
            spaces << 16 | u64::from(space),
        )
    })
}

#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse2")]
fn lane_masks(lane: [u8; 16]) -> (u16, u16) {
    let lane = u128::from_le_bytes(lane);
    let bytes = _mm_set_epi64x((lane >> 64) as i64, lane as i64);

    let letters = within(_mm_or_si128(bytes, _mm_set1_epi8(0x20)), b'a', 26);
    let digits = within(bytes, b'0', 10);
    let underscores = within(bytes, b'_', 1);
    let names = _mm_or_si128(_mm_or_si128(letters, digits), underscores);
    let spaces = _mm_or_si128(within(bytes, b' ', 1), within(bytes, b'\t', 5));

    (
        _mm_movemask_epi8(names).cast_unsigned() as u16,
        _mm_movemask_epi8(spaces).cast_unsigned() as u16,
    )
}

/// Selects the bytes among the `count` values that start at `first`.
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse2")]
fn within(bytes: __m128i, first: u8, count: u8) -> __m128i {
    let offsets = _mm_sub_epi8(bytes, _mm_set1_epi8(first.cast_signed()));
    let last = _mm_set1_epi8((count - 1).cast_signed());

    _mm_cmpeq_epi8(_mm_min_epu8(offsets, last), offsets)
}

/// Returns the bytes that belong to names and numbers, and those that are whitespace.
#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn masks(bytes: &[u8; WIDTH]) -> (u64, u64) {
    let mut names = [0; WIDTH];
    let mut spaces = [0; WIDTH];

    for ((byte, name), space) in bytes.iter().zip(&mut names).zip(&mut spaces) {
        let is_letter = (byte | 0x20).wrapping_sub(b'a') < 26;
        let is_digit = byte.wrapping_sub(b'0') < 10;

        *name = u8::from(is_letter) | u8::from(is_digit) | u8::from(*byte == b'_');
        *space = u8::from(*byte == b' ') | u8::from(byte.wrapping_sub(b'\t') < 5);
    }

    (gather(&names), gather(&spaces))
}

/// Gathers bytes that are zero or one into bits, the first byte lowest.
#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn gather(flags: &[u8; WIDTH]) -> u64 {
    let (chunks, _) = flags.as_chunks();

    chunks.iter().rev().fold(0, |mask, chunk| {
        mask << 8 | u64::from_le_bytes(*chunk).wrapping_mul(0x0102_0408_1020_4080) >> 56
    })
}
