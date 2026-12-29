use crate::token::Span;

/// Part of the output and the source that it stands for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Segment {
    output_start: u32,
    output_end: u32,
    source_start: u32,
    source_end: u32,

    /// Whether the output repeats the source byte for byte, rather than replacing it.
    pub is_copy: bool,
}

impl Segment {
    /// Returns the byte range in the output.
    #[must_use]
    pub fn output(self) -> Span {
        Span {
            start: self.output_start as usize,
            end: self.output_end as usize,
        }
    }

    /// Returns the byte range in the source.
    #[must_use]
    pub fn source(self) -> Span {
        Span {
            start: self.source_start as usize,
            end: self.source_end as usize,
        }
    }
}

/// Where each part of the output comes from.
#[derive(Debug, Default)]
pub struct Map {
    segments: Vec<Segment>,
    order: Vec<u32>,
    reach: Vec<u32>,
}

impl Map {
    /// Returns the segments in output order.
    ///
    /// Bytes outside them, such as added whitespace, stand for no source.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Returns the source offset that an output offset comes from.
    ///
    /// Inside generated code, this is the start of the syntax that it replaces.
    #[must_use]
    pub fn source(&self, output: usize) -> Option<usize> {
        let position = self
            .segments
            .partition_point(|segment| segment.output().end <= output);

        let segment = self.segments.get(position)?;
        let distance = output.checked_sub(segment.output().start)?;

        Some(segment.source().start + if segment.is_copy { distance } else { 0 })
    }

    /// Returns every output offset that a source offset ends up at.
    ///
    /// Where generated code replaces the source, this is the start of that code.
    pub fn outputs(&self, source: usize) -> impl Iterator<Item = usize> {
        let end = self
            .order
            .partition_point(|position| self.ordered(*position).source().start <= source);

        self.order[..end]
            .iter()
            .zip(&self.reach)
            .rev()
            .take_while(move |(_, reach)| **reach as usize > source)
            .map(|(position, _)| self.ordered(*position))
            .filter(move |segment| segment.source().end > source)
            .map(move |segment| {
                let distance = if segment.is_copy {
                    source - segment.source().start
                } else {
                    0
                };

                segment.output().start + distance
            })
    }

    fn ordered(&self, position: u32) -> Segment {
        self.segments[position as usize]
    }

    pub(super) fn push(&mut self, output: Span, source: Span, is_copy: bool) {
        let segment = Segment {
            output_start: offset(output.start),
            output_end: offset(output.end),
            source_start: offset(source.start),
            source_end: offset(source.end),
            is_copy,
        };

        match self.segments.last_mut() {
            Some(last)
                if is_copy
                    && last.is_copy
                    && last.output_end == segment.output_start
                    && last.source_end == segment.source_start =>
            {
                last.output_end = segment.output_end;
                last.source_end = segment.source_end;
            }

            Some(last) if !is_copy && !last.is_copy && last.source() == source => {
                last.output_end = segment.output_end;
            }

            _ => self.segments.push(segment),
        }
    }

    pub(super) fn index(&mut self) {
        self.order = (0..self.segments.len() as u32).collect();

        self.order
            .sort_by_key(|position| self.segments[*position as usize].source_start);

        let mut reach = 0;

        self.reach = self
            .order
            .iter()
            .map(|position| {
                reach = reach.max(self.segments[*position as usize].source_end);

                reach
            })
            .collect();
    }
}

fn offset(position: usize) -> u32 {
    u32::try_from(position).expect("output is 4 GiB or larger")
}
