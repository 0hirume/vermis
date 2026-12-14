use super::Parser;
use crate::tree::{Diagnostic, NodeIndex, NodeKind};

/// Local binding visible at the parser's position.
pub(super) struct Local<'source> {
    name: &'source [u8],
    constant: bool,
    depth: usize,
    shadowed: Option<usize>,
}

impl<'source> Parser<'source> {
    /// Brings a name or binding into scope for the rest of the enclosing scope.
    pub(super) fn declare(&mut self, node: NodeIndex, constant: bool) {
        let name = match self.node(node).kind {
            NodeKind::Binding { name, .. } => name,
            _ => node,
        };

        if let Some(name) = self.identifier(name) {
            self.declare_name(name, constant);
        }
    }

    /// Brings a method's implicit `self` parameter into scope.
    pub(super) fn declare_self(&mut self) {
        self.declare_name(b"self", false);
    }

    /// Parses a name that refers to a variable.
    pub(super) fn reference(&mut self) -> NodeIndex {
        let name = self.name();

        if self.type_function_depth > 0
            && self
                .resolve(name)
                .is_some_and(|local| local.depth < self.type_function_depth)
        {
            self.diagnose(Diagnostic {
                span: self.node(name).span,
                message: "type functions cannot reference outer locals",
            });
        }

        name
    }

    /// Reports reassignment of a constant through a referenced name.
    pub(super) fn reassign(&mut self, target: NodeIndex) {
        if self
            .resolve(target)
            .is_some_and(|local| local.constant && local.depth >= self.type_function_depth)
        {
            self.diagnose(Diagnostic {
                span: self.node(target).span,
                message: "constants cannot be reassigned",
            });
        }
    }

    /// Records an exported name, reporting duplicates.
    pub(super) fn export(&mut self, name: NodeIndex) {
        if let Some(text) = self.identifier(name)
            && !self.exports.insert(text)
        {
            self.diagnose(Diagnostic {
                span: self.node(name).span,
                message: "duplicate export",
            });
        }
    }

    /// Reports assignment to a constant or, inside a type function, to an outer local.
    pub(super) fn assign(&mut self, target: NodeIndex) {
        let message = match self.resolve(target) {
            Some(local) if local.depth < self.type_function_depth => {
                "type functions cannot assign to outer locals"
            }

            Some(local) if local.constant => "constants cannot be reassigned",
            _ => return,
        };

        self.diagnose(Diagnostic {
            span: self.node(target).span,
            message,
        });
    }

    /// Removes bindings declared after the scope began, restoring the bindings they shadowed.
    pub(super) fn leave_scope(&mut self, scope: usize) {
        for local in self.locals.drain(scope..).rev() {
            match local.shadowed {
                Some(index) => self.visible.insert(local.name, index),
                None => self.visible.remove(local.name),
            };
        }
    }

    fn declare_name(&mut self, name: &'source [u8], constant: bool) {
        let shadowed = self.visible.insert(name, self.locals.len());

        self.locals.push(Local {
            name,
            constant,
            depth: self.function_depth,
            shadowed,
        });
    }

    fn resolve(&self, name: NodeIndex) -> Option<&Local<'source>> {
        let name = self.identifier(name)?;

        self.visible.get(name).map(|&index| &self.locals[index])
    }

    /// Returns a name node's text.
    pub(super) fn identifier(&self, node: NodeIndex) -> Option<&'source [u8]> {
        match self.node(node).kind {
            NodeKind::Name { token } => Some(self.tokens[token.get()].bytes(self.source)),
            _ => None,
        }
    }
}
