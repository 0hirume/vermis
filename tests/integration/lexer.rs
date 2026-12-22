//! Lexer tests.

use vermis::lexer::{Lexemes, lex};
use vermis::token::{Keyword, Symbol, TokenKind};

use crate::support::{Lexeme, check, fixture, lexemes};

#[test]
fn lexemes_partition_arbitrary_bytes() {
    let source = fixture!("lexer/partition");

    let reconstructed: Vec<_> = pieces(source)
        .into_iter()
        .flat_map(|(_, bytes)| bytes)
        .copied()
        .collect();

    assert_eq!(reconstructed, source);
}

#[test]
fn recognizes_longest_operators() {
    let source = fixture!("lexer/operators");

    assert_eq!(
        syntax(source),
        [
            TokenKind::Symbol(Symbol::Equal),
            TokenKind::Symbol(Symbol::LessThanOrEqual),
            TokenKind::Symbol(Symbol::GreaterThanOrEqual),
            TokenKind::Symbol(Symbol::NotEqual),
            TokenKind::Symbol(Symbol::Concatenate),
            TokenKind::Symbol(Symbol::Ellipsis),
            TokenKind::Symbol(Symbol::Arrow),
            TokenKind::Symbol(Symbol::DoubleColon),
            TokenKind::Symbol(Symbol::FloorDivide),
            TokenKind::Symbol(Symbol::AddAssignment),
            TokenKind::Symbol(Symbol::SubtractAssignment),
            TokenKind::Symbol(Symbol::MultiplyAssignment),
            TokenKind::Symbol(Symbol::DivideAssignment),
            TokenKind::Symbol(Symbol::FloorDivideAssignment),
            TokenKind::Symbol(Symbol::ModuloAssignment),
            TokenKind::Symbol(Symbol::PowerAssignment),
            TokenKind::Symbol(Symbol::ConcatenateAssignment),
        ]
    );
}

#[test]
fn recognizes_comments_and_strings() {
    let source = fixture!("lexer/comments");

    assert_eq!(
        syntax(source),
        [
            TokenKind::Comment,
            TokenKind::BlockComment,
            TokenKind::RawString,
            TokenKind::QuotedString,
            TokenKind::QuotedString,
        ]
    );
}

#[test]
fn tracks_interpolated_braces() {
    let source = fixture!("lexer/braces");

    assert_eq!(
        syntax(source),
        [
            TokenKind::InterpolatedStringSimple,
            TokenKind::InterpolatedStringStart,
            TokenKind::Name,
            TokenKind::InterpolatedStringEnd,
            TokenKind::InvalidInterpolationDoubleBrace,
            TokenKind::Name,
            TokenKind::InterpolatedStringEnd,
        ]
    );
}

#[test]
fn handles_unicode_without_requiring_utf8() {
    let source = fixture!("lexer/unicode/mixed");
    let tokens = check(source).tokens;

    assert_eq!(
        syntax(source),
        [
            TokenKind::InvalidUnicode,
            TokenKind::InvalidUnicode,
            TokenKind::InvalidUnicode,
            TokenKind::InvalidCharacter { byte: b'!' },
            TokenKind::InvalidUnicode,
            TokenKind::QuotedString,
        ]
    );

    let Err(_) = tokens[0].utf8(source) else {
        panic!("expected invalid UTF-8 error");
    };

    assert_eq!(tokens[4].utf8(source), Ok("☃"));
}

#[test]
fn scans_names_and_number_like_sequences() {
    let source = fixture!("lexer/names");

    assert_eq!(
        syntax(source),
        [
            TokenKind::Keyword(Keyword::Local),
            TokenKind::Name,
            TokenKind::Symbol(Symbol::Assignment),
            TokenKind::Number,
            TokenKind::Number,
            TokenKind::Number,
        ]
    );
}

#[test]
fn empty_and_whitespace() {
    assert_tokens(fixture!("lexer/empty"), &[]);

    assert_pieces(fixture!("lexer/whitespace"), &[(None, b" \t\r\n\x0b\x0c")]);
}

#[test]
fn malformed_delimiters() {
    assert_tokens(
        fixture!("lexer/delimiters/opening"),
        &[(TokenKind::MalformedString, b"[="), (TokenKind::Name, b"x")],
    );

    assert_tokens(
        fixture!("lexer/delimiters/comment"),
        &[(TokenKind::Comment, b"--[=x")],
    );

    assert_tokens(
        fixture!("lexer/delimiters/unfinished"),
        &[(TokenKind::MalformedComment, b"--[[")],
    );

    assert_tokens(
        fixture!("lexer/delimiters/mismatch"),
        &[(TokenKind::MalformedString, b"[=[x]]")],
    );

    assert_tokens(
        fixture!("lexer/delimiters/closing"),
        &[(TokenKind::RawString, b"[=[x]]=]")],
    );

    assert_tokens(
        fixture!("lexer/delimiters/index"),
        &[
            (TokenKind::Symbol(Symbol::LeftBracket), b"["),
            (TokenKind::Name, b"x"),
            (TokenKind::Symbol(Symbol::RightBracket), b"]"),
        ],
    );
}

