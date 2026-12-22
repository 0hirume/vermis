//! Comparison against Luau's own parser.

use std::collections::HashMap;

use vermis::parse;
use vermis::token::{Symbol, TokenKind};
use vermis::tree::{Tag, Tree};

use crate::support::oracle::{Lines, Position, RECORDS, Range};
use crate::support::{Lexeme, lexemes};

/// Returns Luau's name for a kind of token.
fn luau_name(kind: TokenKind) -> String {
    let name = match kind {
        TokenKind::EndOfFile => "Eof",
        TokenKind::Comment => "Comment",
        TokenKind::BlockComment => "BlockComment",
        TokenKind::Name => "Name",
        TokenKind::Number => "Number",
        TokenKind::RawString => "RawString",
        TokenKind::QuotedString => "QuotedString",
        TokenKind::InterpolatedStringStart => "InterpStringBegin",
        TokenKind::InterpolatedStringMiddle => "InterpStringMid",
        TokenKind::InterpolatedStringEnd => "InterpStringEnd",
        TokenKind::InterpolatedStringSimple => "InterpStringSimple",
        TokenKind::Attribute => "Attribute",
        TokenKind::MalformedString => "BrokenString",
        TokenKind::MalformedComment => "BrokenComment",
        TokenKind::InvalidUnicode => "BrokenUnicode",
        TokenKind::InvalidInterpolationDoubleBrace => "BrokenInterpDoubleBrace",
        TokenKind::InvalidCharacter { byte } => return char::from(byte).to_string(),

        TokenKind::Keyword(keyword) => {
            let spelling = String::from_utf8_lossy(keyword.bytes());
            let (initial, rest) = spelling.split_at(1);

            return format!("Reserved{}{rest}", initial.to_ascii_uppercase());
        }

        TokenKind::Symbol(symbol) => match symbol {
            Symbol::Equal => "Equal",
            Symbol::LessThanOrEqual => "LessEqual",
            Symbol::GreaterThanOrEqual => "GreaterEqual",
            Symbol::NotEqual => "NotEqual",
            Symbol::Concatenate => "Dot2",
            Symbol::Ellipsis => "Dot3",
            Symbol::Arrow => "SkinnyArrow",
            Symbol::DoubleColon => "DoubleColon",
            Symbol::FloorDivide => "FloorDiv",
            Symbol::AddAssignment => "AddAssign",
            Symbol::SubtractAssignment => "SubAssign",
            Symbol::MultiplyAssignment => "MulAssign",
            Symbol::DivideAssignment => "DivAssign",
            Symbol::FloorDivideAssignment => "FloorDivAssign",
            Symbol::ModuloAssignment => "ModAssign",
            Symbol::PowerAssignment => "PowAssign",
            Symbol::ConcatenateAssignment => "ConcatAssign",
            Symbol::AttributeOpen => "AttributeOpen",
            _ => return String::from_utf8_lossy(symbol.bytes()).into_owned(),
        },
    };

    name.to_owned()
}

fn report(kind: &str, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} {kind} disagreements with Luau:\n{}",
        failures.len(),
        failures
            .iter()
            .take(200)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn verdicts() {
    let mut failures = Vec::new();

    for record in &*RECORDS {
        let tree = parse(&record.source);

        if tree.diagnostics.is_empty() != record.is_accepted {
            failures.push(format!(
                "{}: Luau {}, vermis {}",
                record.name,
                if record.is_accepted {
                    "accepts".to_owned()
                } else {
                    format!("rejects at {}", record.rejection)
                },
                tree.diagnostics.first().map_or_else(
                    || "accepts".to_owned(),
                    |diagnostic| format!("rejects: {}", diagnostic.message)
                )
            ));
        }
    }

    report("verdict", &failures);
}

