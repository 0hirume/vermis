/// Half-open byte range in the source.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// Inclusive byte offset.
    pub start: usize,

    /// Exclusive byte offset.
    pub end: usize,
}

impl Span {
    /// Whether the range contains no bytes.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Returns the source bytes in this range.
    #[must_use]
    pub fn bytes(self, source: &[u8]) -> &[u8] {
        &source[self.start..self.end]
    }
}
