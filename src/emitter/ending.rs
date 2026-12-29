/// Line ending used for emitted newlines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineEnding {
    /// Line feed.
    LineFeed,

    /// Carriage return followed by line feed.
    CarriageReturnLineFeed,
}

impl LineEnding {
    pub(crate) fn of(source: &[u8]) -> Self {
        match source.iter().position(|byte| *byte == b'\n') {
            Some(position) if source[..position].ends_with(b"\r") => Self::CarriageReturnLineFeed,
            _ => Self::LineFeed,
        }
    }

    pub(crate) fn bytes(self) -> &'static [u8] {
        match self {
            Self::LineFeed => b"\n",
            Self::CarriageReturnLineFeed => b"\r\n",
        }
    }
}
