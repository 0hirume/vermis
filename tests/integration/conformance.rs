//! Upstream Luau conformance tests.

use std::fs;
use std::path::Path;

use vermis::emitter::{Emitter, LineEnding, Output};
use vermis::token::Span;
use vermis::tree::{NodeKind, Tree};

use crate::support::{Lexeme, check, lexemes};

#[test]
fn upstream_programs() {
    let directory = Path::new("vendor/oracle/reference/sources/conformance");

    let mut files: Vec<_> = fs::read_dir(directory)
        .expect("pinned Luau corpus is required")
        .map(|entry| entry.expect("corpus entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "luau" || extension == "lua")
        })
        .collect();

    files.sort();
    assert!(!files.is_empty(), "upstream corpus is empty");

    let mut failures = Vec::new();

    for path in files {
        let source = fs::read(&path).expect("read corpus program");
        let tree = check(&source);

        if !tree.diagnostics.is_empty() {
            failures.push(format!("{}: {:?}", path.display(), tree.diagnostics));
        }

        let mut emitter = Emitter::new(&tree, LineEnding::LineFeed);

        for lexeme in lexemes(&source, &tree.tokens, &tree.comments) {
            match lexeme {
                Lexeme::Token(token) => emitter.token(token),
                Lexeme::Whitespace(bytes) => emitter.whitespace(bytes),
            }
        }

        let Output { text: output, .. } = emitter.finish();
        assert_eq!(output.as_ref(), source, "{}", path.display());

        let reparsed = check(&output);
        assert_eq!(reparsed.tokens, tree.tokens, "{}", path.display());
        assert_eq!(reparsed.comments, tree.comments, "{}", path.display());
        assert_eq!(syntax(&reparsed), syntax(&tree), "{}", path.display());
        assert_eq!(reparsed.diagnostics, tree.diagnostics, "{}", path.display());
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn syntax(tree: &Tree<'_>) -> Vec<(NodeKind, Span)> {
    tree.nodes()
        .map(|index| tree.node(index))
        .map(|node| (node.kind(), node.span()))
        .collect()
}
