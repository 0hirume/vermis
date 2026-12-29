use super::arithmetic::{binary, unary};
use super::index::KnownIndex;
use super::literal::number;
use super::reach::Reach;
use super::{DefinitionIndex, Origin, Value, Values};
use crate::flow::{BlockIndex, Exit, Flow, Operation, Source, Step};
use crate::groups::Groups;
use crate::semantic::{FunctionIndex, Semantics};
use crate::token::Keyword;
use crate::tree::{NodeIndex, NodeKind, Tree};

/// Finds where variables get their values, and what is known about every expression.
///
/// `semantics` and `flow` must describe the same tree.
#[must_use]
pub fn evaluate(tree: &Tree<'_>, semantics: &Semantics, flow: &Flow) -> Values {
    evaluate_with(tree, semantics, flow, Values::default())
}

/// Evaluates a file like [`evaluate`], reusing the memory of an earlier result.
#[must_use]
pub fn evaluate_with(
    tree: &Tree<'_>,
    semantics: &Semantics,
    flow: &Flow,
    mut values: Values,
) -> Values {
    let nodes = tree.nodes().len();

    values.definitions.clear();
    values.names.clear();
    values.names.resize(nodes, None);
    values.used.clear();
    values.slots.clear();
    values.slots.resize(nodes, None);
    values.known.clear();
    values.known.push(Value::Unknown);
    values.executed.clear();
    values.executed.resize(flow.len(), false);
    Reach::new(semantics, flow, &mut values).run();

    let mut merges = Groups::default();

    let starts: Vec<_> = values
        .definitions()
        .filter_map(|index| match values.definition(index).origin {
            Origin::Merge(block) => Some((block.get(), index)),
            Origin::Write(_) => None,
        })
        .collect();

    merges.fill(flow.len(), starts.iter().copied());

    let mut evaluator = Evaluator {
        tree,
        flow,
        merges,
        defined: vec![None; values.definitions.len()],
        values,
        is_changed: false,
    };

    for function in semantics.functions() {
        evaluator.function(function);
    }

    evaluator.values
}

struct Evaluator<'tree> {
    tree: &'tree Tree<'tree>,
    flow: &'tree Flow,
    values: Values,
    merges: Groups<DefinitionIndex>,
    defined: Vec<Option<Value>>,
    is_changed: bool,
}

