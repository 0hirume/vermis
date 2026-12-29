use std::borrow::Cow;

use vermis::draft::Draft;
use vermis::parse;
use vermis::semantic::resolve;
use vermis::token::{Keyword, Symbol};
use vermis::tree::{NodeIndex, NodeKind, Tag, Tree};

use crate::support::oracle::RECORDS;
use crate::support::{accepted, fields, first, fixture};

#[test]
fn untouched_source_is_borrowed() {
    let tree = accepted(fixture!("emitter/program"));
    let output = Draft::new(&tree).emit();

    assert!(matches!(output.text, Cow::Borrowed(_)));
    assert_eq!(output.map.segments().len(), 1);
}

#[test]
fn rewriting_programs_keeps_their_meaning() {
    for record in RECORDS.iter().filter(|record| record.is_accepted) {
        let tree = parse(&record.source);

        if !tree.diagnostics.is_empty() {
            continue;
        }

        let mut walked = Draft::new(&tree);
        let mut ungrouped = Draft::new(&tree);

        for index in tree.nodes() {
            walked.replace(index, index);

            if let NodeKind::Group { expression, .. } = tree.node(index).kind() {
                ungrouped.replace(index, expression);
            }
        }

        assert_eq!(
            walked.emit().text.escape_ascii().to_string(),
            record.source.escape_ascii().to_string(),
            "{}",
            record.name
        );

        let output = ungrouped.emit();
        let reparsed = accepted(&output.text);
        assert_eq!(structure(&reparsed), structure(&tree), "{}", record.name);
    }
}

#[test]
fn inserted_statements_take_the_surrounding_layout() {
    macro_rules! check {
        ($($name:literal => $expected:literal),+ $(,)?) => {
            $(check_edit(
                fixture!($name),
                fixture!($expected),
                |draft, tree| {
                    let block = tree
                        .nodes()
                        .find(|index| tree.node(*index).tag() == Tag::Block)
                        .expect("innermost block");

                    let statements = fields!(tree, block, Block { statements });
                    let statements = tree.list(statements);
                    let callee = draft.name("new");
                    let call = draft.call(callee, &[]);
                    let statement = draft.call_statement(call);
                    draft.insert_before(statements[0].node, statement);
                    draft.insert_after(statements[statements.len() - 1].node, statement);
                },
            );)+
        };
    }

    check!(
        "draft/insertion/statement/source" => "draft/insertion/statement/expected",
        "draft/insertion/nested/source" => "draft/insertion/nested/expected",
        "draft/insertion/inline/source" => "draft/insertion/inline/expected",
    );
}

#[test]
fn removed_entries_take_their_separators_and_comments() {
    macro_rules! check {
        ($($name:literal, $tag:ident $text:literal => $expected:literal),+ $(,)?) => {
            $(check_edit(
                fixture!($name),
                fixture!($expected),
                |draft, tree| draft.remove(find(tree, Tag::$tag, $text)),
            );)+
        };
    }

    check!(
        "draft/removal/statement/source", CallStatement "second()"
            => "draft/removal/statement/expected",
        "draft/removal/first/source", CallStatement "second()" => "draft/removal/first/expected",
        "draft/removal/arguments/source", Name "second" => "draft/removal/arguments/expected",
        "draft/removal/last/source", Name "second" => "draft/removal/last/expected",
        "draft/removal/comment/source", Name "first" => "draft/removal/comment/expected",
        "draft/removal/table/source", TableField "second" => "draft/removal/table/expected",
        "draft/removal/branch/source", Branch "if first then\n    call()"
            => "draft/removal/branch/expected",
    );
}

#[test]
fn removed_entries_can_be_inserted_elsewhere() {
    check_edit(
        fixture!("draft/move/statement/source"),
        fixture!("draft/move/statement/expected"),
        |draft, tree| {
            let moved = find(tree, Tag::CallStatement, "second()");
            draft.remove(moved);
            draft.insert_after(find(tree, Tag::CallStatement, "third()"), moved);
        },
    );

    check_edit(
        fixture!("draft/move/field/source"),
        fixture!("draft/move/field/expected"),
        |draft, tree| {
            let moved = find(tree, Tag::TableField, "first = 1");
            draft.insert_after(find(tree, Tag::TableField, "second = 2"), moved);
            draft.remove(moved);
        },
    );
}

