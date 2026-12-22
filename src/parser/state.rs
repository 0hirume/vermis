use super::scope::Scopes;
use crate::lexer::{Lexemes, lex_into};
use crate::token::TokenKind;
use crate::tree::{Buffers, Extent, ListEntry, NodeIndex, TokenIndex, Tree, syntax};

/// Parses source bytes, retaining malformed syntax and reporting diagnostics.
///
/// # Panics
/// Panics if `source` is 4 GiB or larger.
#[must_use]
pub fn parse(source: &[u8]) -> Tree<'_> {
    parse_with(source, Buffers::default())
}

/// Parses source bytes like [`parse`], reusing the memory of an earlier tree.
///
/// # Panics
/// Panics if `source` is 4 GiB or larger.
#[must_use]
pub fn parse_with(source: &[u8], buffers: Buffers) -> Tree<'_> {
    let mut parser = Parser::new(source, buffers);
    let block = parser.block(&[]);
    let end_of_file = parser.position();
    debug_assert!(parser.at(TokenKind::EndOfFile));

    let mut tree = parser.tree;
    tree.chains = parser.scopes.into_chains();

    tree.storage.push(
        syntax::Root { block, end_of_file },
        TokenIndex::new(0)..TokenIndex::new(tree.tokens.len()),
        Extent::Token,
    );

    tree.storage.check_offsets();

    tree
}

/// Parsed node, or what is wrong with the current token.
pub(super) type Parsed = Result<NodeIndex, &'static str>;

/// Reads tokens into a syntax tree.
pub(super) struct Parser<'source> {
    pub(super) tree: Tree<'source>,

    /// Entries of the lists that are still being read.
    pub(super) pending: Vec<ListEntry>,

    pub(super) scopes: Scopes<'source>,
    pub(super) cursor: TokenIndex,

    /// Kind of the token at the cursor.
    pub(super) kind: TokenKind,

    /// Where a node that ends at the cursor ends in the source.
    pub(super) extent: Extent,

    pub(super) depth: usize,
    pub(super) block_depth: usize,
    pub(super) module_return: bool,
}

impl<'source> Parser<'source> {
    fn new(source: &'source [u8], buffers: Buffers) -> Self {
        let Lexemes { tokens, comments } = lex_into(source, buffers.lexemes);

        let mut diagnostics = buffers.diagnostics;
        diagnostics.clear();

        let mut storage = buffers.storage;
        storage.reset(tokens.len());
        let kind = tokens[0].kind;

        Self {
            tree: Tree {
                source,
                tokens,
                comments,
                diagnostics,
                storage,
                chains: Vec::new(),
            },
            pending: Vec::new(),
            scopes: Scopes::new(buffers.chains),
            cursor: TokenIndex::new(0),
            kind,
            extent: Extent::Gap,
            depth: 0,
            block_depth: 0,
            module_return: false,
        }
    }
}