impl Evaluator<'_> {
    fn function(&mut self, function: FunctionIndex) {
        let blocks = self.flow.blocks(function);

        let is_cyclic = blocks.clone().any(|block| {
            let mut successors = self.flow.block(block).exit.successors();

            successors.any(|successor| successor <= block)
        });

        if let Some(first) = blocks.clone().next() {
            self.execute(first);
        }

        loop {
            self.is_changed = false;

            for block in blocks.clone() {
                if self.values.is_executed(block) {
                    self.block(block);
                }
            }

            if !is_cyclic || !self.is_changed {
                return;
            }
        }
    }

    fn block(&mut self, block: BlockIndex) {
        for position in 0..self.merges.get(block.get()).len() {
            self.merge(block, self.merges.get(block.get())[position]);
        }

        for step in self.flow.steps(block) {
            self.step(*step);
        }

        for successor in self.flow.block(block).exit.successors() {
            if self.leads(block, successor) {
                self.execute(successor);
            }
        }
    }

    fn execute(&mut self, block: BlockIndex) {
        self.is_changed |= !self.values.executed[block.get()];
        self.values.executed[block.get()] = true;
    }

    fn leads(&self, block: BlockIndex, successor: BlockIndex) -> bool {
        if !self.values.is_executed(block) {
            return false;
        }

        let Exit::Branch {
            condition,
            truthy,
            falsy,
        } = self.flow.block(block).exit
        else {
            return true;
        };

        match self.value(condition).truthiness() {
            Some(true) => successor == truthy,
            Some(false) => successor == falsy,
            None => true,
        }
    }

    fn merge(&mut self, block: BlockIndex, merge: DefinitionIndex) {
        let value = self
            .values
            .operands(merge)
            .iter()
            .filter(|operand| self.leads(operand.block, block))
            .filter_map(|operand| match operand.definition {
                Some(definition) => self.defined[definition.get()],
                None => Some(Value::Unknown),
            })
            .reduce(Value::join);

        if let Some(value) = value {
            self.define(merge, value);
        }
    }

    fn define(&mut self, definition: DefinitionIndex, value: Value) {
        let defined = &mut self.defined[definition.get()];
        let value = defined.map_or(value, |known| known.join(value));

        if defined.is_none_or(|known| !known.is_same(value)) {
            *defined = Some(value);
            self.is_changed = true;
        }
    }

    fn step(&mut self, step: Step) {
        let value = match step.operation {
            Operation::Write(_, source) => {
                if let Some(definition) = self.values.resolve(step.node) {
                    let value = match source {
                        Source::Value(value) => self.value(value),
                        Source::Nil => Value::Nil,
                        Source::Rest(_) | Source::External => Value::Unknown,
                    };

                    self.define(definition, value);
                }

                return;
            }

            Operation::Set(_) | Operation::Iterate => return,
            Operation::Constant => self.constant(step.node),

            Operation::Read(_) => self
                .values
                .resolve(step.node)
                .and_then(|definition| self.defined[definition.get()])
                .unwrap_or(Value::Unknown),

            Operation::Operate => self.operate(step.node),
            Operation::Select => self.select(step.node),
            Operation::Interpolate | Operation::Class => Value::Truthy,
            Operation::Closure => Value::Function(step.node),
            Operation::Table => Value::Table(step.node),

            Operation::Variadic | Operation::Get | Operation::Call | Operation::Unknown => {
                Value::Unknown
            }
        };

        self.assign(step.node, value);
    }

    fn value(&self, node: NodeIndex) -> Value {
        self.values.value(self.tree, node).unwrap_or(Value::Unknown)
    }

    fn assign(&mut self, node: NodeIndex, value: Value) {
        let slot = &mut self.values.slots[node.get()];
        let known = &mut self.values.known;

        match *slot {
            Some(slot) if slot.get() > 0 => known[slot.get()] = value,

            _ if value.is_same(Value::Unknown) => *slot = Some(KnownIndex::new(0)),

            _ => {
                known.push(value);
                *slot = Some(KnownIndex::new(known.len() - 1));
            }
        }
    }

    fn constant(&self, node: NodeIndex) -> Value {
        match self.tree.node(node).kind() {
            NodeKind::Nil { .. } => Value::Nil,
            NodeKind::String { .. } => Value::String(node),

            NodeKind::Boolean { token } => {
                Value::Boolean(self.tree.token(token).kind == Keyword::True.into())
            }

            NodeKind::Number { .. } => {
                number(self.tree.text(node)).map_or(Value::Truthy, Value::Number)
            }

            _ => Value::Unknown,
        }
    }

    fn operate(&self, node: NodeIndex) -> Value {
        match self.tree.node(node).kind() {
            NodeKind::Unary { operator, operand } => {
                unary(self.tree.token(operator).kind, self.value(operand))
            }

            NodeKind::Binary {
                left,
                operator,
                right,
            }
            | NodeKind::CompoundAssignment {
                target: left,
                operator,
                value: right,
            } => binary(
                self.tree,
                self.tree.token(operator).kind,
                self.value(left),
                self.value(right),
            ),

            _ => Value::Unknown,
        }
    }

    fn select(&self, node: NodeIndex) -> Value {
        let (first, second) = match self.tree.node(node).kind() {
            NodeKind::Binary {
                left,
                operator,
                right,
            } => {
                let is_and = self.tree.token(operator).kind == Keyword::And.into();
                let left = self.value(left);

                let left = match left.truthiness() {
                    Some(is_truthy) => (is_truthy != is_and).then_some(left),
                    None => Some(if is_and { Value::Falsy } else { Value::Truthy }),
                };

                (left, self.values.value(self.tree, right))
            }

            NodeKind::Conditional { truthy, falsy, .. } => (
                self.values.value(self.tree, truthy),
                self.values.value(self.tree, falsy),
            ),

            _ => (None, None),
        };

        first
            .into_iter()
            .chain(second)
            .reduce(Value::join)
            .unwrap_or(Value::Unknown)
    }
}
