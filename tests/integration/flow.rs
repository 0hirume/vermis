use vermis::flow::{BlockIndex, Effects, Exit, Flow, Operation, trace};
use vermis::semantic::{FunctionIndex, resolve};
use vermis::tree::{Tag, Tree};

use crate::support::{accepted, fields, first, fixture};

const MODULE: usize = 0;

#[test]
fn steps_follow_evaluation_order() {
    macro_rules! check {
        ($($name:literal => [$($step:literal),+ $(,)?]),+ $(,)?) => {
            $(assert_eq!(steps(fixture!($name)), [$($step),+], $name);)+
        };
    }

    check!(
        "flow/order/operands" => [
            "constant 1",
            "write value",
            "read call",
            "read value",
            "call call(value)",
            "read value",
            "operate value + call(value)",
            "write result",
        ],
        "flow/order/method" => [
            "read object",
            "read argument",
            "get object:method(argument)",
            "call object:method(argument)",
        ],
        "flow/order/assignment" => [
            "read first",
            "call first()",
            "read third",
            "call third()",
            "read fourth",
            "set first().field",
            "write second",
        ],
        "flow/order/direct" => [
            "constant 1",
            "constant 2",
            "write first",
            "write second",
            "constant 3",
            "write first",
            "read call",
            "call call()",
            "write second",
        ],
        "flow/order/overlap" => [
            "constant 1",
            "constant 2",
            "write first",
            "write second",
            "read second",
            "read first",
            "write second",
            "write first",
        ],
        "flow/order/postponed" => [
            "constant 1",
            "write value",
            "read call",
            "call call()",
            "read value",
            "write first",
            "write second",
        ],
        "flow/order/table" => [
            "table { key = first, [second] = third }",
            "read first",
            "set key = first",
            "read second",
            "read third",
            "set [second] = third",
            "write value",
        ],
    );
}

#[test]
fn captured_operands_are_read_in_order() {
    let tree = accepted(fixture!("flow/order/captured"));
    let flow = trace(&tree, &resolve(&tree));

    let steps: Vec<_> = flow
        .blocks(FunctionIndex::new(1))
        .flat_map(|block| describe(&tree, &flow, block))
        .collect();

    assert_eq!(
        steps,
        [
            "read value",
            "read call",
            "call call()",
            "operate value + call()"
        ]
    );
}

#[test]
fn compound_assignments_store_into_the_latest_receiver() {
    let tree = accepted(fixture!("flow/order/compound"));
    let flow = trace(&tree, &resolve(&tree));
    let block = BlockIndex::new(0);

    let steps: Vec<_> = flow
        .steps(block)
        .iter()
        .filter(|step| tree.text(step.node).starts_with(b"object"))
        .map(|step| step.operation)
        .collect();

    assert!(
        matches!(
            steps[..],
            [
                Operation::Write(..),
                Operation::Read(_),
                Operation::Get,
                Operation::Operate,
                Operation::Read(_),
                Operation::Set(_)
            ]
        ),
        "{steps:?}"
    );
}

#[test]
fn errors_leave_at_every_fallible_step() {
    let tree = accepted(fixture!("flow/raises"));
    let flow = trace(&tree, &resolve(&tree));
    let block = BlockIndex::new(0);

    let raising: Vec<_> = flow
        .raises(block)
        .map(|position| tree.text(flow.steps(block)[position].node))
        .collect();

    assert_eq!(
        raising,
        [&b"call(value)"[..], &b"other.field"[..], &b"-value"[..]]
    );
}

#[test]
fn code_after_an_exit_is_unreachable() {
    for (name, source) in [
        ("error", fixture!("flow/unreachable/error")),
        ("loop", fixture!("flow/unreachable/loop")),
        ("return", fixture!("flow/unreachable/return")),
    ] {
        let tree = accepted(source);
        let flow = trace(&tree, &resolve(&tree));

        for block in flow.blocks(FunctionIndex::new(MODULE)) {
            let is_dead = flow
                .steps(block)
                .iter()
                .any(|step| tree.text(step.node) == b"call");

            assert!(!(is_dead && flow.block(block).is_reachable), "{name}");
        }
    }
}

