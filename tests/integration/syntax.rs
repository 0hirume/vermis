//! Trees of valid source, and which source is valid.

use vermis::tree::{NodeKind, Tag};

use crate::support::fixtures::Fixture;
use crate::support::{accepted, check, fields, first, fixture, fixtures, spelling};

#[test]
fn valid_syntax_is_accepted() {
    for Fixture { name, source } in fixtures("accepted") {
        let tree = check(&source);

        assert!(
            tree.diagnostics.is_empty(),
            "{name}: {:?}",
            tree.diagnostics
        );
    }
}

#[test]
fn invalid_syntax_is_rejected() {
    for Fixture { name, source } in fixtures("rejected") {
        assert!(!check(&source).diagnostics.is_empty(), "accepted {name}");
    }
}

#[test]
fn every_kind_is_covered() {
    let sources = fixtures("syntax/kinds");

    let seen: Vec<_> = sources
        .iter()
        .flat_map(|fixture| {
            let tree = check(&fixture.source);

            tree.nodes()
                .map(|index| tree.node(index).tag())
                .collect::<Vec<_>>()
        })
        .collect();

    for tag in Tag::ALL {
        assert!(seen.contains(tag), "no fixture has {tag:?}");
    }
}

#[test]
fn operators_bind_by_precedence() {
    for (source, expected) in [
        (fixture!("syntax/precedence/addition"), ["a", "+", "b * c"]),
        (
            fixture!("syntax/precedence/subtraction"),
            ["a - b", "-", "c"],
        ),
        (
            fixture!("syntax/precedence/exponentiation"),
            ["a", "^", "b ^ c"],
        ),
        (
            fixture!("syntax/precedence/concatenation"),
            ["a", "..", "b .. c"],
        ),
        (
            fixture!("syntax/precedence/disjunction"),
            ["a", "or", "b and c"],
        ),
    ] {
        let tree = accepted(source);

        let (left, operator, right) = fields!(
            tree,
            first(&tree, Tag::Binary),
            Binary {
                left,
                operator,
                right
            }
        );

        let actual = [tree.text(left), spelling(&tree, operator), tree.text(right)];
        assert_eq!(actual, expected.map(str::as_bytes));
    }

    let tree = accepted(fixture!("syntax/precedence/negation"));
    let operand = fields!(tree, first(&tree, Tag::Unary), Unary { operand });
    assert_eq!(tree.node(operand).tag(), Tag::Binary);
}

#[test]
fn list_entries_keep_their_separators() {
    let tree = accepted(fixture!("syntax/lists/return"));
    let values = fields!(tree, first(&tree, Tag::Return), Return { values });

    let entries: Vec<_> = tree
        .list(values)
        .iter()
        .map(|entry| {
            let separator = entry.separator.map(|token| spelling(&tree, token));

            (tree.text(entry.node), separator)
        })
        .collect();

    assert_eq!(
        entries,
        [
            (b"first".as_slice(), Some(b",".as_slice())),
            (b"second".as_slice(), Some(b",".as_slice())),
            (b"third".as_slice(), None),
        ]
    );
}

#[test]
fn conditions_bind_names() {
    for Fixture { name, source } in fixtures("syntax/conditions/bindings") {
        let tree = accepted(&source);

        let bindings: Vec<_> = tree
            .nodes()
            .filter_map(|index| {
                let (is_constant, bindings, values) = match tree.node(index).kind() {
                    NodeKind::Local {
                        bindings, values, ..
                    } => (false, bindings, values),

                    NodeKind::Constant {
                        bindings, values, ..
                    } => (true, bindings, values),

                    _ => return None,
                };

                let ([binding], [value]) = (tree.list(bindings), tree.list(values)) else {
                    panic!("expected one binding and value in {name}");
                };

                Some((is_constant, tree.text(binding.node), tree.text(value.node)))
            })
            .collect();

        assert_eq!(
            bindings,
            [
                (false, b"first: number".as_slice(), b"value".as_slice()),
                (true, b"second".as_slice(), b"other".as_slice())
            ],
            "{name}"
        );
    }

    for Fixture { name, source } in fixtures("syntax/conditions/context") {
        let tree = accepted(&source);
        let mut tags = tree.nodes().map(|index| tree.node(index).tag());

        assert!(tags.all(|tag| tag != Tag::Constant), "{name}");
    }
}

