use super::{Aliases, GroupIndex};
use crate::flow::{Exit, Flow, Operation, Source, Step};
use crate::semantic::{BindingIndex, BindingKind, Semantics};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeKind, NodeList, Tree};

/// Finds which variables and expressions of a file may hold the same table.
///
/// `semantics` and `flow` must describe the same tree.
#[must_use]
pub fn relate(tree: &Tree<'_>, semantics: &Semantics, flow: &Flow) -> Aliases {
    relate_with(tree, semantics, flow, Aliases::default())
}

/// Relates a file's variables and expressions like [`relate`], reusing the memory of an earlier
/// result.
#[must_use]
pub fn relate_with(
    tree: &Tree<'_>,
    semantics: &Semantics,
    flow: &Flow,
    mut aliases: Aliases,
) -> Aliases {
    let variables = semantics.bindings().len();
    let nodes = tree.nodes().len();
    aliases.sets.reset(variables + nodes);
    aliases.expressions.clear();
    aliases.expressions.resize(nodes, None);

    let mut relation = Relation {
        tree,
        semantics,
        aliases,
        variables,
        is_present: vec![false; nodes],
        tables: Vec::new(),
        writes: Vec::new(),
    };

    for block in semantics
        .functions()
        .flat_map(|function| flow.blocks(function))
    {
        for step in flow.steps(block) {
            relation.step(*step);
        }

        if let Exit::Return(Some(statement)) = flow.block(block).exit
            && let NodeKind::Return { values, .. } = tree.node(statement).kind()
        {
            relation.escape_all(values);
        }
    }

    relation.finish()
}

struct Relation<'tree> {
    tree: &'tree Tree<'tree>,
    semantics: &'tree Semantics,
    aliases: Aliases,
    variables: usize,
    is_present: Vec<bool>,
    tables: Vec<NodeIndex>,
    writes: Vec<(NodeIndex, NodeIndex)>,
}