#[test]
fn nodes_are_located_where_they_start() {
    let tree = accepted(fixture!("flow/location"));
    let flow = trace(&tree, &resolve(&tree));

    let locate = |text: &[u8]| {
        tree.nodes()
            .rfind(|node| tree.text(*node) == text)
            .and_then(|node| flow.locate(node))
            .expect("block of a node")
    };

    let start = locate(b"first");
    let successors: Vec<_> = flow.block(start).exit.successors().collect();

    assert_eq!(start, BlockIndex::new(0));
    assert_eq!(locate(b"local value = first and second"), start);
    assert_eq!(locate(b"first and second"), start);
    assert_eq!(locate(b"second"), successors[0]);
    assert_eq!(locate(b"value"), successors[1]);

    let Exit::Branch { truthy, falsy, .. } = flow.block(successors[1]).exit else {
        panic!("branch on the variable");
    };

    assert_eq!(locate(b"call()"), truthy);

    assert_eq!(
        flow.locate(first(&tree, Tag::TypeAlias)),
        Some(follow(&flow, falsy))
    );

    assert_eq!(flow.locate(first(&tree, Tag::TypeName)), None);
}

#[test]
fn empty_statements_after_an_exit_stay_in_their_function() {
    let tree = accepted(fixture!("flow/unreachable/empty"));
    let flow = trace(&tree, &resolve(&tree));

    let block = flow
        .locate(first(&tree, Tag::Do))
        .expect("block of the statement");

    assert!(!flow.block(block).is_reachable);

    assert!(
        flow.blocks(FunctionIndex::new(MODULE))
            .any(|index| index == block)
    );
}

#[test]
fn loops_lead_back_to_their_condition() {
    let tree = accepted(fixture!("flow/loops"));
    let flow = trace(&tree, &resolve(&tree));

    let branch = |text: &[u8]| {
        flow.blocks(FunctionIndex::new(MODULE))
            .find_map(|index| match flow.block(index).exit {
                Exit::Branch {
                    condition,
                    truthy,
                    falsy,
                } if tree.text(condition) == text => Some((index, truthy, falsy)),

                _ => None,
            })
            .expect("branch on the condition")
    };

    let (condition, body, after) = branch(b"first");
    let (inner, continued, ended) = branch(b"second");

    assert_eq!(inner, body);
    assert_eq!(flow.block(continued).exit, Exit::Jump(condition));
    assert_eq!(follow(&flow, ended), after);
    assert!(flow.predecessors(condition).contains(&continued));

    assert_eq!(
        flow.block(after).exit,
        Exit::Return(Some(first(&tree, Tag::Return)))
    );
}

#[test]
fn effects_cover_everything_that_an_expression_runs() {
    let tree = accepted(fixture!("flow/effects"));
    let flow = trace(&tree, &resolve(&tree));
    let values = fields!(tree, first(&tree, Tag::Return), Return { values });

    let effects: Vec<_> = tree
        .list(values)
        .iter()
        .map(|entry| flow.effects(&tree, entry.node))
        .collect();

    let fallible = Effects::METAMETHODS | Effects::RAISES;

    assert_eq!(
        effects,
        [
            Effects::NONE,
            fallible,
            Effects::ALLOCATES,
            Effects::ALLOCATES,
            Effects::READS,
            Effects::READS | fallible,
            Effects::ANY,
        ]
    );
}

fn follow(flow: &Flow, mut block: BlockIndex) -> BlockIndex {
    while let Exit::Jump(next) = flow.block(block).exit {
        block = next;
    }

    block
}

fn steps(source: &[u8]) -> Vec<String> {
    let tree = accepted(source);
    let flow = trace(&tree, &resolve(&tree));

    flow.blocks(FunctionIndex::new(MODULE))
        .flat_map(|block| describe(&tree, &flow, block))
        .collect()
}

fn describe(tree: &Tree<'_>, flow: &Flow, block: BlockIndex) -> Vec<String> {
    flow.steps(block)
        .iter()
        .map(|step| {
            let operation = match step.operation {
                Operation::Constant => "constant",
                Operation::Read(_) => "read",
                Operation::Write(..) => "write",
                Operation::Get => "get",
                Operation::Set(_) => "set",
                Operation::Operate => "operate",
                Operation::Table => "table",
                Operation::Call => "call",
                operation => panic!("unexpected {operation:?}"),
            };

            format!("{operation} {}", tree.text(step.node).escape_ascii())
        })
        .collect()
}
