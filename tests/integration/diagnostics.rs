//! Diagnostic ordering and source range tests.

use vermis::token::Span;
use vermis::tree::Diagnostic;

use crate::support::fixtures::Fixture;
use crate::support::{accepted, check, fixture, fixtures, messages, rejected};

#[test]
fn diagnostics_preserve_emission_order() {
    let tree = check(fixture!("diagnostics/emission"));

    assert_eq!(
        tree.diagnostics,
        [
            Diagnostic {
                span: Span { start: 6, end: 7 },
                message: "expected closing expression"
            },
            Diagnostic {
                span: Span { start: 0, end: 5 },
                message: "invalid assignment target"
            },
            Diagnostic {
                span: Span { start: 7, end: 7 },
                message: "expected expression"
            },
        ]
    );
}

#[test]
fn nested_diagnostics_keep_source_order() {
    for (source, expected) in [
        (
            fixture!("diagnostics/order/later"),
            [
                "statement follows a block-ending statement",
                "malformed number",
            ]
            .as_slice(),
        ),
        (
            fixture!("diagnostics/order/return"),
            [
                "malformed number",
                "statement follows a block-ending statement",
                "malformed number",
            ]
            .as_slice(),
        ),
        (
            fixture!("diagnostics/order/middle"),
            [
                "statement follows a block-ending statement",
                "malformed number",
                "malformed number",
            ]
            .as_slice(),
        ),
    ] {
        assert_eq!(messages(&check(source)), expected);
    }
}

#[test]
fn diagnostic_spans_track_source_offsets() {
    let original = check(fixture!("diagnostics/offsets/original"));

    let shifted = check(fixture!("diagnostics/offsets/shifted"));

    assert_eq!(
        messages(&original),
        ["malformed number", "malformed string escape"]
    );

    assert_eq!(shifted.diagnostics.len(), original.diagnostics.len());

    for (before, after) in original.diagnostics.iter().zip(&shifted.diagnostics) {
        assert_eq!(before.message, after.message);
        assert_eq!(after.span.start, before.span.start + 5);
        assert_eq!(after.span.end, before.span.end + 5);
    }

    assert_eq!(
        shifted.diagnostics,
        [
            Diagnostic {
                span: Span { start: 36, end: 38 },
                message: "malformed number"
            },
            Diagnostic {
                span: Span { start: 55, end: 61 },
                message: "malformed string escape"
            },
        ]
    );
}

#[test]
fn incomplete_syntax_has_zero_width_diagnostics() {
    let tree = rejected(fixture!("diagnostics/incomplete"));

    assert!(
        tree.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.span.is_empty())
    );

    accepted(fixture!("diagnostics/completed"));
}

#[test]
fn identical_messages_at_distinct_anchors_remain_independent() {
    let original = check(fixture!("diagnostics/anchors/original"));

    assert_eq!(
        messages(&original),
        ["malformed number", "malformed number"]
    );

    let records = &original.diagnostics;

    assert_eq!(
        records[0].span.bytes(original.source).len(),
        records[1].span.bytes(original.source).len()
    );

    assert_ne!(records[0].span.start, records[1].span.start);

    let repaired = check(fixture!("diagnostics/anchors/repaired"));

    assert_eq!(messages(&repaired), ["malformed number"]);
    assert_eq!(repaired.diagnostics[0].span, records[1].span);

    accepted(fixture!("diagnostics/anchors/completed"));
}

#[test]
fn scope_diagnostics_follow_name_resolution() {
    for (source, expected) in [
        (
            fixture!("diagnostics/scope/constant"),
            [
                "constants cannot be reassigned",
                "constants cannot be reassigned",
            ]
            .as_slice(),
        ),
        (
            fixture!("diagnostics/scope/type"),
            [
                "type functions cannot reference outer locals",
                "type functions cannot reference outer locals",
            ]
            .as_slice(),
        ),
        (
            fixture!("diagnostics/scope/export"),
            [
                "duplicate export",
                "only top-level statements can be exported",
                "exports cannot be combined with a module return",
            ]
            .as_slice(),
        ),
    ] {
        assert_eq!(messages(&check(source)), expected);
    }
}

#[test]
fn excess_initializers_are_reported_once() {
    for Fixture { name, source } in fixtures("diagnostics/initializers") {
        assert_eq!(
            messages(&check(&source)),
            ["too many constant initializers"],
            "{name}"
        );
    }
}

#[test]
fn missing_variadic_parameters_are_reported_at_their_use() {
    for Fixture { name, source } in fixtures("rejected/variadic") {
        let tree = check(&source);

        assert_eq!(
            messages(&tree),
            ["function has no variadic parameter"],
            "{name}"
        );

        assert_eq!(tree.diagnostics[0].span.bytes(&source), b"...", "{name}");
    }
}
