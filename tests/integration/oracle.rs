//! Comparison against Luau's own parser.

use std::collections::HashMap;

use vermis::parse;
use vermis::token::{Symbol, TokenKind};
use vermis::tree::NodeKind;

use crate::support::oracle::{Lines, Position, Range, records};

fn category(kind: TokenKind) -> Option<&'static str> {
    Some(match kind {
        TokenKind::Whitespace | TokenKind::EndOfFile => return None,
        TokenKind::Keyword(_) => "keyword",
        TokenKind::Name => "name",
        TokenKind::Number => "number",

        TokenKind::RawString
        | TokenKind::QuotedString
        | TokenKind::InterpolatedStringStart
        | TokenKind::InterpolatedStringMiddle
        | TokenKind::InterpolatedStringEnd
        | TokenKind::InterpolatedStringSimple
        | TokenKind::MalformedString
        | TokenKind::InvalidInterpolationDoubleBrace => "string",

        TokenKind::Comment | TokenKind::BlockComment | TokenKind::MalformedComment => "comment",
        TokenKind::Attribute | TokenKind::Symbol(Symbol::AttributeOpen) => "attribute",
        TokenKind::InvalidUnicode { .. } | TokenKind::InvalidCharacter { .. } => "error",
        TokenKind::Symbol(_) => "symbol",
    })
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

    for record in records() {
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

    for record in records()
        .into_iter()
        .filter(|record| !record.tokens.is_empty())
    {
        let tree = parse(&record.source);
        let lines = Lines::new(&record.source);

        let actual: Vec<(String, Range)> = tree
            .tokens
            .iter()
            .filter_map(|token| {
                category(token.kind).map(|group| {
                    (
                        group.to_owned(),
                        lines.range(token.span.start, token.span.end),
                    )
                })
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

const STATEMENTS: &[(&str, &[&str])] = &[
    ("AstStatAssign", &["Assignment"]),
    ("AstStatBreak", &["Break"]),
    ("AstStatClass", &["Class", "Export"]),
    ("AstStatCompoundAssign", &["CompoundAssignment"]),
    ("AstStatContinue", &["Continue"]),
    ("AstStatDeclareGlobal", &["Declaration"]),
    ("AstStatExpr", &["CallStatement"]),
    ("AstStatFor", &["NumericFor"]),
    ("AstStatForIn", &["GenericFor"]),
    ("AstStatFunction", &["Function"]),
    ("AstStatIf", &["If"]),
    ("AstStatLocal", &["Local", "Constant", "Export"]),
    ("AstStatLocalFunction", &["Function", "Export"]),
    ("AstStatRepeat", &["Repeat"]),
    ("AstStatReturn", &["Return"]),
    ("AstStatTypeAlias", &["TypeAlias", "Export"]),
    ("AstStatTypeFunction", &["Function", "Export"]),
    ("AstStatWhile", &["While"]),
];

const EXPRESSIONS: &[(&str, &[&str])] = &[
    ("AstExprBinary", &["Binary"]),
    ("AstExprCall", &["Call", "MethodCall"]),
    ("AstExprConstantBool", &["Boolean"]),
    ("AstExprConstantNil", &["Nil"]),
    ("AstExprConstantNumber", &["Number"]),
    (
        "AstExprConstantString",
        &["String", "Name", "Interpolation", "Arguments"],
    ),
    ("AstExprFunction", &["Function"]),
    ("AstExprGlobal", &["Name"]),
    ("AstExprGroup", &["Group"]),
    ("AstExprIfElse", &["Conditional"]),
    ("AstExprIndexExpr", &["Index"]),
    ("AstExprIndexName", &["Field", "FunctionName"]),
    ("AstExprInstantiate", &["Instantiate"]),
    ("AstExprInterpString", &["Interpolation"]),
    ("AstExprLocal", &["Name"]),
    ("AstExprTable", &["Table", "Arguments"]),
    ("AstExprTypeAssertion", &["Assertion"]),
    ("AstExprUnary", &["Unary"]),
    ("AstExprVarargs", &["Variadic"]),
    ("AstGenericType", &["Generic", "Name"]),
    ("AstGenericTypePack", &["Name"]),
    ("AstTypeFunction", &["TypeFunction", "Function"]),
    ("AstTypeGroup", &["TypeGroup"]),
    ("AstTypeIntersection", &["TypeIntersection"]),
    ("AstTypePackGeneric", &["GenericPack"]),
    ("AstTypeReference", &["TypeName", "Name", "Nil"]),
    ("AstTypeSingletonBool", &["Boolean"]),
    ("AstTypeSingletonString", &["String"]),
    ("AstTypeTable", &["TypeTable"]),
    ("AstTypeTypeof", &["TypeOf"]),
    ("AstTypeUnion", &["TypeUnion", "TypeOptional"]),
];

fn variant(kind: &NodeKind) -> &'static str {
    let name = format!("{kind:?}");
    let name = name.split([' ', '{', '(']).next().unwrap_or_default();

    STATEMENTS
        .iter()
        .chain(EXPRESSIONS)
        .flat_map(|(_, names)| names.iter())
        .chain(&[
            "Branch",
            "FunctionName",
            "MethodCall",
            "TypeFunction",
            "Function",
        ])
        .find(|candidate| **candidate == name)
        .copied()
        .unwrap_or("")
}

/// Luau places these nodes where vermis has no equivalent: a statement's location includes its
/// trailing `;`, `elseif` nests another `if`, attributes and visibility precede function locations,
/// method and dotted function names have no node of their own, a function type ends before a
/// suffix on its parenthesized return, and declaration methods synthesize function types.
fn matches(
    kind: &str,
    location: Range,
    source: &[u8],
    lines: &Lines,
    index: &Index,
    allowed: &[&str],
) -> bool {
    let end = lines.offset(location.1);

    let trimmed = if end > 0 && source[end - 1] == b';' {
        let before = source[..end - 1]
            .iter()
            .rposition(|byte| !byte.is_ascii_whitespace())
            .map_or(0, |index| index + 1);

        (location.0, lines.position(before))
    } else {
        location
    };

    let exact = |span: Range| {
        index
            .spans
            .get(&span)
            .is_some_and(|names| names.iter().any(|name| allowed.contains(name)))
    };

    let starts = |names: &[&str]| {
        index
            .starts
            .get(&location.0)
            .is_some_and(|found| found.iter().any(|name| names.contains(name)))
    };

    let ends = |names: &[&str]| {
        index
            .ends
            .get(&location.1)
            .is_some_and(|found| found.iter().any(|name| names.contains(name)))
    };

    exact(location)
        || exact(trimmed)
        || (kind == "AstStatIf" && starts(&["Branch"]))
        || (matches!(
            kind,
            "AstExprFunction" | "AstStatFunction" | "AstStatLocalFunction"
        ) && ends(&["Function"]))
        || (kind == "AstExprIndexName" && starts(&["MethodCall", "FunctionName"]))
        || (kind == "AstTypeFunction"
            && (starts(&["TypeFunction"])
                || ends(&["TypeFunction"])
                || source[lines.offset(location.0)..].starts_with(b"function")))
}

#[derive(Default)]
struct Index {
    spans: HashMap<Range, Vec<&'static str>>,
    starts: HashMap<Position, Vec<&'static str>>,
    ends: HashMap<Position, Vec<&'static str>>,
}

#[test]
fn nodes() {
    let mut failures = Vec::new();

    for record in records().into_iter().filter(|record| record.is_accepted) {
        let tree = parse(&record.source);

        if !tree.diagnostics.is_empty() {
            continue;
        }

        let lines = Lines::new(&record.source);
        let mut index = Index::default();

        for node in &tree.nodes {
            let name = variant(&node.kind);
            let span = lines.range(node.span.start, node.span.end);

            index.spans.entry(span).or_default().push(name);
            index.starts.entry(span.0).or_default().push(name);
            index.ends.entry(span.1).or_default().push(name);
        }

        for (kind, location) in &record.nodes {
            let Some((_, allowed)) = STATEMENTS
                .iter()
                .chain(EXPRESSIONS)
                .find(|(name, _)| name == kind)
            else {
                continue;
            };

            if location.0 == location.1 {
                continue;
            }

            if !matches(kind, *location, &record.source, &lines, &index, allowed) {
                failures.push(format!(
                    "{}: Luau {kind} at {location:?} has no vermis {allowed:?}",
                    record.name
                ));
            }
        }
    }

    report("node", &failures);
}
