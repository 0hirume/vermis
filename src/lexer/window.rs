use super::classify::classify;

/// Bytes classified together.
pub(super) const WIDTH: usize = 64;

/// One block of source and where tokens lie in it, a bit per byte, the first byte lowest.
pub(super) struct Window {
    bytes: [u8; WIDTH],
    names: u64,

    /// Bytes where a token may start.
    pub(super) starts: u64,
}

impl Window {
    /// Reads the front of `source`, followed by spaces if it is shorter than a window.
    #[inline]
    pub(super) fn new(source: &[u8]) -> Self {
        let bytes = source.first_chunk().copied().unwrap_or_else(|| {
            let mut bytes = [b' '; WIDTH];
            bytes[..source.len()].copy_from_slice(source);

            bytes
        });

        let (names, starts) = classify(&bytes);

        Self {
            bytes,
            names,
            starts,
        }
    }

    /// Returns the byte at `offset`, which must lie within the window.
    #[inline]
    pub(super) fn byte(&self, offset: u32) -> usize {
        usize::from(self.bytes[offset as usize])
    }

    /// Returns the end of the name or single byte at `offset`, or `None` if it may lie beyond the
    /// window.
    #[inline]
    pub(super) fn end(&self, offset: u32) -> Option<u32> {
        let length = (!self.names >> offset).trailing_zeros();
        let end = offset + length.max(1);

        (end < u64::BITS).then_some(end)
    }
}
