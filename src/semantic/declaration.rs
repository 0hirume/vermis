use super::resolver::{Resolver, Task};
use super::{Access, Binding, BindingIndex, BindingKind, Space};
use crate::tree::{NodeIndex, NodeKind, NodeList, Tag, TokenIndex};

impl Resolver<'_> {
    pub(super) fn declare(&mut self, node: NodeIndex) {
        match self.tree.node(node).kind() {
            NodeKind::Local {
                bindings, values, ..
            } => self.variables(node, bindings, values, false),

            NodeKind::Constant {
                bindings, values, ..
            } => self.variables(node, bindings, values, true),

            NodeKind::NumericFor { binding, .. } => {
                self.bind(binding, self.binding(node, BindingKind::Loop));
            }

            NodeKind::GenericFor { bindings, .. } => {
                for entry in self.list(bindings) {
                    self.bind(entry.node, self.binding(node, BindingKind::Loop));
                }
            }

            NodeKind::Function {
                name, parameters, ..
            } => self.parameters(node, name, parameters),

            NodeKind::Class { prefix, name, .. } => self.class(node, prefix, name),

            NodeKind::Generic { name, ellipsis, .. } => {
                let kind = if ellipsis.is_some() {
                    BindingKind::Pack
                } else {
                    BindingKind::Generic
                };

                self.bind(name, self.binding(node, kind));
            }

            _ => {}
        }
    }

    fn variables(
        &mut self,
        node: NodeIndex,
        bindings: NodeList,
        values: NodeList,
        is_constant: bool,
    ) {
        let values = self.list(values);

        for (position, entry) in self.list(bindings).iter().enumerate() {
            let binding = Binding {
                value: values.get(position).map(|value| value.node),
                is_constant,
                ..self.binding(node, BindingKind::Variable)
            };

            self.bind(entry.node, binding);
        }
    }

    fn parameters(&mut self, node: NodeIndex, name: Option<NodeIndex>, parameters: NodeIndex) {
        let is_method = name.is_some_and(|name| {
            matches!(
                self.tree.node(name).kind(),
                NodeKind::FunctionName { colon: Some(_), .. }
            )
        });

        if is_method {
            let receiver = self.bind_text(b"self", self.binding(node, BindingKind::Receiver));
            self.semantics.names[node.get()] = Some(receiver);
        }

        let NodeKind::Parameters { parameters, .. } = self.tree.node(parameters).kind() else {
            return;
        };

        for entry in self.list(parameters) {
            if self.tree.node(entry.node).tag() == Tag::Binding {
                self.bind(entry.node, self.binding(node, BindingKind::Parameter));
            }
        }
    }

    fn class(&mut self, node: NodeIndex, prefix: Option<TokenIndex>, name: NodeIndex) {
        let binding = self.binding(node, BindingKind::Class);

        if prefix.is_none() && !binding.is_exported {
            return self.refer(name, Space::Value, Access::Write);
        }

        self.bind(
            name,
            Binding {
                value: Some(node),
                is_constant: binding.is_exported || self.spelling(prefix) == b"const",
                ..binding
            },
        );
    }

    pub(super) fn function_statement(
        &mut self,
        node: NodeIndex,
        name: Option<NodeIndex>,
        prefix: Option<TokenIndex>,
    ) {
        let Some(name) = name else {
            return self.function(node, None);
        };

        if let NodeKind::FunctionName { path, method, .. } = self.tree.node(name).kind() {
            let path = self.list(path);

            let access = if path.len() == 1 && method.is_none() {
                Access::Write
            } else {
                Access::Mutate
            };

            self.refer(path[0].node, Space::Value, access);

            return self.function(node, None);
        }

        match self.spelling(prefix) {
            b"declare" => {
                self.declare_global(name, node);
                self.function(node, None);
            }

            b"type" => self.function(node, None),
            prefix => self.local_function(node, name, prefix == b"const"),
        }
    }

    fn local_function(&mut self, node: NodeIndex, name: NodeIndex, is_constant: bool) {
        let binding = self.binding(node, BindingKind::Function);

        let index = self.bind(
            name,
            Binding {
                value: Some(node),
                is_constant: is_constant || binding.is_exported,
                ..binding
            },
        );

        self.function(node, index);
    }

    pub(super) fn ambient(&mut self, node: NodeIndex, declaration: NodeIndex) {
        match self.tree.node(declaration).kind() {
            NodeKind::Binding { name, .. } => {
                self.declare_global(name, node);
                self.schedule([Task::Visit(declaration)]);
            }

            NodeKind::Class {
                extends, members, ..
            } => {
                if let Some(extends) = extends
                    && let NodeKind::Extends { superclass, .. } = self.tree.node(extends).kind()
                {
                    self.refer(superclass, Space::Type, Access::Inspect);
                }

                let members = self.list(members).iter();
                self.schedule(members.map(|entry| Task::Method(entry.node)));
            }

            _ => {}
        }
    }

    fn declare_global(&mut self, name: NodeIndex, declaration: NodeIndex) {
        let Some(text) = self.identifier(name) else {
            return;
        };

        let index = self.global(name, text, Space::Value);
        self.semantics.names[name.get()] = Some(index);

        self.semantics.bindings[index.get()]
            .declaration
            .get_or_insert(declaration);
    }

    pub(super) fn is_import(&self, index: BindingIndex) -> bool {
        let Some(value) = self.semantics.binding(index).value else {
            return false;
        };

        let NodeKind::Call { callee, .. } = self.tree.node(value).kind() else {
            return false;
        };

        self.semantics.resolve(callee).is_some_and(|callee| {
            let callee = self.semantics.binding(callee);

            callee.kind == BindingKind::Global
                && callee
                    .name
                    .is_some_and(|name| self.tree.text(name) == b"require")
        })
    }
}