#[test]
fn nodes_that_replace_each_other_trade_places() {
    check_edit(
        fixture!("draft/move/swap/source"),
        fixture!("draft/move/swap/expected"),
        |draft, tree| {
            let first = find(tree, Tag::Name, "first");
            let sum = find(tree, Tag::Binary, "second + third");
            draft.replace(first, sum);
            draft.replace(sum, first);
        },
    );
}

#[test]
fn replaced_arguments_get_parentheses() {
    let tree = accepted(fixture!("draft/argument"));
    let mut draft = Draft::new(&tree);
    let name = draft.name("value");
    draft.replace(first(&tree, Tag::String), name);

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        "call(value) -- why\\n"
    );
}

#[test]
fn changed_code_can_be_analyzed_and_traced_back() {
    let source = fixture!("draft/move/swap/source");
    let tree = accepted(source);
    let mut draft = Draft::new(&tree);
    let sum = find(&tree, Tag::Binary, "second + third");
    draft.replace(find(&tree, Tag::Name, "first"), sum);
    let output = draft.emit();
    let changed = accepted(&output.text);
    let semantics = resolve(&changed);
    let second = find(&changed, Tag::Name, "second");
    let binding = semantics.resolve(second).expect("resolved name");
    assert_eq!(semantics.references(binding).len(), 2);

    let origin = output.map.source(changed.node(second).span().start);
    let original = find(&tree, Tag::Name, "second");
    assert_eq!(origin, Some(tree.node(original).span().start));
}

#[test]
fn operands_are_grouped_by_precedence() {
    let tree = accepted(fixture!("draft/operands"));

    let rewrite = |build: &dyn Fn(&mut Draft<'_, '_>, NodeIndex) -> NodeIndex| {
        let mut draft = Draft::new(&tree);
        let operand = find(&tree, Tag::Name, "first");
        let replacement = build(&mut draft, operand);
        draft.replace(operand, replacement);

        String::from_utf8(draft.emit().text.into_owned()).expect("UTF-8 output")
    };

    let binary = |operator: Symbol| {
        rewrite(&|draft, operand| {
            let one = draft.number(1.0);

            draft.binary(operand, operator, one)
        })
    };

    assert_eq!(binary(Symbol::Add), "return (first + 1) * second\n");
    assert_eq!(binary(Symbol::Divide), "return first / 1 * second\n");

    let conditional = rewrite(&|draft, operand| {
        let keyword = draft.keyword(Keyword::If);
        let then = Some(draft.keyword(Keyword::Then));
        let else_keyword = Some(draft.keyword(Keyword::Else));
        let one = draft.number(1.0);

        let conditional = draft.node(NodeKind::Conditional {
            keyword,
            condition: operand,
            then,
            truthy: one,
            else_keyword,
            falsy: one,
        });

        let opening = draft.number(2.0);

        draft.binary(opening, Symbol::Power, conditional)
    });

    assert_eq!(
        conditional,
        "return 2 ^ (if first then 1 else 1) * second\n"
    );
}

#[test]
fn statements_do_not_run_into_each_other() {
    let tree = accepted(fixture!("draft/callee"));
    let mut draft = Draft::new(&tree);
    let callee = find(&tree, Tag::Name, "call");
    let fallback = draft.name("other");
    let either = draft.binary(callee, Keyword::Or, fallback);
    draft.replace(callee, either);

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        "local value = first\\n;(call or other)()\\n"
    );

    let tree = accepted(fixture!("draft/parenthesis"));
    let mut draft = Draft::new(&tree);
    let [value, one, two] = [draft.name("value"), draft.number(1.0), draft.number(2.0)];
    let sum = draft.binary(one, Symbol::Add, two);
    let product = draft.binary(two, Symbol::Multiply, sum);
    let local = draft.local(&[value], &[product]);
    draft.insert_before(first(&tree, Tag::CallStatement), local);
    let output = draft.emit();
    accepted(&output.text);

    assert_eq!(
        output.text.escape_ascii().to_string(),
        "local value = 2 * (1 + 2);\\n(call)()\\n"
    );
}

