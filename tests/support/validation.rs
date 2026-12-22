use std::iter;

use vermis::parse;
use vermis::token::{Token, TokenKind};
use vermis::tree::{Element, NodeIndex, Tag, Tree};

/// Parses source and checks the invariants of its tree.
///
/// # Panics
/// Panics if the tree violates an invariant.
pub(crate) fn check(source: &[u8]) -> Tree<'_> {
    let tree = parse(source);

    check_tokens(&tree);
    check_diagnostics(&tree);

    for index in tree.nodes() {
        check_node(&tree, index);
        check_elements(&tree, index);
    }

    let root = tree.node(tree.root());
    assert_eq!(tree.text(tree.root()), source);
    assert_eq!(root.descendants().len(), tree.nodes().len() - 1);

    tree
}

/// Piece of source text.
pub(crate) enum Lexeme<'source> {
    /// Token or comment.
    Token(Token),

    /// Bytes between tokens and comments.
    Whitespace(&'source [u8]),
}

/// Splits source into its tokens, its comments and the whitespace around them.
///
/// # Panics
/// Panics if they overlap or leave out other bytes.
pub(crate) fn lexemes<'source>(
    source: &'source [u8],
    tokens: &[Token],
    comments: &[Token],
) -> Vec<Lexeme<'source>> {
    let mut lexemes = Vec::new();
    let mut comments = comments.iter().copied().peekable();
    let mut end = 0;

    for token in tokens {
        let leading =
            iter::from_fn(|| comments.next_if(|comment| comment.span().start < token.span().start));

        for token in leading.chain([*token]).collect::<Vec<_>>() {
            let span = token.span();
            let gap = &source[end..span.start];

            assert!(
                gap.iter().all(|byte| matches!(byte, b' ' | b'\t'..=b'\r')),
                "unread bytes {gap:?} before {token:?}"
            );

            if !gap.is_empty() {
                lexemes.push(Lexeme::Whitespace(gap));
            }

            lexemes.push(Lexeme::Token(token));
            end = span.end;
        }
    }

    assert_eq!(comments.next(), None, "comment after end-of-file token");
    assert_eq!(end, source.len());

    lexemes
}

/// Checks that tokens and comments cover the source and end where it does.
fn check_tokens(tree: &Tree<'_>) {
    let bytes: Vec<_> = lexemes(tree.source, &tree.tokens, &tree.comments)
        .into_iter()
        .flat_map(|lexeme| match lexeme {
            Lexeme::Token(token) => token.bytes(tree.source),
            Lexeme::Whitespace(bytes) => bytes,
        })
        .copied()
        .collect();

    assert_eq!(bytes, tree.source);

    let (end_of_file, tokens) = tree.tokens.split_last().expect("end-of-file token");
    assert_eq!(end_of_file.kind, TokenKind::EndOfFile);
    assert!(end_of_file.span().is_empty());

    for token in tokens {
        assert_ne!(token.kind, TokenKind::EndOfFile);
        assert!(!token.kind.is_comment());
        assert!(!token.span().is_empty());
    }

    for comment in &tree.comments {
        assert!(comment.kind.is_comment());
    }
}

fn check_diagnostics(tree: &Tree<'_>) {
    for diagnostic in &tree.diagnostics {
        let span = diagnostic.span;

        assert!(span.start <= span.end && span.end <= tree.source.len());
    }
}

/// Checks that a node's source range agrees with its token range.
fn check_node(tree: &Tree<'_>, index: NodeIndex) {
    let node = tree.node(index);
    let tag = node.tag();
    let span = node.span();
    let tokens = node.tokens();

    assert!(
        span.start <= span.end && span.end <= tree.source.len(),
        "{tag:?}"
    );

    assert!(tokens.start <= tokens.end && tokens.end.get() <= tree.tokens.len());

    if tag == Tag::Missing {
        assert!(span.is_empty());
        assert_eq!(tokens.start, tokens.end);
    }

    let range = &tree.tokens[tokens.start.get()..tokens.end.get()];

    if let (Some(first), Some(last)) = (range.first(), range.last())
        && tag != Tag::Root
    {
        assert_eq!(span.start, first.span().start);
        assert!(span.end >= last.span().end);

        if let Some(next) = tree.tokens.get(tokens.end.get()) {
            assert!(span.end <= next.span().start);
        }
    }
}

/// Checks that a node's elements follow each other in the source and in storage.
///
/// Only an error may leave out tokens in its range, as valid syntax accounts for each one.
fn check_elements(tree: &Tree<'_>, index: NodeIndex) {
    let node = tree.node(index);
    let tag = node.tag();
    let tokens = node.tokens();
    let span = node.span();
    let is_complete = tree.diagnostics.is_empty();

    let mut token = tokens.start.get();
    let mut end = span.start;
    let mut stored = node.descendants().next().unwrap_or(index).get();

    for element in node.elements() {
        let range = match element {
            Element::Token(token) => token.get()..token.get() + 1,

            Element::Node(child) => {
                let child_node = tree.node(child);
                let first = child_node.descendants().next().unwrap_or(child);
                assert_eq!(first.get(), stored, "detached node before {child:?}");
                stored = child.get() + 1;

                let child_span = child_node.span();
                assert!(child_span.start >= end, "{tag:?}: overlapping {element:?}");
                end = child_span.end;

                child_node.tokens().start.get()..child_node.tokens().end.get()
            }
        };

        assert!(range.start >= token, "{tag:?}: unordered {element:?}");

        assert!(
            !is_complete || range.start == token,
            "{tag:?}: unread token before {element:?}"
        );

        token = range.end;
    }

    assert_eq!(stored, index.get(), "detached node before {index:?}");
    assert!(end <= span.end, "{tag:?}: child outside node");
    assert!(token <= tokens.end.get(), "{tag:?}: element outside node");

    assert!(
        !is_complete || token == tokens.end.get(),
        "{tag:?}: unread token at the end"
    );
}