#[test]
fn attributes_belong_to_the_whole_declaration() {
    for (attributes, export, constant) in [
        (
            "@native",
            fixture!("syntax/attributes/export/native"),
            fixture!("syntax/attributes/constant/native"),
        ),
        (
            "@[native, deprecated({reason = 'old'})]",
            fixture!("syntax/attributes/export/group"),
            fixture!("syntax/attributes/constant/group"),
        ),
        (
            "@[deprecated {reason = 'old'}]",
            fixture!("syntax/attributes/export/table"),
            fixture!("syntax/attributes/constant/table"),
        ),
        (
            "@[native 'message']",
            fixture!("syntax/attributes/export/string"),
            fixture!("syntax/attributes/constant/string"),
        ),
        (
            "@[native [[message]]]",
            fixture!("syntax/attributes/export/long"),
            fixture!("syntax/attributes/constant/long"),
        ),
    ] {
        let tree = accepted(export);
        let node = first(&tree, Tag::Export);

        let (found, declaration) = fields!(
            tree,
            node,
            Export {
                attributes,
                declaration
            }
        );

        assert_eq!(tree.text(node), export);
        assert_eq!(declaration, first(&tree, Tag::Function));

        let found = found.expect("export attributes");
        assert_eq!(tree.text(found), attributes.as_bytes());

        let tree = accepted(constant);
        let node = first(&tree, Tag::Function);
        let (found, prefix) = fields!(tree, node, Function { attributes, prefix });
        assert_eq!(tree.text(node), constant);

        for tag in [Tag::Generics, Tag::Parameters, Tag::Returns, Tag::Block] {
            assert!(
                tree.node(node)
                    .children()
                    .any(|child| tree.node(child).tag() == tag)
            );
        }

        assert_eq!(spelling(&tree, prefix.expect("function prefix")), b"const");

        let found = found.expect("function attributes");
        assert_eq!(tree.text(found), attributes.as_bytes());
    }
}

#[test]
fn functions_keep_every_part() {
    let tree = accepted(fixture!("syntax/statements"));
    let export = first(&tree, Tag::Export);

    let (attributes, declaration) = fields!(
        tree,
        export,
        Export {
            attributes,
            declaration
        }
    );

    assert_eq!(tree.text(attributes.expect("attributes")), b"@native");

    let (name, generics, parameters, returns, body) = fields!(
        tree,
        declaration,
        Function {
            name,
            generics,
            parameters,
            returns,
            body
        }
    );

    assert_eq!(tree.text(name.expect("name")), b"identity");
    assert_eq!(tree.text(generics.expect("generics")), b"<T>");
    assert_eq!(tree.text(parameters), b"(value: T)");

    let annotation = fields!(tree, returns.expect("returns"), Returns { annotation });
    assert_eq!(tree.text(annotation), b"T");

    let statements = fields!(tree, body.expect("body"), Block { statements });
    assert_eq!(statements.len(), 3);
}

#[test]
fn exported_functions_have_plain_names() {
    for Fixture { name: file, source } in fixtures("syntax/exports") {
        let tree = accepted(&source);
        let declaration = fields!(tree, first(&tree, Tag::Export), Export { declaration });
        let name = fields!(tree, declaration, Function { name }).expect("function name");

        assert_eq!(tree.node(name).tag(), Tag::Name, "{file}");
        assert_eq!(tree.text(name), b"identity", "{file}");
    }
}

