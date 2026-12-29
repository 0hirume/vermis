use super::builder::{Builder, Loop, Task, perform};
use super::effects::LOADS;
use super::{Effects, Exit, Operation, Source, Step};
use crate::tree::{NodeIndex, NodeKind, NodeList, Tag, TokenIndex};

impl Builder<'_> {
    pub(super) fn statement(&mut self, node: NodeIndex) {
        let context = self.context;

        match context.kind(node) {
            NodeKind::Block { statements } => self.schedule(context.visits(statements)),

            NodeKind::Do { body: inner, .. }
            | NodeKind::Else { body: inner, .. }
            | NodeKind::CallStatement { call: inner }
            | NodeKind::Extends {
                superclass: inner, ..
            }
            | NodeKind::Export {
                declaration: inner, ..
            } => self.schedule([Task::Visit(inner)]),

            NodeKind::Local {
                bindings, values, ..
            }
            | NodeKind::Constant {
                bindings, values, ..
            } => self.schedule(
                context
                    .visits(values)
                    .chain(context.stores(bindings, values)),
            ),

            NodeKind::Assignment {
                targets, values, ..
            } => self.assignment(targets, values),

            NodeKind::CompoundAssignment {
                target,
                operator,
                value,
            } => self.compound_assignment(node, target, operator, value),

            NodeKind::Function { name, prefix, .. } => self.function_statement(node, name, prefix),

            NodeKind::Class {
                name,
                extends,
                members,
                ..
            } => self.class(node, name, extends, members),

            NodeKind::If {
                branches,
                otherwise,
                ..
            } => self.conditional_statement(branches, otherwise),

            NodeKind::While {
                condition, body, ..
            } => self.while_loop(condition, body),

            NodeKind::Repeat {
                body, condition, ..
            } => self.repeat_loop(body, condition),

            NodeKind::NumericFor {
                binding,
                start,
                end,
                step,
                body,
                ..
            } => {
                let store = context.write(binding, Source::External);
                let range = [start, end].into_iter().chain(step).map(Task::Visit);
                self.for_loop(node, Effects::RAISES, range, store, body);
            }

            NodeKind::GenericFor {
                bindings,
                values,
                body,
                ..
            } => {
                let stores = context
                    .list(bindings)
                    .iter()
                    .filter_map(|entry| context.write(entry.node, Source::External));

                self.for_loop(node, Effects::ANY, context.visits(values), stores, body);
            }

            NodeKind::Return { values, .. } => {
                self.leave(node, Exit::Return(Some(node)));
                self.schedule(context.visits(values));
            }

            NodeKind::Break { .. } => {
                if let Some(around) = self.loops.last() {
                    self.leave(node, Exit::Jump(around.after));
                }
            }

            NodeKind::Continue { .. } => {
                if let Some(around) = self.loops.last() {
                    self.leave(node, Exit::Jump(around.next));
                }
            }

            _ => {}
        }
    }

    fn function_statement(
        &mut self,
        node: NodeIndex,
        name: Option<NodeIndex>,
        prefix: Option<TokenIndex>,
    ) {
        let context = self.context;
        let prefix = prefix.map(|token| context.tree.token(token).bytes(context.tree.source));

        if prefix.is_some_and(|prefix| prefix == b"type" || prefix == b"declare") {
            return;
        }

        if let Some(name) = name {
            self.name_function(node, name);
        }

        self.schedule([perform(node, Operation::Closure, Effects::ALLOCATES)]);
    }

    fn name_function(&mut self, function: NodeIndex, name: NodeIndex) {
        let context = self.context;
        let source = Source::Value(function);

        let NodeKind::FunctionName { path, method, .. } = context.kind(name) else {
            return self.schedule(context.write(name, source).map(Task::Step));
        };

        let (last, receivers) = match (context.list(path), method) {
            (path, Some(_)) => (None, path),
            ([path @ .., last], None) => (Some(last.node), path),
            ([], None) => return,
        };

        let Some((first, fields)) = receivers.split_first() else {
            let store = last.and_then(|name| context.write(name, source));

            return self.schedule(store.map(Task::Step));
        };

        let loads = fields
            .iter()
            .map(|field| perform(field.node, Operation::Get, LOADS));

        self.schedule(
            [Task::Visit(first.node)]
                .into_iter()
                .chain(loads)
                .chain(context.store(name, source).map(Task::Step)),
        );
    }

    fn class(
        &mut self,
        node: NodeIndex,
        name: NodeIndex,
        extends: Option<NodeIndex>,
        members: NodeList,
    ) {
        let context = self.context;

        let methods = context
            .list(members)
            .iter()
            .filter(|member| context.tree.node(member.node).tag() == Tag::Function)
            .map(|member| perform(member.node, Operation::Closure, Effects::ALLOCATES));

        self.schedule(
            extends
                .map(Task::Visit)
                .into_iter()
                .chain([perform(node, Operation::Class, Effects::ALLOCATES)])
                .chain(methods)
                .chain(context.write(name, Source::Value(node)).map(Task::Step)),
        );
    }

    fn conditional_statement(&mut self, branches: NodeList, otherwise: Option<NodeIndex>) {
        let after = self.label();

        self.schedule(
            otherwise
                .map(Task::Visit)
                .into_iter()
                .chain([Task::Start(after)]),
        );

        for branch in self.context.list(branches).iter().rev() {
            let NodeKind::Branch {
                condition, body, ..
            } = self.context.kind(branch.node)
            else {
                continue;
            };

            let truthy = self.label();
            let falsy = self.label();

            self.schedule([
                Task::Test {
                    condition,
                    truthy,
                    falsy,
                },
                Task::Start(truthy),
                Task::Visit(body),
                Task::Exit(Exit::Jump(after)),
                Task::Start(falsy),
            ]);
        }
    }

    fn while_loop(&mut self, condition: NodeIndex, body: NodeIndex) {
        let around = self.enter_loop();
        let inside = self.label();

        self.schedule([
            Task::Start(around.next),
            Task::Test {
                condition,
                truthy: inside,
                falsy: around.after,
            },
            Task::Start(inside),
            Task::Visit(body),
            Task::Exit(Exit::Jump(around.next)),
            Task::EndLoop,
            Task::Start(around.after),
        ]);
    }

    fn repeat_loop(&mut self, body: NodeIndex, condition: NodeIndex) {
        let around = self.enter_loop();
        let inside = self.label();

        self.schedule([
            Task::Start(inside),
            Task::Visit(body),
            Task::EndLoop,
            Task::Start(around.next),
            Task::Test {
                condition,
                truthy: around.after,
                falsy: inside,
            },
            Task::Start(around.after),
        ]);
    }

    fn for_loop(
        &mut self,
        node: NodeIndex,
        effects: Effects,
        values: impl Iterator<Item = Task>,
        stores: impl IntoIterator<Item = Step>,
        body: NodeIndex,
    ) {
        let around = self.enter_loop();
        let inside = self.label();

        self.schedule([
            Task::Visit(body),
            Task::Exit(Exit::Jump(around.next)),
            Task::EndLoop,
            Task::Start(around.after),
        ]);

        self.schedule(stores.into_iter().map(Task::Step));

        self.schedule(values.chain([
            Task::Start(around.next),
            perform(node, Operation::Iterate, effects),
            Task::Exit(Exit::Loop {
                body: inside,
                after: around.after,
            }),
            Task::Start(inside),
        ]));
    }

    fn enter_loop(&mut self) -> Loop {
        let around = Loop {
            next: self.label(),
            after: self.label(),
        };

        self.loops.push(around);

        around
    }
}
