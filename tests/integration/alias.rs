use vermis::alias::{Aliases, GroupIndex, relate};
use vermis::flow::trace;
use vermis::semantic::{Semantics, resolve};
use vermis::tree::{Tag, Tree};

use crate::support::{accepted, fixture};

#[test]
fn assigned_tables_share_a_group() {
    let (tree, semantics, aliases) = analyze(fixture!("alias/shared"));
    let group = |name| variable(&tree, &semantics, &aliases, name);
    let shared = group("first");

    assert_eq!(group("second"), shared);
    assert_ne!(group("third"), shared);
    assert_eq!(aliases.bindings(shared).len(), 2);
    assert_eq!(aliases.tables(shared).len(), 2);
    assert!(!aliases.escapes(shared));

    let writes = |group| {
        aliases
            .writes(group)
            .iter()
            .map(|write| tree.text(*write))
            .collect::<Vec<_>>()
    };

    assert_eq!(writes(shared), [b"second.field"]);
    assert_eq!(writes(group("third")), [b"third.field"]);
}

#[test]
fn tables_escape_to_code_outside_their_variables() {
    let (tree, semantics, aliases) = analyze(fixture!("alias/escape"));

    let escapes = ["passed", "stored", "returned", "loaded", "kept"]
        .map(|name| aliases.escapes(variable(&tree, &semantics, &aliases, name)));

    assert_eq!(escapes, [true, true, true, true, false]);
}

#[test]
fn only_escaped_tables_alias_across_groups() {
    let (tree, semantics, aliases) = analyze(fixture!("alias/escape"));

    let may_alias = |first, second| {
        let [first, second] =
            [first, second].map(|name| variable(&tree, &semantics, &aliases, name));

        aliases.may_alias(first, second)
    };

    assert!(may_alias("passed", "loaded"));
    assert!(may_alias("kept", "kept"));
    assert!(!may_alias("passed", "kept"));
    assert!(!may_alias("kept", "passed"));
}

fn analyze(source: &[u8]) -> (Tree<'_>, Semantics, Aliases) {
    let tree = accepted(source);
    let semantics = resolve(&tree);
    let flow = trace(&tree, &semantics);
    let aliases = relate(&tree, &semantics, &flow);

    (tree, semantics, aliases)
}

fn variable(tree: &Tree<'_>, semantics: &Semantics, aliases: &Aliases, name: &str) -> GroupIndex {
    let declaration = tree
        .nodes()
        .find(|index| tree.node(*index).tag() == Tag::Name && tree.text(*index) == name.as_bytes())
        .and_then(|index| semantics.resolve(index))
        .expect("declared variable");

    aliases.variable(declaration).expect("group of a variable")
}