#[test]
fn assignments_keep_targets_and_values() {
    let tree = accepted(fixture!("syntax/statements"));
    let (bindings, values) = fields!(tree, first(&tree, Tag::Local), Local { bindings, values });

    let ([binding], [value]) = (tree.list(bindings), tree.list(values)) else {
        panic!("expected one binding and value");
    };

    let (name, annotation) = fields!(tree, binding.node, Binding { name, annotation });
    assert_eq!(tree.text(name), b"copy");
    assert!(annotation.is_none());

    let (left, operator, right) = fields!(
        tree,
        value.node,
        Binary {
            left,
            operator,
            right
        }
    );

    assert_eq!(tree.text(left), b"value");
    assert_eq!(spelling(&tree, operator), b"+");
    assert_eq!(tree.text(right), b"1");

    let (target, operator, value) = fields!(
        tree,
        first(&tree, Tag::CompoundAssignment),
        CompoundAssignment {
            target,
            operator,
            value
        }
    );

    assert_eq!(tree.text(target), b"copy");
    assert_eq!(spelling(&tree, operator), b"+=");
    assert_eq!(tree.text(value), b"2");
}

#[test]
fn superclasses_are_references() {
    for (directory, tag, expected) in [
        ("syntax/classes/name", Tag::Name, "Parent"),
        ("syntax/classes/field", Tag::Field, "classes.Parent"),
        ("syntax/classes/string", Tag::Index, "classes['Parent']"),
        ("syntax/classes/call", Tag::Index, "classes[select(name)]"),
    ] {
        for Fixture { name, source } in fixtures(directory) {
            let tree = accepted(&source);
            let superclass = fields!(tree, first(&tree, Tag::Extends), Extends { superclass });

            assert_eq!(tree.node(superclass).tag(), tag, "{name}");
            assert_eq!(tree.text(superclass), expected.as_bytes(), "{name}");
        }
    }
}

#[test]
fn methods_keep_their_attributes() {
    for (expected, source) in [
        ("@checked", fixture!("syntax/classes/attributes/single")),
        (
            "@[checked, deprecated({reason = 'old'})]",
            fixture!("syntax/classes/attributes/group"),
        ),
    ] {
        let tree = accepted(source);
        let method = first(&tree, Tag::Function);
        let (attributes, name) = fields!(tree, method, Function { attributes, name });
        let attributes = attributes.expect("method attributes");

        assert_eq!(tree.text(attributes), expected.as_bytes());
        assert_eq!(tree.text(name.expect("method name")), b"get");
    }
}

#[test]
fn table_types_keep_access_modifiers() {
    for (expected, array, sources) in [
        (
            "read",
            fixture!("syntax/access/read/array"),
            [
                (Tag::TypeField, fixture!("syntax/access/read/name")),
                (Tag::TypeField, fixture!("syntax/access/read/external")),
                (Tag::TypeField, fixture!("syntax/access/read/string")),
                (Tag::TypeIndexer, fixture!("syntax/access/read/indexer")),
            ],
        ),
        (
            "write",
            fixture!("syntax/access/write/array"),
            [
                (Tag::TypeField, fixture!("syntax/access/write/name")),
                (Tag::TypeField, fixture!("syntax/access/write/external")),
                (Tag::TypeField, fixture!("syntax/access/write/string")),
                (Tag::TypeIndexer, fixture!("syntax/access/write/indexer")),
            ],
        ),
    ] {
        let tree = accepted(array);
        let table = first(&tree, Tag::TypeTable);
        let (access, element) = fields!(tree, table, TypeTable { access, element });

        assert_eq!(
            spelling(&tree, access.expect("array access")),
            expected.as_bytes()
        );

        assert_eq!(tree.text(element.expect("array element")), b"number");

        for (tag, source) in sources {
            let tree = accepted(source);

            let (NodeKind::TypeField { access, .. } | NodeKind::TypeIndexer { access, .. }) =
                tree.node(first(&tree, tag)).kind()
            else {
                unreachable!("only fields and indexers are listed");
            };

            assert_eq!(
                spelling(&tree, access.expect("field access")),
                expected.as_bytes()
            );
        }
    }
}