impl Relation<'_> {
    fn step(&mut self, step: Step) {
        let node = step.node;

        match step.operation {
            Operation::Constant | Operation::Closure | Operation::Interpolate => {}

            Operation::Read(binding) => {
                if self.semantics.binding(binding).kind == BindingKind::Global {
                    self.receive(node);
                } else {
                    let element = self.add(node);
                    self.aliases.sets.join(element, binding.get());
                }
            }

            Operation::Write(binding, source) => self.write(binding, source),

            Operation::Table => {
                self.add(node);
                self.tables.push(node);
            }

            Operation::Get => {
                if let NodeKind::Index { key, .. } = self.tree.node(node).kind() {
                    self.escape(key);
                }

                self.receive(node);
            }

            Operation::Set(source) => self.set(node, source),
            Operation::Operate => self.operate(node),
            Operation::Select => self.select(node),
            Operation::Call => self.call(node),

            Operation::Class => {
                if let NodeKind::Class {
                    extends: Some(extends),
                    ..
                } = self.tree.node(node).kind()
                    && let NodeKind::Extends { superclass, .. } = self.tree.node(extends).kind()
                {
                    self.escape(superclass);
                }

                self.receive(node);
            }

            Operation::Iterate => {
                if let NodeKind::GenericFor { values, .. } = self.tree.node(node).kind() {
                    for entry in self.tree.list(values).iter().skip(1) {
                        self.escape(entry.node);
                    }
                }
            }

            Operation::Variadic | Operation::Unknown => self.receive(node),
        }
    }

    fn write(&mut self, binding: BindingIndex, source: Source) {
        let variable = self.semantics.binding(binding);

        match source {
            Source::Value(value) if variable.kind == BindingKind::Global => self.escape(value),

            Source::Value(value) => {
                if let Some(element) = self.element(value) {
                    self.aliases.sets.join(element, binding.get());
                }
            }

            Source::Rest(_) | Source::External => self.aliases.sets.escape(binding.get()),
            Source::Nil => {}
        }

        if variable.is_exported {
            self.aliases.sets.escape(binding.get());
        }
    }

    fn set(&mut self, node: NodeIndex, source: Source) {
        if let Source::Value(value) = source {
            self.escape(value);
        }

        let receiver = match self.tree.node(node).kind() {
            NodeKind::Field { receiver, .. } => Some(receiver),

            NodeKind::Index { receiver, key, .. } => {
                self.escape(key);

                Some(receiver)
            }

            NodeKind::TableField { opening, key, .. } => {
                if let Some(key) = key.filter(|_| opening.is_some()) {
                    self.escape(key);
                }

                None
            }

            NodeKind::FunctionName { path, method, .. } => {
                let depth = if method.is_some() { 1 } else { 2 };

                let path = self.tree.list(path);

                path.first()
                    .filter(|_| path.len() == depth)
                    .map(|entry| entry.node)
            }

            _ => None,
        };

        self.writes
            .extend(receiver.map(|receiver| (receiver, node)));
    }

    fn operate(&mut self, node: NodeIndex) {
        let (operands, operator) = match self.tree.node(node).kind() {
            NodeKind::Binary {
                left,
                operator,
                right,
            } => (Some((left, right)), operator),

            NodeKind::CompoundAssignment {
                target,
                operator,
                value,
            } => (Some((target, value)), operator),

            NodeKind::Unary { operator, .. } => (None, operator),
            _ => return,
        };

        if let Some((left, right)) = operands
            && self.element(left).is_some()
            && self.element(right).is_some()
        {
            self.escape(left);
            self.escape(right);
        }

        let is_primitive = matches!(
            self.tree.token(operator).kind,
            TokenKind::Keyword(Keyword::Not)
                | TokenKind::Symbol(
                    Symbol::Length
                        | Symbol::Equal
                        | Symbol::NotEqual
                        | Symbol::LessThan
                        | Symbol::LessThanOrEqual
                        | Symbol::GreaterThan
                        | Symbol::GreaterThanOrEqual
                )
        );

        if !is_primitive {
            self.receive(node);
        }
    }

    fn select(&mut self, node: NodeIndex) {
        let options = match self.tree.node(node).kind() {
            NodeKind::Binary {
                left,
                operator,
                right,
            } => {
                let is_or = self.tree.token(operator).kind == Keyword::Or.into();

                [is_or.then_some(left), Some(right)]
            }

            NodeKind::Conditional { truthy, falsy, .. } => [Some(truthy), Some(falsy)],
            _ => [None, None],
        };

        for option in options.into_iter().flatten() {
            if let Some(option) = self.element(option) {
                let element = self.add(node);
                self.aliases.sets.join(element, option);
            }
        }
    }

    fn call(&mut self, node: NodeIndex) {
        let arguments = match self.tree.node(node).kind() {
            NodeKind::Call { arguments, .. } => arguments,

            NodeKind::MethodCall {
                receiver,
                arguments,
                ..
            } => {
                self.escape(receiver);

                arguments
            }

            _ => return,
        };

        if let NodeKind::Arguments { values, .. } = self.tree.node(arguments).kind() {
            self.escape_all(values);
        }

        self.receive(node);
    }

    fn receive(&mut self, node: NodeIndex) {
        let element = self.add(node);
        self.aliases.sets.escape(element);
    }

    fn escape(&mut self, node: NodeIndex) {
        if let Some(element) = self.element(node) {
            self.aliases.sets.escape(element);
        }
    }

    fn escape_all(&mut self, list: NodeList) {
        for entry in self.tree.list(list) {
            self.escape(entry.node);
        }
    }

    fn add(&mut self, node: NodeIndex) -> usize {
        self.is_present[node.get()] = true;

        self.variables + node.get()
    }

    fn element(&self, node: NodeIndex) -> Option<usize> {
        let node = self.tree.ungrouped(node);

        self.is_present[node.get()].then_some(self.variables + node.get())
    }

    fn finish(mut self) -> Aliases {
        self.aliases.numbers.clear();

        self.aliases
            .numbers
            .resize(self.variables + self.is_present.len(), None);

        self.aliases.escaped.clear();
        self.aliases.variables.clear();

        for binding in self.semantics.bindings() {
            let is_variable = self.semantics.binding(binding).kind.is_variable();
            let group = is_variable.then(|| self.group(binding.get()));
            self.aliases.variables.push(group);
        }

        for node in self.tree.nodes() {
            if self.is_present[node.get()] {
                let group = self.group(self.variables + node.get());
                self.aliases.expressions[node.get()] = Some(group);
            }
        }

        let mut aliases = self.aliases;
        let count = aliases.escaped.len();

        let bindings: Vec<_> = self
            .semantics
            .bindings()
            .filter_map(|binding| Some((aliases.variable(binding)?.get(), binding)))
            .collect();

        let group = |node| aliases.expression(self.tree, node).map(GroupIndex::get);

        let tables: Vec<_> = self
            .tables
            .iter()
            .filter_map(|table| Some((group(*table)?, *table)))
            .collect();

        let writes: Vec<_> = self
            .writes
            .iter()
            .filter_map(|(receiver, write)| Some((group(*receiver)?, *write)))
            .collect();

        aliases.bindings.fill(count, bindings.iter().copied());
        aliases.tables.fill(count, tables.iter().copied());
        aliases.writes.fill(count, writes.iter().copied());

        aliases
    }

    fn group(&mut self, element: usize) -> GroupIndex {
        let aliases = &mut self.aliases;
        let root = aliases.sets.find(element);

        *aliases.numbers[root].get_or_insert_with(|| {
            aliases.escaped.push(aliases.sets.is_escaped(root));

            GroupIndex::new(aliases.escaped.len() - 1)
        })
    }
}