#[test]
fn escapes_and_unfinished_strings() {
    for source in [
        fixture!("lexer/strings/whitespace"),
        fixture!("lexer/strings/carriage"),
        fixture!("lexer/strings/line"),
        fixture!("lexer/strings/hexadecimal"),
        fixture!("lexer/strings/unicode"),
        fixture!("lexer/strings/decimal"),
        fixture!("lexer/strings/double"),
        fixture!("lexer/strings/single"),
    ] {
        assert_tokens(source, &[(TokenKind::QuotedString, source)]);
    }

    for source in [
        fixture!("lexer/strings/empty"),
        fixture!("lexer/strings/escape"),
        fixture!("lexer/strings/interpolation"),
        fixture!("lexer/strings/raw"),
    ] {
        assert_tokens(source, &[(TokenKind::MalformedString, source)]);
    }

    assert_pieces(
        fixture!("lexer/strings/newline"),
        &[
            (Some(TokenKind::MalformedString), b"'x"),
            (None, b"\n"),
            (Some(TokenKind::Name), b"y"),
        ],
    );
}

#[test]
fn interpolation_modes() {
    assert_tokens(
        fixture!("lexer/interpolation/adjacent"),
        &[
            (TokenKind::InterpolatedStringStart, b"`{"),
            (TokenKind::Name, b"a"),
            (TokenKind::InterpolatedStringMiddle, b"}{"),
            (TokenKind::Name, b"b"),
            (TokenKind::InterpolatedStringEnd, b"}`"),
        ],
    );

    assert_pieces(
        fixture!("lexer/interpolation/table"),
        &[
            (Some(TokenKind::InterpolatedStringStart), b"`{"),
            (None, b" "),
            (Some(TokenKind::Symbol(Symbol::LeftBrace)), b"{"),
            (Some(TokenKind::Name), b"x"),
            (Some(TokenKind::Symbol(Symbol::RightBrace)), b"}"),
            (None, b" "),
            (Some(TokenKind::InterpolatedStringEnd), b"}`"),
        ],
    );

    assert_tokens(
        fixture!("lexer/interpolation/nested"),
        &[
            (TokenKind::InterpolatedStringStart, b"`{"),
            (TokenKind::InterpolatedStringStart, b"`{"),
            (TokenKind::Name, b"x"),
            (TokenKind::InterpolatedStringEnd, b"}`"),
            (TokenKind::InterpolatedStringEnd, b"}`"),
        ],
    );

    assert_tokens(
        fixture!("lexer/interpolation/escapes"),
        &[(TokenKind::InterpolatedStringSimple, b"`\\u{2603}\\{x`")],
    );
}

#[test]
fn broken_braces_have_separate_diagnostic_span() {
    let source = fixture!("lexer/interpolation/broken");
    let token = check(source).tokens[0];
    assert_eq!(token.kind, TokenKind::InvalidInterpolationDoubleBrace);

    assert_eq!(token.bytes(source), b"`{{");
    assert_eq!(token.diagnostic_span().bytes(source), b"`");
}

#[test]
fn attributes() {
    assert_tokens(
        fixture!("lexer/attributes"),
        &[
            (TokenKind::Attribute, b"@native"),
            (TokenKind::Symbol(Symbol::AttributeOpen), b"@["),
            (TokenKind::Name, b"x"),
            (TokenKind::Symbol(Symbol::RightBracket), b"]"),
            (TokenKind::Attribute, b"@"),
            (TokenKind::Number, b"1"),
        ],
    );
}

#[test]
fn upstream_unicode_decoding_is_not_scalar_validation() {
    for (source, codepoint) in [
        (fixture!("lexer/unicode/zero"), 0),
        (fixture!("lexer/unicode/control"), 0x7f),
        (fixture!("lexer/unicode/surrogate"), 0xd800),
        (fixture!("lexer/unicode/overflow"), 0x0011_0000),
        (fixture!("lexer/unicode/maximum"), 0x001f_ffff),
        (fixture!("lexer/unicode/emoji"), 0x1f600),
        (fixture!("lexer/unicode/truncated"), 0),
    ] {
        assert_tokens(source, &[(TokenKind::InvalidUnicode, source)]);
        assert_eq!(lex(source).tokens[0].codepoint(source), Some(codepoint));
    }
}

