use std::collections::HashSet;

use crate::parser::Parser;
use crate::tree::{Diagnostic, NodeIndex, NodeKind};

const ALLOWED_METAMETHODS: &[&[u8]] = &[
    b"__init",
    b"__call",
    b"__concat",
    b"__unm",
    b"__add",
    b"__sub",
    b"__mul",
    b"__div",
    b"__mod",
    b"__pow",
    b"__tostring",
    b"__eq",
    b"__lt",
    b"__le",
    b"__iter",
    b"__len",
    b"__idiv",
];

const DISALLOWED_METAMETHODS: &[&[u8]] = &[
    b"__index",
    b"__newindex",
    b"__mode",
    b"__metatable",
    b"__type",
];

const PRIVATE_MEMBER_LIMIT: usize = 255;

/// Names and private member counts seen in one class body.
#[derive(Default)]
pub(super) struct Members<'source> {
    names: HashSet<&'source [u8]>,
    private_fields: usize,
    private_methods: usize,
}

impl<'source> Parser<'source> {
    pub(super) fn validate_member(&mut self, member: NodeIndex, seen: &mut Members<'source>) {
        let (access, name, is_method) = match self.node(member).kind() {
            NodeKind::Property { public, binding } => {
                let NodeKind::Binding { name, .. } = self.node(binding).kind() else {
                    return;
                };

                (Some(public), name, false)
            }

            NodeKind::Function {
                prefix,
                name: Some(name),
                ..
            } => (prefix, name, true),

            _ => return,
        };

        let Some(text) = self.identifier(name) else {
            return;
        };

        let is_private = access.is_some_and(|token| self.text(token) == b"private");

        let naming = naming_error(text, is_private).or_else(|| {
            if is_method {
                metamethod_error(text)
            } else {
                is_reserved(text).then_some("class properties cannot begin with two underscores")
            }
        });

        let span = self.node(name).span();

        if let Some(message) = naming {
            self.diagnose(Diagnostic { span, message });

            if !is_method {
                return;
            }
        }

        if !seen.names.insert(text) {
            self.diagnose(Diagnostic {
                span,
                message: "duplicate class member",
            });
        } else if is_method {
            seen.private_methods += usize::from(is_private);
        } else {
            seen.private_fields += usize::from(is_private);
        }
    }

    pub(super) fn validate_member_counts(&mut self, class: NodeIndex, seen: &Members<'source>) {
        for (count, message) in [
            (
                seen.private_fields,
                "classes cannot have more than 255 private fields",
            ),
            (
                seen.private_methods,
                "classes cannot have more than 255 private methods",
            ),
        ] {
            if count > PRIVATE_MEMBER_LIMIT {
                self.diagnose(Diagnostic {
                    span: self.node(class).span(),
                    message,
                });
            }
        }
    }

    pub(super) fn validate_method_self(&mut self, function: NodeIndex) {
        let NodeKind::Function { parameters, .. } = self.node(function).kind() else {
            return;
        };

        let NodeKind::Parameters { parameters, .. } = self.node(parameters).kind() else {
            return;
        };

        let Some(entry) = self.tree.list(parameters).first() else {
            return;
        };

        let NodeKind::Binding {
            name,
            annotation: Some(annotation),
            ..
        } = self.node(entry.node).kind()
        else {
            return;
        };

        if self.identifier(name) == Some(b"self".as_slice()) {
            self.diagnose(Diagnostic {
                span: self.node(annotation).span(),
                message: "self parameter cannot have a type annotation",
            });
        }
    }
}

/// Returns why a member's name does not fit its access.
fn naming_error(name: &[u8], is_private: bool) -> Option<&'static str> {
    match (is_private, is_reserved(name), name.starts_with(b"_")) {
        (true, true, _) => Some("private class members cannot begin with two underscores"),
        (true, false, false) => Some("private class members must begin with an underscore"),
        (false, false, true) => Some("public class members cannot begin with an underscore"),
        _ => None,
    }
}

/// Returns why a class cannot define a method called `name`.
fn metamethod_error(name: &[u8]) -> Option<&'static str> {
    if DISALLOWED_METAMETHODS.contains(&name) {
        Some("classes cannot define this metamethod")
    } else if is_reserved(name) && !ALLOWED_METAMETHODS.contains(&name) {
        Some("method names beginning with two underscores are reserved")
    } else {
        None
    }
}

fn is_reserved(name: &[u8]) -> bool {
    name.starts_with(b"__")
}