#[test]
fn empty_type_arguments_are_kept() {
    for Fixture { name, source } in fixtures("syntax/arguments/empty") {
        let tree = accepted(&source);
        let node = first(&tree, Tag::TypeArguments);
        let arguments = fields!(tree, node, TypeArguments { arguments });

        assert!(arguments.is_empty(), "{name}");
        assert_eq!(tree.text(node), b"<>", "{name}");
    }
}

#[test]
fn types_nest_by_kind() {
    let tree = accepted(fixture!("syntax/nested/structure"));

    for tag in [
        Tag::TypeAlias,
        Tag::Generics,
        Tag::TypeTable,
        Tag::TypeField,
        Tag::TypeOptional,
        Tag::TypeFunction,
        Tag::TypePack,
    ] {
        first(&tree, tag);
    }

    let tree = accepted(fixture!("syntax/nested/instantiation"));
    let callee = fields!(tree, first(&tree, Tag::Call), Call { callee });
    assert_eq!(tree.node(callee).tag(), Tag::Instantiate);
}

#[test]
fn table_types_keep_their_fields() {
    let tree = accepted(fixture!("syntax/types"));

    let (name, generics, annotation) = fields!(
        tree,
        first(&tree, Tag::TypeAlias),
        TypeAlias {
            name,
            generics,
            annotation
        }
    );

    assert_eq!(tree.text(name), b"Result");
    let parameters = fields!(tree, generics.expect("generics"), Generics { parameters });
    assert_eq!(parameters.len(), 2);

    let (access, element, fields) = fields!(
        tree,
        annotation,
        TypeTable {
            access,
            element,
            fields
        }
    );

    assert!(access.is_none() && element.is_none());

    let [value, callback] = tree.list(fields) else {
        panic!("expected two fields");
    };

    let (access, key, annotation) = fields!(
        tree,
        value.node,
        TypeField {
            access,
            key,
            annotation
        }
    );

    assert_eq!(spelling(&tree, access.expect("field access")), b"read");
    assert_eq!(tree.text(key), b"value");
    let annotation = fields!(tree, annotation, TypeOptional { annotation });
    assert_eq!(tree.text(annotation), b"T");

    let annotation = fields!(tree, callback.node, TypeField { annotation });

    let (parameters, returns) = fields!(
        tree,
        annotation,
        TypeFunction {
            parameters,
            returns
        }
    );

    assert_eq!(tree.text(parameters), b"(T)");
    assert_eq!(tree.text(returns), b"(T, Values...)");
}

#[test]
fn method_calls_keep_type_arguments() {
    let tree = accepted(fixture!("syntax/types"));

    let (receiver, method, instantiation, arguments) = fields!(
        tree,
        first(&tree, Tag::MethodCall),
        MethodCall {
            receiver,
            method,
            instantiation,
            arguments
        }
    );

    assert_eq!(tree.text(receiver), b"object");
    assert_eq!(tree.text(method), b"method");
    assert_eq!(tree.text(arguments), b"(1)");

    let instantiation = instantiation.expect("type arguments");
    let arguments = fields!(tree, instantiation, InstantiationArguments { arguments });
    let arguments = fields!(tree, arguments, TypeArguments { arguments });
    let argument = tree.list(arguments)[0].node;

    let (namespace, name, arguments) = fields!(
        tree,
        argument,
        TypeName {
            namespace,
            name,
            arguments
        }
    );

    assert_eq!(tree.text(namespace.expect("namespace")), b"namespace");
    assert_eq!(tree.text(name), b"Result");

    let nested = arguments.expect("nested type arguments");
    assert!(fields!(tree, nested, TypeArguments { arguments }).is_empty());
}
