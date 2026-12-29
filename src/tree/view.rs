use super::{
    Buffers, Diagnostic, ListEntry, Node, NodeIndex, NodeKind, NodeList, Storage, TokenIndex,
};

use crate::lexer::Lexemes;
use crate::token::Token;

/// Lossless indexed syntax over borrowed source bytes.
#[derive(Debug)]
pub struct Tree<'source> {
    /// Borrowed source bytes.
    pub source: &'source [u8],

    /// Tokens in source order, ending in end-of-input.
    ///
    /// Bytes outside tokens and comments are whitespace.
    pub tokens: Vec<Token>,

    /// Comments in source order.
    pub comments: Vec<Token>,

    /// Diagnostics in emission order.
    pub diagnostics: Vec<Diagnostic>,

    pub(crate) storage: Storage,

    /// Unused memory of the parser's scopes, kept for [`Self::into_buffers`].
    pub(crate) chains: Vec<u32>,
}

impl<'source> Tree<'source> {
    /// Returns the root node, which every other node precedes.
    #[must_use]
    pub fn root(&self) -> NodeIndex {
        NodeIndex::new(self.storage.len() - 1)
    }

    /// Returns every node in child-before-parent order.
    pub fn nodes(&self) -> impl DoubleEndedIterator<Item = NodeIndex> + ExactSizeIterator + use<> {
        (0..self.storage.len()).map(NodeIndex::new)
    }

    /// Returns a node by index.
    #[inline]
    #[must_use]
    pub fn node(&self, index: NodeIndex) -> Node<'_> {
        Node::new(self, index)
    }

    /// Returns a token by index.
    #[inline]
    #[must_use]
    pub fn token(&self, index: TokenIndex) -> Token {
        self.tokens[index.get()]
    }

    /// Returns the comments between a token and the one before it.
    #[must_use]
    pub fn leading(&self, index: TokenIndex) -> &[Token] {
        let start = index
            .previous()
            .map_or(0, |token| self.token(token).span().end);

        let end = self.token(index).span().start;

        let position = |offset| {
            self.comments
                .partition_point(|comment| comment.span().start < offset)
        };

        &self.comments[position(start)..position(end)]
    }

    pub(crate) fn ungrouped(&self, mut node: NodeIndex) -> NodeIndex {
        while let NodeKind::Group { expression, .. }
        | NodeKind::Assertion { expression, .. }
        | NodeKind::Instantiate { expression, .. } = self.node(node).kind()
        {
            node = expression;
        }

        node
    }

    /// Returns the entries in a node list.
    #[inline]
    #[must_use]
    pub fn list(&self, list: NodeList) -> &[ListEntry] {
        self.storage.list(list)
    }

    /// Releases the tree's memory for another parse.
    #[must_use]
    pub fn into_buffers(self) -> Buffers {
        Buffers {
            lexemes: Lexemes {
                tokens: self.tokens,
                comments: self.comments,
            },
            diagnostics: self.diagnostics,
            storage: self.storage,
            chains: self.chains,
        }
    }

    /// Returns a node's source bytes.
    #[must_use]
    pub fn text(&self, index: NodeIndex) -> &'source [u8] {
        self.node(index).span().bytes(self.source)
    }
}
