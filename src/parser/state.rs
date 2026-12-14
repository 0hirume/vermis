use std::collections::{HashMap, HashSet};

use super::scope::Local;
use crate::lexer::Lexer;
use crate::token::{Keyword, Span, Symbol, Token, TokenKind};
use crate::tree::{Diagnostic, ListEntry, Node, NodeIndex, NodeKind, NodeList, TokenIndex, Tree};

/// Parser state and indexed syntax builder.
pub(super) struct Parser<'source> {
    pub(super) source: &'source [u8],
    pub(super) tokens: Vec<Token>,
    pub(super) nodes: Vec<Node>,
    pub(super) lists: Vec<ListEntry>,
    pub(super) pending: Vec<ListEntry>,
    diagnostics: Vec<Diagnostic>,
    cursor: usize,
    token_end: usize,
    pub(super) end: usize,
    pub(super) depth: usize,
    pub(super) loop_depth: usize,
    pub(super) block_depth: usize,
    pub(super) function_depth: usize,
    pub(super) type_function_depth: usize,
    pub(super) locals: Vec<Local<'source>>,
    pub(super) visible: HashMap<&'source [u8], usize>,
    pub(super) exports: HashSet<&'source [u8]>,
    pub(super) module_return: bool,
}

impl<'source> Parser<'source> {
    /// Tokenizes source and positions the parser at its first non-trivia token.
    pub(super) fn new(source: &'source [u8]) -> Self {
        let mut tokens = Vec::with_capacity(source.len() / 2 + 1);
        tokens.extend(Lexer::new(source));
        let nodes = Vec::with_capacity(tokens.len());

        let mut parser = Self {
            source,
            tokens,
            nodes,
            lists: Vec::new(),
            pending: Vec::new(),
            diagnostics: Vec::new(),
            cursor: 0,
            token_end: 0,
            end: 0,
            depth: 0,
            loop_depth: 0,
            block_depth: 0,
            function_depth: 0,
            type_function_depth: 0,
            locals: Vec::new(),
            visible: HashMap::new(),
            exports: HashSet::new(),
            module_return: false,
        };

        parser.skip_trivia();

        parser
    }

    /// Returns the current token index.
    pub(super) fn position(&self) -> TokenIndex {
        TokenIndex::new(self.cursor)
    }

    /// Returns the current non-trivia token.
    pub(super) fn current(&self) -> Token {
        self.tokens[self.cursor]
    }

    /// Returns the next non-trivia token kind, staying at end-of-input.
    pub(super) fn lookahead(&self) -> TokenKind {
        self.lookahead_token().kind
    }

    pub(super) fn lookahead_token(&self) -> Token {
        let start = self.cursor + usize::from(self.current().kind != TokenKind::EndOfFile);

        *self.tokens[start..]
            .iter()
            .find(|token| !is_trivia(token.kind))
            .expect("token stream ends in end-of-file")
    }

    /// Tests the current token kind.
    pub(super) fn at(&self, kind: TokenKind) -> bool {
        self.current().kind == kind
    }

    /// Tests whether the current token is the given name.
    pub(super) fn named(&self, name: &[u8]) -> bool {
        self.at(TokenKind::Name) && self.current().bytes(self.source) == name
    }

    /// Parses a name, inserting a missing node on failure.
    pub(super) fn name(&mut self) -> NodeIndex {
        self.required("name", |parser| {
            if !parser.at(TokenKind::Name) {
                return Err(parser.error("expected name"));
            }

            let token = parser.take();

            Ok(parser.append_node(token, NodeKind::Name { token }))
        })
    }

    /// Consumes the current token, staying at end-of-input.
    pub(super) fn take(&mut self) -> TokenIndex {
        let index = self.position();
        let token = self.current();

        if token.kind != TokenKind::EndOfFile {
            self.cursor += 1;
            self.token_end = self.cursor;
            self.end = token.span.end;
            self.skip_trivia();
        }

        index
    }

    /// Consumes the current token if its kind matches.
    pub(super) fn consume(&mut self, kind: TokenKind) -> Option<TokenIndex> {
        if self.at(kind) {
            Some(self.take())
        } else {
            None
        }
    }

