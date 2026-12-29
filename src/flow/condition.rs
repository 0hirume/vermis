use super::Exit;
use super::builder::{Builder, Task};
use super::index::Label;
use crate::token::Keyword;
use crate::tree::{NodeIndex, NodeKind};

impl Builder<'_> {
    pub(super) fn test(&mut self, condition: NodeIndex, truthy: Label, falsy: Label) {
        let context = self.context;

        match context.kind(condition) {
            NodeKind::Group { expression, .. } | NodeKind::Assertion { expression, .. } => {
                self.schedule([Task::Test {
                    condition: expression,
                    truthy,
                    falsy,
                }]);
            }

            NodeKind::Unary { operator, operand }
                if context.token(operator) == Keyword::Not.into() =>
            {
                self.schedule([Task::Test {
                    condition: operand,
                    truthy: falsy,
                    falsy: truthy,
                }]);
            }

            NodeKind::Binary {
                left,
                operator,
                right,
            } if context.is_logical(operator) => {
                let next = self.label();

                let (held, failed) = if context.token(operator) == Keyword::And.into() {
                    (next, falsy)
                } else {
                    (truthy, next)
                };

                self.schedule([
                    Task::Test {
                        condition: left,
                        truthy: held,
                        falsy: failed,
                    },
                    Task::Start(next),
                    Task::Test {
                        condition: right,
                        truthy,
                        falsy,
                    },
                ]);
            }

            NodeKind::Boolean { token } if context.token(token) == Keyword::False.into() => {
                self.schedule([Task::Exit(Exit::Jump(falsy))]);
            }

            NodeKind::Nil { .. } => self.schedule([Task::Exit(Exit::Jump(falsy))]),

            NodeKind::Boolean { .. } | NodeKind::Number { .. } | NodeKind::String { .. } => {
                self.schedule([Task::Exit(Exit::Jump(truthy))]);
            }

            NodeKind::Local { values, .. } | NodeKind::Constant { values, .. } => {
                let value = context.list(values).first();
                let value = value.map_or(condition, |value| value.node);
                self.branch(condition, value, truthy, falsy);
            }

            _ => self.branch(condition, condition, truthy, falsy),
        }
    }

    fn branch(&mut self, node: NodeIndex, condition: NodeIndex, truthy: Label, falsy: Label) {
        self.schedule([
            Task::Visit(node),
            Task::Exit(Exit::Branch {
                condition,
                truthy,
                falsy,
            }),
        ]);
    }
}
