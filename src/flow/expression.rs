use super::builder::{Builder, Task, perform};
use super::effects::{FALLIBLE, LOADS};
use super::{Effects, Exit, Operation, Source};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeKind, NodeList, TokenIndex};

impl Builder<'_> {
    pub(super) fn visit(&mut self, node: NodeIndex) {
        let context = self.context;

        match context.kind(node) {
            NodeKind::Name { .. } => {
                if let Some(step) = context.read(node) {
                    self.step(step);
                }
            }

            NodeKind::Number { .. }
            | NodeKind::String { .. }
            | NodeKind::Boolean { .. }
            | NodeKind::Nil { .. } => {
                self.schedule([perform(node, Operation::Constant, Effects::NONE)]);
            }

            NodeKind::Variadic { .. } => {
                self.schedule([perform(node, Operation::Variadic, Effects::NONE)]);
            }

            NodeKind::Error | NodeKind::Missing => {
                self.schedule([perform(node, Operation::Unknown, Effects::ANY)]);
            }

            NodeKind::Group { expression, .. }
            | NodeKind::Assertion { expression, .. }
            | NodeKind::Instantiate { expression, .. } => {
                self.schedule([Task::Visit(expression)]);
            }

            NodeKind::Unary { operator, operand } => {
                let effects = match context.token(operator) {
                    TokenKind::Keyword(_) => Effects::NONE,
                    TokenKind::Symbol(Symbol::Length) => LOADS,
                    _ => FALLIBLE,
                };

                self.schedule([
                    Task::Visit(operand),
                    perform(node, Operation::Operate, effects),
                ]);
            }

            NodeKind::Binary {
                left,
                operator,
                right,
            } => {
                if context.is_logical(operator) {
                    self.logical(node, left, operator, right);
                } else {
                    self.binary(node, left, operator, right);
                }
            }

            NodeKind::Conditional {
                condition,
                truthy,
                falsy,
                ..
            } => self.conditional(node, condition, truthy, falsy),

            NodeKind::Field { receiver, .. } => {
                self.schedule([Task::Visit(receiver), perform(node, Operation::Get, LOADS)]);
            }

            NodeKind::Index { receiver, key, .. } => {
                let [first, second] = context.operands(receiver, key);
                self.schedule([first, second, perform(node, Operation::Get, LOADS)]);
            }

            NodeKind::Call { callee, arguments } => self.call(node, callee, arguments),

            NodeKind::MethodCall {
                receiver,
                arguments,
                ..
            } => self.method_call(node, receiver, arguments),

            NodeKind::Interpolation { segments } => {
                let interpolate = perform(node, Operation::Interpolate, FALLIBLE);
                self.schedule(context.visits(segments).chain([interpolate]));
            }

            NodeKind::Table { fields, .. } => {
                self.schedule(context.visits(fields));
                self.schedule([perform(node, Operation::Table, Effects::ALLOCATES)]);
            }

            NodeKind::TableField {
                opening,
                key,
                value,
                ..
            } => self.table_field(node, key.filter(|_| opening.is_some()), value),

            _ => self.statement(node),
        }
    }

    fn logical(
        &mut self,
        node: NodeIndex,
        left: NodeIndex,
        operator: TokenIndex,
        right: NodeIndex,
    ) {
        let next = self.label();
        let after = self.label();

        let (truthy, falsy) = if self.context.token(operator) == Keyword::And.into() {
            (next, after)
        } else {
            (after, next)
        };

        self.schedule([
            Task::Visit(left),
            Task::Exit(Exit::Branch {
                condition: left,
                truthy,
                falsy,
            }),
            Task::Start(next),
            Task::Visit(right),
            Task::Start(after),
            perform(node, Operation::Select, Effects::NONE),
        ]);
    }

    fn binary(&mut self, node: NodeIndex, left: NodeIndex, operator: TokenIndex, right: NodeIndex) {
        let operator = self.context.token(operator);

        let [first, second] = if operator == Symbol::Concatenate.into() {
            [Task::Visit(left), Task::Visit(right)]
        } else {
            self.context.operands(left, right)
        };

        let effects = match operator {
            TokenKind::Symbol(Symbol::Equal | Symbol::NotEqual) => Effects::METAMETHODS,
            _ => FALLIBLE,
        };

        self.schedule([first, second, perform(node, Operation::Operate, effects)]);
    }

    fn conditional(
        &mut self,
        node: NodeIndex,
        condition: NodeIndex,
        truthy: NodeIndex,
        falsy: NodeIndex,
    ) {
        let held = self.label();
        let failed = self.label();
        let after = self.label();

        self.schedule([
            Task::Test {
                condition,
                truthy: held,
                falsy: failed,
            },
            Task::Start(held),
            Task::Visit(truthy),
            Task::Exit(Exit::Jump(after)),
            Task::Start(failed),
            Task::Visit(falsy),
            Task::Start(after),
            perform(node, Operation::Select, Effects::NONE),
        ]);
    }

    fn call(&mut self, node: NodeIndex, callee: NodeIndex, arguments: NodeIndex) {
        let context = self.context;
        let raise = context.is_error(callee).then_some(Exit::Raise(node));

        let operands = [Task::Visit(callee)]
            .into_iter()
            .chain(context.visits(self.arguments(arguments)));

        self.schedule(
            operands
                .chain([perform(node, Operation::Call, Effects::ANY)])
                .chain(raise.map(Task::Exit)),
        );
    }

    fn method_call(&mut self, node: NodeIndex, receiver: NodeIndex, arguments: NodeIndex) {
        let context = self.context;
        let arguments = context.visits(self.arguments(arguments));
        let is_local = context.is_local(receiver);
        let receiver = Task::Visit(receiver);

        let operands = (!is_local)
            .then_some(receiver)
            .into_iter()
            .chain(arguments)
            .chain(is_local.then_some(receiver));

        self.schedule(operands.chain([
            perform(node, Operation::Get, LOADS),
            perform(node, Operation::Call, Effects::ANY),
        ]));
    }

    fn arguments(&self, arguments: NodeIndex) -> NodeList {
        match self.context.kind(arguments) {
            NodeKind::Arguments { values, .. } => values,
            _ => NodeList::EMPTY,
        }
    }

    fn table_field(&mut self, node: NodeIndex, key: Option<NodeIndex>, value: NodeIndex) {
        let set = Operation::Set(Source::Value(value));

        if let Some(key) = key {
            let [first, second] = self.context.operands(key, value);
            self.schedule([first, second, perform(node, set, Effects::RAISES)]);
        } else {
            self.schedule([Task::Visit(value), perform(node, set, Effects::NONE)]);
        }
    }
}
