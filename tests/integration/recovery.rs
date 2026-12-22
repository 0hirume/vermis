//! Trees of incomplete and malformed source.

use vermis::tree::{NodeKind, Tag};

use crate::support::fixtures::Fixture;
use crate::support::{check, fields, first, fixture, fixtures, rejected};

#[test]
fn every_prefix_yields_a_valid_tree() {
    for Fixture { source, .. } in fixtures("prefixes").into_iter().chain(fixtures("accepted")) {
        for end in 0..=source.len() {
            check(&source[..end]);
        }
    }
}

#[test]
fn every_byte_after_an_opening_yields_a_valid_tree() {
    for byte in u8::MIN..=u8::MAX {
        check(&[b'l', byte]);
        check(&[b'<', byte]);
        check(&[b'{', b'F', b'=', b'{', byte]);
    }
}

#[test]
fn absent_initializers_are_missing_nodes() {
    let tree = rejected(fixture!("recovery/initializer"));
    let (bindings, values) = fields!(tree, first(&tree, Tag::Local), Local { bindings, values });

    let [binding] = tree.list(bindings) else {
        panic!("expected one binding");
    };

    let (name, annotation) = fields!(tree, binding.node, Binding { name, annotation });
    assert_eq!(tree.text(name), b"value");
    assert!(annotation.is_none());

    let [value] = tree.list(values) else {
        panic!("expected one value");
    };

    let value = tree.node(value.node);
    assert_eq!(value.tag(), Tag::Missing);
    assert_eq!(value.span().start, 13);
}

#[test]
fn incomplete_syntax_keeps_its_kind() {
    for (source, expected) in [
        (
            fixture!("recovery/declarations/bindings"),
            [Tag::Local, Tag::Binding].as_slice(),
        ),
        (
            fixture!("recovery/declarations/function"),
            &[Tag::Function, Tag::Parameters],
        ),
        (
            fixture!("recovery/declarations/qualification"),
            &[Tag::Function, Tag::FunctionName],
        ),
        (
            fixture!("recovery/declarations/parameter"),
            &[Tag::Function, Tag::Binding],
        ),
        (
            fixture!("recovery/declarations/signature"),
            &[Tag::Function, Tag::Parameters],
        ),
        (
            fixture!("recovery/declarations/annotation"),
            &[Tag::Declaration],
        ),
        (
            fixture!("recovery/declarations/class"),
            &[Tag::Declaration, Tag::Class, Tag::TypeField],
        ),
        (fixture!("recovery/declarations/alias"), &[Tag::TypeAlias]),
        (
            fixture!("recovery/declarations/generics"),
            &[Tag::TypeAlias, Tag::Generics, Tag::Generic],
        ),
        (
            fixture!("recovery/declarations/table"),
            &[Tag::TypeAlias, Tag::TypeTable, Tag::TypeField],
        ),
        (
            fixture!("recovery/declarations/result"),
            &[Tag::TypeFunction],
        ),
        (
            fixture!("recovery/declarations/namespace"),
            &[Tag::TypeName],
        ),
        (
            fixture!("recovery/declarations/arguments"),
            &[Tag::Call, Tag::Arguments],
        ),
        (fixture!("recovery/declarations/method"), &[Tag::MethodCall]),
        (fixture!("recovery/declarations/binary"), &[Tag::Binary]),
        (
            fixture!("recovery/declarations/interpolation"),
            &[Tag::Interpolation, Tag::Binary],
        ),
        (
            fixture!("recovery/declarations/attributes"),
            &[
                Tag::Attributes,
                Tag::Attribute,
                Tag::Arguments,
                Tag::Function,
            ],
        ),
        (
            fixture!("recovery/declarations/callback"),
            &[Tag::Declaration, Tag::Attributes, Tag::TypeFunction],
        ),
    ] {
        let tree = rejected(source);
        first(&tree, Tag::Missing);

        for tag in expected {
            first(&tree, *tag);
        }
    }
}

#[test]
fn unfinished_calls_keep_their_arguments() {
    let tree = rejected(fixture!("recovery/expressions"));
    let arguments = fields!(tree, first(&tree, Tag::Call), Call { arguments });
    let values = fields!(tree, arguments, Arguments { values });

    let [complete, incomplete] = tree.list(values) else {
        panic!("expected two arguments");
    };

    assert_eq!(tree.text(complete.node), b"first");

    let (left, right) = fields!(tree, incomplete.node, Binary { left, right });
    assert_eq!(tree.text(left), b"second");
    assert_eq!(tree.node(right).tag(), Tag::Missing);
}

