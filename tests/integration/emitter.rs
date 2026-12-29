//! Emitter regression tests.

use vermis::emitter::{Emitter, LineEnding, Output};
use vermis::lexer::{Lexemes, lex};
use vermis::token::TokenKind;
use vermis::tree::{NodeIndex, Tag, Tree};

use crate::support::fixtures::Fixture;
use crate::support::{Lexeme, accepted, fixture, fixtures, lexemes};

#[test]
fn generated_symbols_keep_interpolation_intact() {
    for Fixture { name, source } in fixtures("emitter/interpolation") {
        assert_eq!(emit(&source, true), source, "{name}");
    }
}

#[test]
fn token_separation_is_preserved() {
    macro_rules! check {
        ($($name:literal => $expected:literal),+ $(,)?) => {
            $(assert_eq!(
                emit(fixture!($name), false).escape_ascii().to_string(),
                fixture!($expected).escape_ascii().to_string()
            );)+
        };
    }

    check!(
        "emitter/separation/local/source" => "emitter/separation/local/expected",
        "emitter/separation/conjunction/source" => "emitter/separation/conjunction/source",
        "emitter/separation/number/source" => "emitter/separation/number/source",
        "emitter/separation/subtraction/source" => "emitter/separation/subtraction/expected",
        "emitter/separation/index/source" => "emitter/separation/index/expected",
        "emitter/separation/table/source" => "emitter/separation/table/expected",
        "emitter/separation/interpolation/source" => "emitter/separation/interpolation/expected",
        "emitter/separation/comment/source" => "emitter/separation/comment/expected",
    );
}

#[test]
fn programs_preserve_syntax_through_emission() {
    let source = fixture!("emitter/program");
    assert_eq!(emit(source, true), source);
    assert!(emit(source, false).len() < source.len());
}

fn emit(source: &[u8], preserve_whitespace: bool) -> Vec<u8> {
    let tree = accepted(source);

    let mut emitter = Emitter::new(&tree, LineEnding::LineFeed);

    for lexeme in lexemes(source, &tree.tokens, &tree.comments) {
        match lexeme {
            Lexeme::Whitespace(bytes) if preserve_whitespace => emitter.whitespace(bytes),
            Lexeme::Whitespace(_) => {}

            Lexeme::Token(token) => match token.kind {
                TokenKind::Keyword(keyword) => emitter.keyword(keyword),
                TokenKind::Symbol(symbol) => emitter.symbol(symbol),
                _ => emitter.token(token),
            },
        }
    }

    let Output { text, .. } = emitter.finish();
    let output = text.into_owned();
    let reparsed = accepted(&output);

    assert_eq!(tokens(&output), tokens(source));
    assert_eq!(structure(&reparsed), structure(&tree));

    output
}

fn tokens(source: &[u8]) -> Vec<(TokenKind, Vec<u8>)> {
    let Lexemes { tokens, comments } = lex(source);

    lexemes(source, &tokens, &comments)
        .into_iter()
        .filter_map(|lexeme| match lexeme {
            Lexeme::Token(token) => Some((token.kind, token.bytes(source).to_vec())),
            Lexeme::Whitespace(_) => None,
        })
        .collect()
}

fn structure(tree: &Tree<'_>) -> Vec<(Tag, Vec<NodeIndex>)> {
    tree.nodes()
        .map(|index| tree.node(index))
        .map(|node| (node.tag(), node.children().collect()))
        .collect()
}
