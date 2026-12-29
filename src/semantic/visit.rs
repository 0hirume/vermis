use super::resolver::{Resolver, Task};
use super::{Access, BindingKind, Space};
use crate::tree::{ListEntry, NodeIndex, NodeKind, NodeList, Tag};

impl Resolver<'_> {
    pub(super) fn visit(&mut self, node: NodeIndex) {
        let tree = self.tree;
        let visit = |entry: &ListEntry| Task::Visit(entry.node);

        match tree.node(node).kind() {
            NodeKind::Name { .. } => self.refer(node, Space::Value, Access::Read),

            NodeKind::Block { statements } => {
                self.hoist(statements);
                self.schedule(tree.list(statements).iter().map(visit));
            }

            NodeKind::Branch { .. }
            | NodeKind::Else { .. }
            | NodeKind::While { .. }
            | NodeKind::Repeat { .. }
            | NodeKind::Do { .. }
            | NodeKind::TypeFunction { .. } => {
                self.enter(node);
                self.descend(node);
            }

            NodeKind::Conditional {
                condition,
                truthy,
                falsy,
                ..
            } => {
                self.schedule([Task::Visit(falsy)]);

                if matches!(tree.node(condition).tag(), Tag::Local | Tag::Constant) {
                    self.enter(node);
                }

                self.schedule([Task::Visit(condition), Task::Visit(truthy)]);
            }

            NodeKind::NumericFor {
                binding,
                start,
                end,
                step,
                body,
                ..
            } => {
                self.enter(node);

                let range = [binding, start, end].into_iter().chain(step);
                let body = [Task::Declare(node), Task::Visit(body)];
                self.schedule(range.map(Task::Visit).chain(body));
            }

            NodeKind::GenericFor {
                bindings,
                values,
                body,
                ..
            } => {
                self.enter(node);

                let bindings = tree.list(bindings).iter().map(visit);
                let values = tree.list(values).iter().map(visit);
                let body = [Task::Declare(node), Task::Visit(body)];
                self.schedule(bindings.chain(values).chain(body));
            }

            NodeKind::Local {
                bindings, values, ..
            }
            | NodeKind::Constant {
                bindings, values, ..
            } => {
                let bindings = tree.list(bindings).iter().map(visit);
                let values = tree.list(values).iter().map(visit);
                self.schedule(bindings.chain(values).chain([Task::Declare(node)]));
            }

            NodeKind::Assignment {
                targets, values, ..
            } => {
                let targets = tree
                    .list(targets)
                    .iter()
                    .map(|entry| Task::Assign(entry.node, Access::Write));

                self.schedule(targets.chain(tree.list(values).iter().map(visit)));
            }

            NodeKind::CompoundAssignment { target, value, .. } => {
                self.schedule([Task::Assign(target, Access::Update), Task::Visit(value)]);
            }

            NodeKind::Export { declaration, .. } => {
                self.exported = Some(declaration);
                self.schedule([Task::Visit(declaration)]);
            }

            NodeKind::Function { name, prefix, .. } => self.function_statement(node, name, prefix),

            NodeKind::Class {
                extends, members, ..
            } => {
                let extends = extends.into_iter().map(Task::Visit);
                let members = tree.list(members).iter();
                let members = members.map(|entry| Task::Method(entry.node));
                self.schedule(extends.chain([Task::Declare(node)]).chain(members));
            }

            NodeKind::Declaration { declaration, .. } => self.ambient(node, declaration),

            NodeKind::TypeAlias {
                generics,
                annotation,
                ..
            } => {
                self.enter(node);
                self.schedule(generics.into_iter().chain([annotation]).map(Task::Visit));
            }

            NodeKind::Generic { default, .. } => {
                let default = default.into_iter().map(Task::Visit);
                self.schedule(default.chain([Task::Declare(node)]));
            }

            NodeKind::Field { receiver, .. } => self.schedule([Task::Visit(receiver)]),

            NodeKind::MethodCall {
                receiver,
                instantiation,
                arguments,
                ..
            } => {
                let children = [receiver].into_iter().chain(instantiation);
                self.schedule(children.chain([arguments]).map(Task::Visit));
            }

            NodeKind::TableField {
                opening,
                key,
                value,
                ..
            } => {
                let key = key.filter(|_| opening.is_some());
                self.schedule(key.into_iter().chain([value]).map(Task::Visit));
            }

            NodeKind::Binding { annotation, .. } | NodeKind::Variadic { annotation, .. } => {
                self.schedule(annotation.map(Task::Visit));
            }

            NodeKind::TypeField { annotation, .. } | NodeKind::TypeParameter { annotation, .. } => {
                self.schedule([Task::Visit(annotation)]);
            }

            NodeKind::TypeName {
                namespace,
                name,
                arguments,
                ..
            } => {
                match namespace {
                    Some(namespace) => self.namespace(namespace),
                    None => self.refer(name, Space::Type, Access::Inspect),
                }

                self.schedule(arguments.map(Task::Visit));
            }

            NodeKind::GenericPack { name, .. } => self.refer(name, Space::Type, Access::Inspect),
            NodeKind::TypeOf { expression, .. } => self.inspect(expression),
            NodeKind::Attributes { .. } => {}
            _ => self.descend(node),
        }
    }

    fn hoist(&mut self, statements: NodeList) {
        for entry in self.list(statements) {
            let mut statement = entry.node;

            if let NodeKind::Export { declaration, .. } = self.tree.node(statement).kind() {
                self.exported = Some(declaration);
                statement = declaration;
            }

            let (name, kind) = match self.tree.node(statement).kind() {
                NodeKind::TypeAlias { name, .. } => (name, BindingKind::Alias),
                NodeKind::Class { name, .. } => (name, BindingKind::Instance),

                NodeKind::Function {
                    name: Some(name),
                    prefix,
                    ..
                } if self.spelling(prefix) == b"type" => (name, BindingKind::TypeFunction),

                NodeKind::Declaration { declaration, .. } => {
                    match self.tree.node(declaration).kind() {
                        NodeKind::Class { name, .. } => (name, BindingKind::Extern),
                        _ => continue,
                    }
                }

                _ => continue,
            };

            self.bind(name, self.binding(statement, kind));
        }
    }

    pub(super) fn assign(&mut self, target: NodeIndex, access: Access) {
        match self.tree.node(target).kind() {
            NodeKind::Name { .. } => self.refer(target, Space::Value, access),

            NodeKind::Field { receiver, .. } => {
                self.schedule([Task::Assign(receiver, Access::Mutate)]);
            }

            NodeKind::Index { receiver, key, .. } => {
                self.schedule([Task::Assign(receiver, Access::Mutate), Task::Visit(key)]);
            }

            NodeKind::Group { expression, .. } => {
                self.schedule([Task::Assign(expression, access)]);
            }

            NodeKind::Assertion {
                expression,
                annotation,
                ..
            } => self.schedule([Task::Assign(expression, access), Task::Visit(annotation)]),

            _ => self.visit(target),
        }
    }

    fn namespace(&mut self, node: NodeIndex) {
        let Some(name) = self.identifier(node) else {
            return;
        };

        match self.locals.resolve(name, |index| self.is_import(*index)) {
            Some(index) => self.record(node, *index, Access::Inspect),
            None => self.refer(node, Space::Type, Access::Inspect),
        }
    }
}