#[test]
fn unfinished_functions_keep_an_empty_body() {
    let tree = rejected(fixture!("recovery/function"));
    let function = first(&tree, Tag::Function);
    let body = fields!(tree, function, Function { body }).expect("function body");
    let (function, body) = (tree.node(function), tree.node(body));

    assert!(body.span().start >= function.span().start);
    assert!(body.span().end <= function.span().end);
    assert!(body.tokens().end <= function.tokens().end);
}

#[test]
fn unfinished_functions_keep_their_attributes() {
    let tree = rejected(fixture!("recovery/attributes"));

    let attributes = tree
        .nodes()
        .find_map(|index| match tree.node(index).kind() {
            NodeKind::Function { attributes, .. } => attributes,
            _ => None,
        })
        .expect("attributed function");

    assert_eq!(tree.node(attributes).tag(), Tag::Attributes);
}

#[test]
fn malformed_strings_stay_arguments() {
    for source in [
        fixture!("recovery/progress/decimal"),
        fixture!("recovery/progress/hexadecimal"),
    ] {
        let tree = rejected(source);
        let arguments = fields!(tree, first(&tree, Tag::Call), Call { arguments });
        let values = fields!(tree, arguments, Arguments { values });

        let [value] = tree.list(values) else {
            panic!("expected one argument");
        };

        assert_eq!(tree.node(value.node).tag(), Tag::String);
        assert_eq!(tree.text(value.node), &source[1..]);
    }
}

#[test]
fn statements_after_malformed_literals_are_read() {
    let tree = rejected(fixture!("recovery/progress/number"));
    let values = fields!(tree, first(&tree, Tag::Local), Local { values });
    assert_eq!(tree.node(tree.list(values)[0].node).tag(), Tag::Number);

    let statements = fields!(tree, first(&tree, Tag::Block), Block { statements });
    assert_eq!(statements.len(), 2);

    let tree = rejected(fixture!("recovery/progress/alias"));
    let annotation = fields!(tree, first(&tree, Tag::TypeAlias), TypeAlias { annotation });
    assert_eq!(tree.node(annotation).tag(), Tag::String);
    first(&tree, Tag::Local);

    let tree = rejected(fixture!("recovery/bytes"));

    assert!(
        tree.nodes()
            .filter(|index| tree.node(*index).tag() == Tag::Local)
            .any(|index| tree.text(index) == b"local valid = '\xff'")
    );

    first(&tree, Tag::Return);
}

#[test]
fn members_after_malformed_ones_are_read() {
    let tree = rejected(fixture!("recovery/progress/fields"));

    let fields = tree
        .nodes()
        .filter(|index| tree.node(*index).tag() == Tag::TypeField);

    assert_eq!(fields.count(), 2);

    for source in [
        fixture!("recovery/progress/declaration"),
        fixture!("recovery/progress/class"),
    ] {
        first(&rejected(source), Tag::Class);
    }
}

#[test]
fn absent_closing_punctuation_stays_absent() {
    let group = rejected(fixture!("recovery/punctuation/group"));
    first(&group, Tag::Missing);
    let closing = fields!(group, first(&group, Tag::Group), Group { closing });
    assert!(closing.is_none());

    let table = rejected(fixture!("recovery/punctuation/table"));
    let closing = fields!(table, first(&table, Tag::Table), Table { closing });
    assert!(closing.is_none());

    for tree in [group, table] {
        assert!(tree.diagnostics.iter().any(|diagnostic| {
            diagnostic.span.is_empty() && diagnostic.span.start == tree.source.len()
        }));
    }
}

#[test]
fn failed_statements_are_not_reparsed() {
    let unit = fixture!("recovery/repetition");
    let diagnostics = check(unit).diagnostics.len();

    for count in [2, 4, 8, 16, 64] {
        let source = unit.repeat(count);
        let found = check(&source).diagnostics.len();

        assert!(
            found <= diagnostics * count,
            "{found} diagnostics from {count} repetitions"
        );
    }
}
