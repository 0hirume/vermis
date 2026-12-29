use std::ops::Range;

use super::Draft;
use crate::token::{Span, TokenKind};
use crate::tree::{NodeIndex, Tag, TokenIndex};

#[derive(Clone, Copy)]
pub(super) struct Margins {
    pub(super) leading: bool,
    pub(super) trailing: bool,
}

impl Margins {
    pub(super) const NONE: Self = Self {
        leading: false,
        trailing: false,
    };

    pub(super) const ALL: Self = Self {
        leading: true,
        trailing: true,
    };

    pub(super) fn within(self, node: &Range<TokenIndex>, part: &Range<TokenIndex>) -> Self {
        Self {
            leading: self.leading || part.start != node.start,
            trailing: self.trailing || part.end != node.end,
        }
    }
}

impl<'source> Draft<'_, 'source> {
    pub(super) fn tokens(&self, node: NodeIndex) -> Option<Range<TokenIndex>> {
        if !self.layer.is_original(node) {
            return None;
        }

        let tokens = self.layer.tree.node(node).tokens();

        (tokens.start < tokens.end).then_some(tokens)
    }

    pub(super) fn leading(&self, token: TokenIndex) -> Range<usize> {
        let tree = self.layer.tree;
        let end = tree.token(token).span().start;

        let start = match token.previous() {
            Some(previous) => self
                .line_break(token)
                .unwrap_or_else(|| tree.token(previous).span().end),

            None => tree
                .leading(token)
                .last()
                .map_or(0, |comment| comment.span().end),
        };

        start..end
    }

    pub(super) fn trailing(&self, token: TokenIndex) -> Range<usize> {
        let start = self.layer.tree.token(token).span().end;
        let next = token.next();

        let end = if next.get() < self.layer.tree.tokens.len() {
            self.line_break(next).unwrap_or(start)
        } else {
            start
        };

        start..end
    }

    pub(super) fn comments(&self, token: TokenIndex) -> impl Iterator<Item = (Span, bool)> {
        let tree = self.layer.tree;
        let start = self.leading(token).start;
        let comments = tree.leading(token);
        let first = comments.partition_point(|comment| comment.span().start < start);

        let ends = comments
            .iter()
            .skip(first + 1)
            .map(|comment| comment.span().start)
            .chain([tree.token(token).span().start]);

        comments[first..].iter().zip(ends).map(|(comment, end)| {
            let gap = &tree.source[comment.span().end..end];
            let ends_line = gap.iter().any(|byte| matches!(byte, b'\r' | b'\n'));

            (comment.span(), ends_line)
        })
    }

    pub(super) fn starts_line(&self, token: TokenIndex) -> bool {
        token.get() == 0 || self.line_break(token).is_some()
    }

    fn line_break(&self, token: TokenIndex) -> Option<usize> {
        let tree = self.layer.tree;
        let mut start = tree.token(token.previous()?).span().end;
        let end = tree.token(token).span().start;

        let comments = tree.leading(token).iter().map(|comment| comment.span());
        let gaps = comments.map(|span| (span.start, span.end));

        for (stop, next) in gaps.chain([(end, end)]) {
            let gap = &tree.source[start..stop];

            if let Some(position) = gap.iter().position(|byte| matches!(byte, b'\r' | b'\n')) {
                return Some(start + position);
            }

            start = next;
        }

        (tree.token(token).kind == TokenKind::EndOfFile).then_some(end)
    }

    pub(super) fn anchor(&self, node: NodeIndex) -> usize {
        let tree = self.layer.tree;
        let node = tree.node(node);

        match node.tokens().start.previous() {
            Some(previous) if node.tag() == Tag::Block => tree.token(previous).span().start,
            _ => node.span().start,
        }
    }

    pub(super) fn indentation(&self) -> &'source [u8] {
        let tree = self.layer.tree;

        tree.tokens
            .iter()
            .find_map(|token| {
                let before = &tree.source[..token.span().start];

                let length = before
                    .iter()
                    .rev()
                    .take_while(|byte| matches!(byte, b' ' | b'\t'))
                    .count();

                let (above, indentation) = before.split_at(before.len() - length);

                (length > 0 && above.ends_with(b"\n")).then_some(indentation)
            })
            .unwrap_or(b"\t")
    }
}