    /// Consumes a matching token or records the given diagnostic.
    pub(super) fn expect(&mut self, kind: TokenKind, message: &'static str) -> Option<TokenIndex> {
        let token = self.consume(kind);

        if token.is_none() {
            self.diagnose(self.error(message));
        }

        token
    }

    /// Builds a diagnostic at the current token, preferring lexical errors.
    pub(super) fn error(&self, message: &'static str) -> Diagnostic {
        let token = self.current();

        Diagnostic {
            span: token.diagnostic_span(),
            message: match token.kind {
                TokenKind::MalformedString => "unterminated string",
                TokenKind::MalformedComment => "unterminated comment",

                TokenKind::InvalidUnicode { .. } | TokenKind::InvalidCharacter { .. } => {
                    "unexpected character"
                }

                TokenKind::InvalidInterpolationDoubleBrace => "invalid interpolation delimiter",
                _ => message,
            },
        }
    }

    /// Appends a diagnostic in emission order.
    pub(super) fn diagnose(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Returns a previously constructed node.
    pub(super) fn node(&self, index: NodeIndex) -> &Node {
        &self.nodes[index.get()]
    }

    /// Appends a node covering tokens consumed since `start`.
    pub(super) fn append_node(&mut self, start: TokenIndex, kind: NodeKind) -> NodeIndex {
        debug_assert!(start.get() <= self.cursor);
        let index = NodeIndex::new(self.nodes.len());
        let span_start = self.tokens[start.get()].span.start;
        self.end = self.end.max(span_start);
        self.token_end = self.token_end.max(start.get());

        self.nodes.push(Node {
            kind,
            span: Span {
                start: span_start,
                end: self.end,
            },
            tokens: start..TokenIndex::new(self.token_end),
        });

        index
    }

    /// Appends list entries and returns their storage range.
    pub(super) fn append_list(&mut self, entries: impl IntoIterator<Item = ListEntry>) -> NodeList {
        let start = self.lists.len();
        self.lists.extend(entries);

        NodeList(start..self.lists.len())
    }

    /// Moves list entries pushed onto the pending stack since `mark` into list storage.
    pub(super) fn finish_list(&mut self, mark: usize) -> NodeList {
        let start = self.lists.len();
        self.lists.extend(self.pending.drain(mark..));

        NodeList(start..self.lists.len())
    }

    /// Parses items separated by a symbol into a list.
    pub(super) fn separated(
        &mut self,
        separator: Symbol,
        mut item: impl FnMut(&mut Self) -> NodeIndex,
    ) -> NodeList {
        let first = item(self);

        self.separated_from(first, separator, item)
    }

    /// Parses items separated by a symbol into a list that starts with an already parsed item.
    pub(super) fn separated_from(
        &mut self,
        first: NodeIndex,
        separator: Symbol,
        mut item: impl FnMut(&mut Self) -> NodeIndex,
    ) -> NodeList {
        let mark = self.pending.len();
        let mut node = first;

        loop {
            let separator_token = self.consume(TokenKind::Symbol(separator));

            self.pending.push(ListEntry {
                node,
                separator: separator_token,
            });

            if separator_token.is_none() {
                break;
            }

            node = item(self);
        }

        self.finish_list(mark)
    }

    /// Records storage lengths for a later rollback.
    pub(super) fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            nodes: self.nodes.len(),
            lists: self.lists.len(),
            pending: self.pending.len(),
        }
    }

    /// Discards syntax built since the checkpoint.
    pub(super) fn rollback(&mut self, checkpoint: Checkpoint) {
        self.nodes.truncate(checkpoint.nodes);
        self.lists.truncate(checkpoint.lists);
        self.pending.truncate(checkpoint.pending);
    }

    /// Records a diagnostic and inserts a zero-width missing node.
    pub(super) fn missing(&mut self, expected: &'static str, diagnostic: Diagnostic) -> NodeIndex {
        let index = self.missing_at(self.position(), expected, diagnostic);
        self.end = self.current().span.start;
        self.token_end = self.cursor;

        index
    }

    /// Runs a parser, replacing failed syntax with a missing node.
    pub(super) fn required(
        &mut self,
        expected: &'static str,
        parse: impl FnOnce(&mut Self) -> Result<NodeIndex, Diagnostic>,
    ) -> NodeIndex {
        let checkpoint = self.checkpoint();

        match parse(self) {
            Ok(node) => node,

            Err(diagnostic) => {
                self.rollback(checkpoint);

                self.missing(expected, diagnostic)
            }
        }
    }

    /// Runs a parser within the syntax nesting limit.
    pub(super) fn nested(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<NodeIndex, Diagnostic>,
    ) -> Result<NodeIndex, Diagnostic> {
        self.nested_within(NESTING_LIMIT, parse)
    }

    /// Runs a parser unless the nesting depth has reached `limit`.
    pub(super) fn nested_within(
        &mut self,
        limit: usize,
        parse: impl FnOnce(&mut Self) -> Result<NodeIndex, Diagnostic>,
    ) -> Result<NodeIndex, Diagnostic> {
        if self.depth >= limit {
            return Err(self.error("syntax nesting limit exceeded"));
        }

        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;

        result
    }

    /// Consumes erroneous syntax up to a recovery boundary.
    pub(super) fn recover(&mut self, start: TokenIndex, stops: &[TokenKind]) -> NodeIndex {
        debug_assert!(start.get() <= self.cursor);

        while !self.at(TokenKind::EndOfFile) && !stops.contains(&self.current().kind) {
            if self.consume(TokenKind::Symbol(Symbol::Semicolon)).is_some() {
                break;
            }

            if self.cursor > start.get() {
                let gap = &self.source[self.end..self.current().span.start];

                if gap.contains(&b'\n')
                    || matches!(
                        self.current().kind,
                        TokenKind::Keyword(
                            Keyword::Local
                                | Keyword::Function
                                | Keyword::If
                                | Keyword::While
                                | Keyword::For
                                | Keyword::Return
                        )
                    )
                {
                    break;
                }
            }

            self.take();
        }

        self.append_node(start, NodeKind::Error)
    }

    /// Wraps a completed block in a root and returns the syntax tree.
    pub(super) fn finish(mut self, block: NodeIndex) -> Tree<'source> {
        debug_assert!(self.at(TokenKind::EndOfFile));
        debug_assert!(matches!(self.node(block).kind, NodeKind::Block { .. }));
        let root = NodeIndex::new(self.nodes.len());

        self.nodes.push(Node {
            kind: NodeKind::Root {
                block,
                end_of_file: self.position(),
            },
            span: Span {
                start: 0,
                end: self.source.len(),
            },
            tokens: TokenIndex::new(0)..TokenIndex::new(self.tokens.len()),
        });

        Tree {
            source: self.source,
            tokens: self.tokens,
            nodes: self.nodes,
            lists: self.lists,
            root,
            diagnostics: self.diagnostics,
        }
    }

    pub(super) fn missing_at(
        &mut self,
        position: TokenIndex,
        expected: &'static str,
        diagnostic: Diagnostic,
    ) -> NodeIndex {
        self.diagnose(diagnostic);
        let start = self.tokens[position.get()].span.start;
        let index = NodeIndex::new(self.nodes.len());

        self.nodes.push(Node {
            kind: NodeKind::Missing { expected },
            span: Span { start, end: start },
            tokens: position..position,
        });

        index
    }

    pub(super) fn block(&mut self, stops: &[Keyword]) -> NodeIndex {
        let scope = self.locals.len();
        let block = self.unscoped_block(stops);
        self.leave_scope(scope);

        block
    }

    /// Parses a block whose locals stay in scope after it ends.
    pub(super) fn unscoped_block(&mut self, stops: &[Keyword]) -> NodeIndex {
        self.block_depth += 1;
        let start = self.position();
        let mark = self.pending.len();
        let mut terminal = false;

        while !self.at(TokenKind::EndOfFile) {
            if let TokenKind::Keyword(keyword) = self.current().kind
                && (stops.contains(&keyword) || (!stops.is_empty() && self.at_block_end()))
            {
                break;
            }

            if terminal {
                self.diagnose(self.error("statement follows a block-ending statement"));
                terminal = false;
            }

            let statement_start = self.position();
            let checkpoint = self.checkpoint();

            match self.statement() {
                Ok(node) => {
                    terminal = matches!(
                        self.node(node).kind,
                        NodeKind::Return { .. }
                            | NodeKind::Break { .. }
                            | NodeKind::Continue { .. }
                    );

                    let separator = self.consume(TokenKind::Symbol(Symbol::Semicolon));
                    self.pending.push(ListEntry { node, separator });
                }

                Err(diagnostic) => {
                    let node = self.recover_failed(
                        checkpoint,
                        statement_start,
                        "statement",
                        diagnostic,
                        if stops.is_empty() { &[] } else { BLOCK_ENDS },
                    );

                    self.push_item(node);
                }
            }

            self.skip_stalled(statement_start);
        }

        let statements = self.finish_list(mark);
        self.block_depth -= 1;

        self.append_node(start, NodeKind::Block { statements })
    }

    pub(super) fn at_block_end(&self) -> bool {
        self.at(TokenKind::EndOfFile) || BLOCK_ENDS.contains(&self.current().kind)
    }

    /// Replaces failed syntax with a missing node and returns an error node over the skipped tokens.
    pub(super) fn recover_failed(
        &mut self,
        checkpoint: Checkpoint,
        start: TokenIndex,
        expected: &'static str,
        diagnostic: Diagnostic,
        stops: &[TokenKind],
    ) -> NodeIndex {
        self.rollback(checkpoint);
        let node = self.missing_at(start, expected, diagnostic);
        self.push_item(node);

        self.recover(start, stops)
    }

    /// Consumes one token as an error item when a list item made no progress.
    pub(super) fn skip_stalled(&mut self, start: TokenIndex) {
        if self.position() == start {
            let token = self.take();
            let node = self.append_node(token, NodeKind::Error);
            self.push_item(node);
        }
    }

    /// Pushes a list entry without a separator onto the pending stack.
    pub(super) fn push_item(&mut self, node: NodeIndex) {
        self.pending.push(ListEntry {
            node,
            separator: None,
        });
    }

    /// Stores a list holding one entry without a separator.
    pub(super) fn single_list(&mut self, node: NodeIndex) -> NodeList {
        self.append_list([ListEntry {
            node,
            separator: None,
        }])
    }

    /// Returns where a declaration starts, including its leading attributes.
    pub(super) fn attributed_start(&self, attributes: Option<NodeIndex>) -> TokenIndex {
        attributes.map_or_else(|| self.position(), |node| self.node(node).tokens.start)
    }

    /// Tests whether the next non-trivia token is the given name.
    pub(super) fn lookahead_named(&self, name: &[u8]) -> bool {
        let token = self.lookahead_token();

        token.kind == TokenKind::Name && token.bytes(self.source) == name
    }

    /// Returns a token's source bytes.
    pub(super) fn text(&self, token: TokenIndex) -> &'source [u8] {
        self.tokens[token.get()].bytes(self.source)
    }

    fn skip_trivia(&mut self) {
        while is_trivia(self.current().kind) {
            self.cursor += 1;
        }
    }
}

/// Parses source bytes, retaining malformed syntax and reporting diagnostics.
#[must_use]
pub fn parse(source: &[u8]) -> Tree<'_> {
    let mut parser = Parser::new(source);
    let block = parser.block(&[]);

    parser.finish(block)
}

/// Nesting depth at which statements and other syntax stop recursing.
const NESTING_LIMIT: usize = 256;

/// Nesting depth at which expressions and type annotations stop recursing.
pub(super) const EXPRESSION_NESTING_LIMIT: usize = 128;

/// Keywords that end a nested block.
pub(super) const BLOCK_ENDS: &[TokenKind] = &[
    TokenKind::Keyword(Keyword::End),
    TokenKind::Keyword(Keyword::Else),
    TokenKind::Keyword(Keyword::ElseIf),
    TokenKind::Keyword(Keyword::Until),
];

/// Storage lengths to restore when discarding failed syntax.
#[derive(Clone, Copy)]
pub(super) struct Checkpoint {
    nodes: usize,
    lists: usize,
    pending: usize,
}

fn is_trivia(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace | TokenKind::Comment | TokenKind::BlockComment
    )
}