#[test]
fn tokens() {
    let mut failures = Vec::new();

    for record in RECORDS.iter().filter(|record| !record.tokens.is_empty()) {
        let tree = parse(&record.source);
        let lines = Lines::new(&record.source);

        let actual: Vec<(String, Range)> = lexemes(&record.source, &tree.tokens, &tree.comments)
            .into_iter()
            .filter_map(|lexeme| {
                let Lexeme::Token(token) = lexeme else {
                    return None;
                };

                let span = token.span();

                (token.kind != TokenKind::EndOfFile)
                    .then(|| (luau_name(token.kind), lines.range(span.start, span.end)))
            })
            .collect();

        if let Some(index) = (0..record.tokens.len().max(actual.len()))
            .find(|index| record.tokens.get(*index) != actual.get(*index))
        {
            failures.push(format!(
                "{}: Luau {:?}, vermis {:?}",
                record.name,
                record.tokens.get(index),
                actual.get(index)
            ));
        }
    }

    report("token", &failures);
}

/// Kinds of node that each kind of Luau node may correspond to.
const KINDS: &[(&str, &[Tag])] = &[
    ("AstStatAssign", &[Tag::Assignment]),
    ("AstStatBreak", &[Tag::Break]),
    ("AstStatClass", &[Tag::Class, Tag::Export]),
    ("AstStatCompoundAssign", &[Tag::CompoundAssignment]),
    ("AstStatContinue", &[Tag::Continue]),
    ("AstStatDeclareGlobal", &[Tag::Declaration]),
    ("AstStatExpr", &[Tag::CallStatement]),
    ("AstStatFor", &[Tag::NumericFor]),
    ("AstStatForIn", &[Tag::GenericFor]),
    ("AstStatFunction", &[Tag::Function]),
    ("AstStatIf", &[Tag::If]),
    ("AstStatLocal", &[Tag::Local, Tag::Constant, Tag::Export]),
    ("AstStatLocalFunction", &[Tag::Function, Tag::Export]),
    ("AstStatRepeat", &[Tag::Repeat]),
    ("AstStatReturn", &[Tag::Return]),
    ("AstStatTypeAlias", &[Tag::TypeAlias, Tag::Export]),
    ("AstStatTypeFunction", &[Tag::Function, Tag::Export]),
    ("AstStatWhile", &[Tag::While]),
    ("AstExprBinary", &[Tag::Binary]),
    ("AstExprCall", &[Tag::Call, Tag::MethodCall]),
    ("AstExprConstantBool", &[Tag::Boolean]),
    ("AstExprConstantNil", &[Tag::Nil]),
    ("AstExprConstantNumber", &[Tag::Number]),
    (
        "AstExprConstantString",
        &[Tag::String, Tag::Name, Tag::Interpolation, Tag::Arguments],
    ),
    ("AstExprFunction", &[Tag::Function]),
    ("AstExprGlobal", &[Tag::Name]),
    ("AstExprGroup", &[Tag::Group]),
    ("AstExprIfElse", &[Tag::Conditional]),
    ("AstExprIndexExpr", &[Tag::Index]),
    ("AstExprIndexName", &[Tag::Field, Tag::FunctionName]),
    ("AstExprInstantiate", &[Tag::Instantiate]),
    ("AstExprInterpString", &[Tag::Interpolation]),
    ("AstExprLocal", &[Tag::Name]),
    ("AstExprTable", &[Tag::Table, Tag::Arguments]),
    ("AstExprTypeAssertion", &[Tag::Assertion]),
    ("AstExprUnary", &[Tag::Unary]),
    ("AstExprVarargs", &[Tag::Variadic]),
    ("AstGenericType", &[Tag::Generic, Tag::Name]),
    ("AstGenericTypePack", &[Tag::Name]),
    ("AstTypeFunction", &[Tag::TypeFunction, Tag::Function]),
    ("AstTypeGroup", &[Tag::TypeGroup]),
    ("AstTypeIntersection", &[Tag::TypeIntersection]),
    ("AstTypePackGeneric", &[Tag::GenericPack]),
    ("AstTypeReference", &[Tag::TypeName, Tag::Name, Tag::Nil]),
    ("AstTypeSingletonBool", &[Tag::Boolean]),
    ("AstTypeSingletonString", &[Tag::String]),
    ("AstTypeTable", &[Tag::TypeTable]),
    ("AstTypeTypeof", &[Tag::TypeOf]),
    ("AstTypeUnion", &[Tag::TypeUnion, Tag::TypeOptional]),
];

