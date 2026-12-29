use std::collections::HashMap;

use vermis::parse;
use vermis::semantic::{Access, BindingIndex, BindingKind, Mutability, Semantics, resolve};
use vermis::tree::{NodeIndex, Tag, Tree};

use crate::support::oracle::{Lines, RECORDS};
use crate::support::{accepted, fields, first, fixture};

#[test]
fn names_match_luau() {
    let mut count = 0;

    for record in RECORDS.iter().filter(|record| record.is_accepted) {
        let tree = parse(&record.source);

        if !tree.diagnostics.is_empty() {
            continue;
        }

        let semantics = resolve(&tree);
        let lines = Lines::new(&record.source);

        let names: HashMap<_, _> = tree
            .nodes()
            .filter(|index| tree.node(*index).tag() == Tag::Name)
            .map(|index| (tree.node(index).span().start, index))
            .collect();

        for (kind, (start, _)) in &record.nodes {
            let is_global = match kind.as_str() {
                "AstExprGlobal" => true,
                "AstExprLocal" => false,
                _ => continue,
            };

            let Some(name) = names.get(&lines.offset(*start)) else {
                continue;
            };

            let binding = binding(&semantics, *name);
            let kind = semantics.binding(binding).kind;

            assert_eq!(
                matches!(kind, BindingKind::Global | BindingKind::TypeFunction),
                is_global,
                "{}: {start:?} is {kind:?}",
                record.name
            );

            count += 1;
        }
    }

    assert!(count > 0, "no names in the reference");
}

#[test]
fn names_refer_to_the_innermost_earlier_declaration() {
    let tree = accepted(fixture!("semantic/shadowing"));
    let semantics = resolve(&tree);
    let names = names(&tree, "value");

    let [first, global, second, inner, last, returned] = names[..] else {
        panic!("{names:?}");
    };

    let binding = |name| binding(&semantics, name);

    assert_eq!(semantics.binding(binding(global)).kind, BindingKind::Global);

    assert_eq!(binding(inner), binding(first));
    assert_eq!(binding(returned), binding(second));

    let shadows = |name| semantics.binding(binding(name)).shadows;
    assert_eq!(shadows(first), None);
    assert_eq!(shadows(second), Some(binding(first)));
    assert_eq!(shadows(last), Some(binding(second)));
}

#[test]
fn repeat_conditions_see_the_locals_of_the_body() {
    let tree = accepted(fixture!("semantic/repeat"));
    let semantics = resolve(&tree);
    let names = names(&tree, "done");
    let kinds: Vec<_> = names.iter().map(|name| kind(&semantics, *name)).collect();

    assert_eq!(
        kinds,
        [
            BindingKind::Variable,
            BindingKind::Variable,
            BindingKind::Global
        ]
    );
}

#[test]
fn only_function_statements_see_their_own_name() {
    let tree = accepted(fixture!("semantic/recursion"));
    let semantics = resolve(&tree);

    let kinds = |text| {
        names(&tree, text)
            .into_iter()
            .map(|name| kind(&semantics, name))
            .collect::<Vec<_>>()
    };

    assert_eq!(kinds("first"), [BindingKind::Function; 2]);

    assert_eq!(
        kinds("second"),
        [BindingKind::Variable, BindingKind::Global]
    );
}

#[test]
fn captures_include_those_of_nested_functions() {
    let tree = accepted(fixture!("semantic/captures"));
    let semantics = resolve(&tree);

    let [used, changed, own] =
        ["used", "changed", "own"].map(|text| binding(&semantics, names(&tree, text)[0]));

    let functions: Vec<_> = semantics.functions().collect();

    let [module, outer, inner] = functions[..] else {
        panic!("{functions:?}");
    };

    assert_eq!(semantics.captures(module), []);
    assert_eq!(semantics.captures(outer), [used, changed]);
    assert_eq!(semantics.captures(inner), [used, changed]);
    assert_eq!(semantics.captors(own), []);
    assert_eq!(semantics.owner(used), module);

    let mutability = |index| semantics.binding(index).mutability;
    assert_eq!(mutability(used), Mutability::Fixed);
    assert_eq!(mutability(changed), Mutability::Shared);
    assert_eq!(mutability(own), Mutability::Reassigned);
}

#[test]
fn references_tell_reassignment_from_mutation() {
    let tree = accepted(fixture!("semantic/access"));
    let semantics = resolve(&tree);
    let value = binding(&semantics, names(&tree, "value")[0]);

    let accesses: Vec<_> = semantics
        .references(value)
        .iter()
        .map(|reference| reference.access)
        .collect();

    assert_eq!(
        accesses,
        [
            Access::Mutate,
            Access::Read,
            Access::Mutate,
            Access::Write,
            Access::Update,
            Access::Inspect
        ]
    );
}

#[test]
fn methods_declare_their_receiver() {
    let tree = accepted(fixture!("semantic/receiver"));
    let semantics = resolve(&tree);
    let receiver = binding(&semantics, names(&tree, "self")[0]);

    assert_eq!(semantics.binding(receiver).kind, BindingKind::Receiver);

    assert_eq!(
        semantics.resolve(first(&tree, Tag::Function)),
        Some(receiver)
    );
}

#[test]
fn types_and_values_have_separate_names() {
    let tree = accepted(fixture!("semantic/types"));
    let semantics = resolve(&tree);
    let names = names(&tree, "Alias");
    let kinds: Vec<_> = names.iter().map(|name| kind(&semantics, *name)).collect();

    assert_eq!(
        kinds,
        [
            BindingKind::Alias,
            BindingKind::Alias,
            BindingKind::Variable,
            BindingKind::Alias,
            BindingKind::Global,
            BindingKind::Generic,
            BindingKind::Generic
        ]
    );

    let alias = first(&tree, Tag::TypeAlias);
    let name = fields!(tree, alias, TypeAlias { name });
    let declaration = semantics.binding(binding(&semantics, name)).declaration;
    assert_eq!(declaration, Some(alias));
}

#[test]
fn classes_are_types_throughout_their_block() {
    let tree = accepted(fixture!("semantic/class"));
    let semantics = resolve(&tree);

    let [annotation, callee, name] = names(&tree, "Point")[..] else {
        panic!("three uses of the name");
    };

    let instance = semantics.binding(binding(&semantics, annotation));
    assert_eq!(instance.kind, BindingKind::Instance);
    assert_eq!(instance.declaration, Some(first(&tree, Tag::Class)));
    assert_eq!(kind(&semantics, callee), BindingKind::Global);
    assert_eq!(binding(&semantics, callee), binding(&semantics, name));
}

fn names(tree: &Tree<'_>, text: &str) -> Vec<NodeIndex> {
    tree.nodes()
        .filter(|index| {
            tree.node(*index).tag() == Tag::Name && tree.text(*index) == text.as_bytes()
        })
        .collect()
}

fn binding(semantics: &Semantics, name: NodeIndex) -> BindingIndex {
    semantics.resolve(name).expect("resolved name")
}

fn kind(semantics: &Semantics, name: NodeIndex) -> BindingKind {
    semantics.binding(binding(semantics, name)).kind
}