#[test]
fn conditionals_keep_an_else() {
    let tree = accepted(fixture!("draft/conditional"));

    let nested = tree
        .nodes()
        .find(|index| tree.node(*index).tag() == Tag::Conditional)
        .expect("nested conditional");

    let mut draft = Draft::new(&tree);
    let nil = draft.nil();
    draft.replace(nested, nil);

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        "return if first then second else nil\\n"
    );

    let mut draft = Draft::new(&tree);
    draft.replace(first(&tree, Tag::Conditional), nested);

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        "return if third then fourth else fifth\\n"
    );
}

#[test]
fn new_blocks_are_indented() {
    let tree = accepted(fixture!("draft/block"));
    let body = fields!(tree, first(&tree, Tag::Function), Function { body });
    let mut draft = Draft::new(&tree);
    let name = draft.name("value");
    let one = draft.number(1.0);
    let local = draft.local(&[name], &[one]);
    let result = draft.return_statement(&[name]);
    let inner = draft.block(&[result]);
    let function = draft.function(&[name], inner);
    let outer = draft.return_statement(&[function]);
    let block = draft.block(&[local, outer]);
    draft.replace(body.expect("body"), block);

    let expected = "local function empty()\n\tlocal value = 1\n\treturn function(value)\n\t\t\
                    return value\n\tend\nend\n";

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        expected.escape_default().to_string()
    );
}

#[test]
fn literals_are_spelled_to_keep_their_value() {
    let tree = accepted(fixture!("draft/literal"));
    let name = find(&tree, Tag::Name, "value");

    let check = |build: &dyn Fn(&mut Draft<'_, '_>) -> NodeIndex, expected: &str| {
        let mut draft = Draft::new(&tree);
        let literal = build(&mut draft);
        draft.replace(name, literal);
        let text = draft.emit().text.into_owned();
        assert_eq!(text, format!("return {expected}\n").into_bytes());
        accepted(&text);
    };

    check(&|draft| draft.number(0.1), "0.1");
    check(&|draft| draft.number(-3.0), "-3");
    check(&|draft| draft.number(-0.0), "-0");
    check(&|draft| draft.number(1e300), "1e300");
    check(&|draft| draft.number(f64::INFINITY), "1e999");
    check(&|draft| draft.number(f64::NAN), "0 / 0");

    check(
        &|draft| draft.string(b"\"\\\n\0\xff1"),
        r#""\"\\\n\x00\xff1""#,
    );
}

#[test]
fn maps_lead_both_ways() {
    let source = fixture!("draft/map");
    let tree = accepted(source);
    let mut draft = Draft::new(&tree);
    let name = find(&tree, Tag::Name, "second");
    let callee = draft.name("wrap");
    let call = draft.call(callee, &[name]);
    draft.replace(name, call);
    let output = draft.emit();

    assert_eq!(
        output.text.as_ref(),
        b"local first = wrap(second)\nreturn first\n"
    );

    let position = |text: &[u8], part: &[u8]| {
        text.windows(part.len())
            .position(|window| window == part)
            .expect("part of the text")
    };

    let original = position(source, b"second");
    let wrapper = position(&output.text, b"wrap");
    let copy = position(&output.text, b"second");
    let last = position(&output.text, b"return");

    assert_eq!(output.map.source(wrapper + 2), Some(original));
    assert_eq!(output.map.source(copy + 2), Some(original + 2));

    assert_eq!(output.map.source(last), Some(position(source, b"return")));

    let outputs: Vec<_> = output.map.outputs(original + 2).collect();
    assert!(outputs.contains(&(copy + 2)), "{outputs:?}");
    assert!(outputs.contains(&wrapper), "{outputs:?}");
}

fn check_edit(source: &[u8], expected: &[u8], edit: impl Fn(&mut Draft<'_, '_>, &Tree<'_>)) {
    let tree = accepted(source);
    let mut draft = Draft::new(&tree);
    edit(&mut draft, &tree);

    assert_eq!(
        draft.emit().text.escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );
}

fn find(tree: &Tree<'_>, tag: Tag, text: &str) -> NodeIndex {
    tree.nodes()
        .rfind(|index| tree.node(*index).tag() == tag && tree.text(*index) == text.as_bytes())
        .expect("node with the text")
}

fn structure(tree: &Tree<'_>) -> Vec<Tag> {
    tree.nodes()
        .map(|index| tree.node(index).tag())
        .filter(|tag| *tag != Tag::Group)
        .collect()
}