/// Nodes of a tree by where they start and end.
#[derive(Default)]
struct Index {
    spans: HashMap<Range, Vec<Tag>>,
    starts: HashMap<Position, Vec<Tag>>,
    ends: HashMap<Position, Vec<Tag>>,
}

impl Index {
    fn new(tree: &Tree<'_>, lines: &Lines) -> Self {
        let mut index = Self::default();

        for node in tree.nodes().map(|index| tree.node(index)) {
            let span = lines.range(node.span().start, node.span().end);

            index.spans.entry(span).or_default().push(node.tag());
            index.starts.entry(span.0).or_default().push(node.tag());
            index.ends.entry(span.1).or_default().push(node.tag());
        }

        index
    }

    fn spans(&self, span: Range, allowed: &[Tag]) -> bool {
        contains_any(self.spans.get(&span), allowed)
    }

    fn starts(&self, position: Position, allowed: &[Tag]) -> bool {
        contains_any(self.starts.get(&position), allowed)
    }

    fn ends(&self, position: Position, allowed: &[Tag]) -> bool {
        contains_any(self.ends.get(&position), allowed)
    }
}

fn contains_any(found: Option<&Vec<Tag>>, allowed: &[Tag]) -> bool {
    found.is_some_and(|found| found.iter().any(|tag| allowed.contains(tag)))
}

/// Returns where Luau's location ends once it leaves out a trailing `;`.
fn without_semicolon(source: &[u8], end: usize) -> usize {
    match source[..end].split_last() {
        Some((b';', before)) => before.trim_ascii_end().len(),
        _ => end,
    }
}

/// Whether the tree has a node where Luau does, allowing for how their locations differ.
///
/// In Luau, a statement's location includes its trailing `;`, `elseif` nests another `if`,
/// attributes and visibility precede function locations, method and dotted function names have no
/// node of their own, a function type ends before a suffix on its parenthesized return, as does
/// the alias it belongs to, and declaration methods synthesize function types.
fn matches(
    kind: &str,
    location: Range,
    source: &[u8],
    lines: &Lines,
    index: &Index,
    allowed: &[Tag],
) -> bool {
    let (start, end) = location;
    let offset = lines.offset(end);
    let trimmed = lines.position(without_semicolon(source, offset));

    if index.spans(location, allowed) || index.spans((start, trimmed), allowed) {
        return true;
    }

    match kind {
        "AstStatIf" => index.starts(start, &[Tag::Branch]),

        "AstExprFunction" | "AstStatFunction" | "AstStatLocalFunction" => {
            index.ends(end, &[Tag::Function])
        }

        "AstExprIndexName" => index.starts(start, &[Tag::MethodCall, Tag::FunctionName]),

        "AstTypeFunction" => {
            index.starts(start, &[Tag::TypeFunction])
                || index.ends(end, &[Tag::TypeFunction])
                || source[lines.offset(start)..].starts_with(b"function")
        }

        "AstStatTypeAlias" => {
            source[offset..].starts_with(b"?")
                && index.spans((start, lines.position(offset + 1)), allowed)
        }

        _ => false,
    }
}

#[test]
fn nodes() {
    let mut failures = Vec::new();

    for record in RECORDS.iter().filter(|record| record.is_accepted) {
        let tree = parse(&record.source);

        if !tree.diagnostics.is_empty() {
            continue;
        }

        let lines = Lines::new(&record.source);
        let index = Index::new(&tree, &lines);

        for (kind, location) in &record.nodes {
            let Some((_, allowed)) = KINDS.iter().find(|(name, _)| name == kind) else {
                continue;
            };

            if location.0 != location.1
                && !matches(kind, *location, &record.source, &lines, &index, allowed)
            {
                failures.push(format!(
                    "{}: Luau {kind} at {location:?} has no vermis {allowed:?}",
                    record.name
                ));
            }
        }
    }

    report("node", &failures);
}
