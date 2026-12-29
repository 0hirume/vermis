use std::collections::HashSet;

use super::builder::{Builder, Task, perform};
use super::context::Context;
use super::effects::FALLIBLE;
use super::{Operation, Source, Step};
use crate::semantic::{BindingIndex, Mutability};
use crate::token::Symbol;
use crate::tree::{ListEntry, NodeIndex, NodeList, TokenIndex};

struct Assignment<'tree> {
    context: Context<'tree>,
    targets: &'tree [ListEntry],
    values: NodeList,
    overlapping: HashSet<BindingIndex>,
}

impl<'tree> Assignment<'tree> {
    fn new(context: Context<'tree>, targets: NodeList, values: NodeList) -> Self {
        let targets = context.list(targets);

        Self {
            context,
            targets,
            values,
            overlapping: overlapping(context, targets, context.list(values)),
        }
    }

    fn append(&self, tasks: &mut Vec<Task>) {
        let context = self.context;
        let values = context.list(self.values);

        for target in self.targets {
            tasks.extend(context.target_operands(target.node, false).map(Task::Visit));
        }

        for (position, value) in values.iter().enumerate() {
            let target = self.targets.get(position);
            let binding = target.and_then(|target| context.local(target.node));

            if target.is_none() || binding.is_some() || !self.is_postponed(position, value.node) {
                tasks.push(Task::Visit(value.node));
            }

            if binding.is_some_and(|binding| self.is_direct(position, binding)) {
                tasks.extend(self.store(position));
            }
        }

        for (position, target) in self.targets.iter().enumerate() {
            if !context.is_local(target.node) {
                let value = values.get(position).map(|value| value.node);
                let postponed = value.filter(|value| self.is_postponed(position, *value));

                tasks.extend(context.target_operands(target.node, true).map(Task::Visit));
                tasks.extend(postponed.map(Task::Visit));
                tasks.extend(self.store(position));
            }
        }

        for (position, target) in self.targets.iter().enumerate() {
            if let Some(binding) = context.local(target.node)
                && !self.is_direct(position, binding)
            {
                tasks.extend(self.store(position));
            }
        }
    }

    fn is_single(&self, position: usize) -> bool {
        let count = self.values.len();

        position + 1 < count || (position < count && self.targets.len() <= count)
    }

    fn is_direct(&self, position: usize, target: BindingIndex) -> bool {
        self.is_single(position) && !self.overlapping.contains(&target)
    }

    fn is_postponed(&self, position: usize, value: NodeIndex) -> bool {
        self.is_single(position) && self.context.is_local(value)
    }

    fn store(&self, position: usize) -> Option<Task> {
        let source = self.context.source(self.values, position);

        self.context
            .store(self.targets[position].node, source)
            .map(Task::Step)
    }
}

impl Builder<'_> {
    pub(super) fn assignment(&mut self, targets: NodeList, values: NodeList) {
        let mark = self.pending.len();
        Assignment::new(self.context, targets, values).append(&mut self.pending);
        self.pending[mark..].reverse();
    }

    pub(super) fn compound_assignment(
        &mut self,
        node: NodeIndex,
        target: NodeIndex,
        operator: TokenIndex,
        value: NodeIndex,
    ) {
        let context = self.context;
        let is_copied = context.token(operator) == Symbol::ConcatenateAssignment.into();
        let load = context.load(target);
        let value = Task::Visit(value);

        let [first, second] = if context.is_local(target) && !is_copied {
            [value, load]
        } else {
            [load, value]
        };

        let store = context.store(target, Source::Value(node)).map(|store| {
            Task::Step(match store.operation {
                Operation::Write(..) => Step { node, ..store },
                _ => store,
            })
        });

        let changed = context.target_operands(target, true).filter(|operand| {
            context.local(*operand).is_some_and(|binding| {
                context.semantics.binding(binding).mutability == Mutability::Shared
            })
        });

        let operate = perform(node, Operation::Operate, FALLIBLE);

        self.schedule(
            context
                .target_operands(target, false)
                .chain(context.target_operands(target, true))
                .map(Task::Visit)
                .chain([first, second, operate])
                .chain(changed.map(Task::Visit))
                .chain(store),
        );
    }
}

fn overlapping(
    context: Context<'_>,
    targets: &[ListEntry],
    values: &[ListEntry],
) -> HashSet<BindingIndex> {
    let mut overlapping = HashSet::new();

    if targets.len() == 1 && values.len() == 1 {
        return overlapping;
    }

    let mut assigned = HashSet::new();

    let mut read = |value: NodeIndex, assigned: &HashSet<BindingIndex>| {
        let nodes = context.tree.node(value).descendants().chain([value]);
        let bindings = nodes.filter_map(|node| context.semantics.resolve(node));
        overlapping.extend(bindings.filter(|binding| assigned.contains(binding)));
    };

    for (position, target) in targets.iter().enumerate() {
        if let Some(binding) = context.local(target.node) {
            if let Some(value) = values.get(position) {
                read(value.node, &assigned);
            }

            assigned.insert(binding);
        }
    }

    for (position, value) in values.iter().enumerate() {
        let target = targets.get(position);

        if target.is_none_or(|target| !context.is_local(target.node)) {
            read(value.node, &assigned);
        }
    }

    for target in targets {
        for operand in context.target_operands(target.node, true) {
            read(operand, &assigned);
        }
    }

    overlapping
}
