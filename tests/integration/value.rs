use vermis::flow::trace;
use vermis::semantic::resolve;
use vermis::tree::{NodeIndex, Tag, Tree};
use vermis::value::{Origin, Value, Values, evaluate};

use crate::support::{accepted, first, fixture};

#[test]
fn literals_have_their_value() {
    let (tree, values) = analyze(fixture!("value/literals"));
    let returned = returned(&tree);

    assert_eq!(
        known(&tree, &values),
        [
            Value::Number(16.0),
            Value::Number(1000.0),
            Value::Number(3.0),
            Value::String(returned[3]),
            Value::Nil,
            Value::Boolean(true),
            Value::Table(returned[6]),
            Value::Function(returned[7]),
        ]
    );
}

#[test]
fn operators_fold_known_operands() {
    let (tree, values) = analyze(fixture!("value/folding"));

    assert_eq!(
        known(&tree, &values),
        [
            Value::Number(7.0),
            Value::Boolean(true),
            Value::Boolean(false),
            Value::Number(7.0),
            Value::Number(-2.0),
        ]
    );
}

#[test]
fn paths_only_agree_on_what_they_share() {
    let (tree, values) = analyze(fixture!("value/merge"));

    assert_eq!(
        known(&tree, &values),
        [Value::Number(1.0), Value::Unknown, Value::Truthy]
    );
}

#[test]
fn loops_forget_what_they_change() {
    let (tree, values) = analyze(fixture!("value/loop"));

    assert_eq!(
        known(&tree, &values)[1],
        Value::Number(1.0),
        "assigning the same value"
    );

    assert!(!matches!(known(&tree, &values)[0], Value::Number(_)));
}

#[test]
fn nested_functions_can_change_shared_variables() {
    let (tree, values) = analyze(fixture!("value/shared"));
    let value = tree.nodes().rfind(|index| tree.text(*index) == b"value");

    let fixed = tree
        .nodes()
        .rfind(|index| tree.node(*index).tag() == Tag::Name && tree.text(*index) == b"fixed")
        .expect("captured name");

    assert_eq!(
        value.and_then(|value| values.value(&tree, value)),
        Some(Value::Unknown)
    );

    assert_eq!(values.value(&tree, fixed), Some(Value::Number(2.0)));
}

#[test]
fn known_conditions_rule_out_branches() {
    let source = fixture!("value/branch");
    let tree = accepted(source);
    let semantics = resolve(&tree);
    let flow = trace(&tree, &semantics);
    let values = evaluate(&tree, &semantics, &flow);

    let block = semantics
        .functions()
        .flat_map(|function| flow.blocks(function))
        .find(|block| {
            flow.steps(*block)
                .iter()
                .any(|step| tree.text(step.node) == b"call()")
        })
        .expect("block of the call");

    assert!(flow.block(block).is_reachable);
    assert!(!values.is_executed(block));
}

#[test]
fn reads_find_the_definitions_that_reach_them() {
    let (tree, values) = analyze(fixture!("value/reads"));
    let read = returned(&tree)[0];
    let merge = values.resolve(read).expect("definition");

    assert!(matches!(values.definition(merge).origin, Origin::Merge(_)));

    assert_eq!(values.reads(merge), [read]);

    let texts: Vec<_> = values
        .definitions()
        .filter(|index| matches!(values.definition(*index).origin, Origin::Write(_)))
        .map(|index| {
            let reaches = values
                .operands(merge)
                .iter()
                .any(|operand| operand.definition == Some(index));

            (values.is_used(index), reaches)
        })
        .collect();

    assert_eq!(texts, [(false, false), (true, true), (true, true)]);
}

fn analyze(source: &[u8]) -> (Tree<'_>, Values) {
    let tree = accepted(source);
    let semantics = resolve(&tree);
    let flow = trace(&tree, &semantics);
    let values = evaluate(&tree, &semantics, &flow);

    (tree, values)
}

fn returned(tree: &Tree<'_>) -> Vec<NodeIndex> {
    tree.node(first(tree, Tag::Return)).children().collect()
}

fn known(tree: &Tree<'_>, values: &Values) -> Vec<Value> {
    returned(tree)
        .into_iter()
        .map(|value| values.value(tree, value).expect("evaluated expression"))
        .collect()
}