#[test]
fn nul_ends_lexical_bodies_but_is_preserved() {
    for (source, prefix, kind) in [
        (
            fixture!("lexer/null/quoted"),
            b"'x".as_slice(),
            TokenKind::MalformedString,
        ),
        (
            fixture!("lexer/null/raw"),
            b"[[x".as_slice(),
            TokenKind::MalformedString,
        ),
        (
            fixture!("lexer/null/interpolation"),
            b"`x".as_slice(),
            TokenKind::MalformedString,
        ),
        (
            fixture!("lexer/null/comment"),
            b"--x".as_slice(),
            TokenKind::Comment,
        ),
        (
            fixture!("lexer/null/block"),
            b"--[[x".as_slice(),
            TokenKind::MalformedComment,
        ),
    ] {
        assert_tokens(
            source,
            &[
                (kind, prefix),
                (TokenKind::InvalidCharacter { byte: 0 }, b"\0"),
                (TokenKind::Name, b"tail"),
            ],
        );
    }
}

#[test]
fn every_byte_pair_round_trips() {
    for first in u8::MIN..=u8::MAX {
        for second in u8::MIN..=u8::MAX {
            check(&[first, second]);
        }
    }
}

#[test]
fn preserves_embedded_nul() {
    let source = fixture!("lexer/null/embedded");
    let tokens = check(source).tokens;

    let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();

    assert_eq!(
        kinds,
        [
            TokenKind::Name,
            TokenKind::InvalidCharacter { byte: 0 },
            TokenKind::Name,
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn classifies_reserved_keywords() {
    let names: Vec<_> = fixture!("lexer/keywords/reserved")
        .split(u8::is_ascii_whitespace)
        .filter(|name| !name.is_empty())
        .collect();

    let keywords = [
        Keyword::And,
        Keyword::Break,
        Keyword::Do,
        Keyword::Else,
        Keyword::ElseIf,
        Keyword::End,
        Keyword::False,
        Keyword::For,
        Keyword::Function,
        Keyword::If,
        Keyword::In,
        Keyword::Local,
        Keyword::Nil,
        Keyword::Not,
        Keyword::Or,
        Keyword::Repeat,
        Keyword::Return,
        Keyword::Then,
        Keyword::True,
        Keyword::Until,
        Keyword::While,
    ];

    assert_eq!(names.len(), keywords.len());

    for (name, keyword) in names.into_iter().zip(keywords) {
        assert_eq!(first_kind(name), TokenKind::Keyword(keyword));
        assert_eq!(first_kind(&name.to_ascii_uppercase()), TokenKind::Name);

        for suffix in *b"x_0" {
            let mut extended = name.to_vec();
            extended.push(suffix);

            assert_eq!(first_kind(&extended), TokenKind::Name);
        }
    }
}

#[test]
fn keeps_contextual_keywords_as_names() {
    let names: Vec<_> = fixture!("lexer/keywords/contextual")
        .split(u8::is_ascii_whitespace)
        .filter(|name| !name.is_empty())
        .collect();

    assert_eq!(names.len(), 14);

    for name in names {
        assert_eq!(first_kind(name), TokenKind::Name);
    }
}

fn syntax(source: &[u8]) -> Vec<TokenKind> {
    pieces(source)
        .into_iter()
        .filter_map(|(kind, _)| kind)
        .collect()
}

/// Returns the bytes of every token, comment and run of whitespace, the last without a kind.
fn pieces(source: &[u8]) -> Vec<(Option<TokenKind>, &[u8])> {
    let tree = check(source);
    let Lexemes { tokens, comments } = lex(source);
    assert_eq!(tokens, tree.tokens);
    assert_eq!(comments, tree.comments);

    lexemes(source, &tokens, &comments)
        .into_iter()
        .filter_map(|lexeme| match lexeme {
            Lexeme::Token(token) if token.kind == TokenKind::EndOfFile => None,
            Lexeme::Token(token) => Some((Some(token.kind), token.bytes(source))),
            Lexeme::Whitespace(bytes) => Some((None, bytes)),
        })
        .collect()
}

fn assert_pieces(source: &[u8], expected: &[(Option<TokenKind>, &[u8])]) {
    assert_eq!(pieces(source), expected);
}

fn assert_tokens(source: &[u8], expected: &[(TokenKind, &[u8])]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|(kind, bytes)| (Some(*kind), *bytes))
        .collect();

    assert_pieces(source, &expected);
}

fn first_kind(source: &[u8]) -> TokenKind {
    check(source).tokens[0].kind
}
