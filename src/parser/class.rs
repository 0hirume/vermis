use std::collections::HashSet;

use super::Parser;
use super::statement::FunctionRole;
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{Diagnostic, ListEntry, NodeIndex, NodeKind, TokenIndex};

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
struct Members<'source> {
    names: HashSet<&'source [u8]>,
    private_fields: usize,
    private_methods: usize,
}

impl<'source> Parser<'source> {
    pub(super) fn class_statement(
        &mut self,
        external: bool,
        prefix: Option<TokenIndex>,
        open: Option<TokenIndex>,
        exported: bool,
    ) -> NodeIndex {
        let start = prefix.or(open).unwrap_or_else(|| self.position());
        let keyword = Some(self.take());
        let name = self.name();

        let extends = if self.named(b"extends") {
            let extends_start = self.position();
            let keyword = self.take();

            let superclass = if external {
                self.name()
            } else {
                self.class_reference()
            };

            Some(self.append_node(
                extends_start,
                NodeKind::Extends {
                    keyword,
                    superclass,
                },
            ))
        } else {
            None
        };

        if !external {
            if prefix.is_some() || exported {
                let constant = exported
                    || prefix.is_some_and(|prefix| {
                        self.tokens[prefix.get()].bytes(self.source) == b"const"
                    });

                self.declare(name, constant);
            } else {
                self.assign(name);
            }
        }

        let with = if external {
            if self.named(b"with") {
                Some(self.take())
            } else {
                self.diagnose(self.error("expected with"));

                None
            }
        } else {
            None
        };

        let mut members = Vec::new();
        let mut seen = Members::default();
        let mut indexed = false;

        while !self.at_block_end() {
            let member_start = self.position();
            let node_count = self.nodes.len();
            let list_count = self.lists.len();

            let node = match self.nested(|parser| parser.class_member(external)) {
                Ok(node) => node,

                Err(diagnostic) => {
                    self.nodes.truncate(node_count);
                    self.lists.truncate(list_count);
                    let node = self.missing_at(member_start, "class member", diagnostic);

                    members.push(ListEntry {
                        node,
                        separator: None,
                    });

                    self.recover(
                        member_start,
                        &[
                            TokenKind::Keyword(Keyword::End),
                            TokenKind::Keyword(Keyword::Else),
                            TokenKind::Keyword(Keyword::ElseIf),
                            TokenKind::Keyword(Keyword::Until),
                        ],
                    )
                }
            };

            if matches!(self.node(node).kind, NodeKind::TypeIndexer { .. }) {
                if indexed {
                    self.diagnose(Diagnostic {
                        span: self.node(node).span,
                        message: "extern type has more than one indexer",
                    });
                }

                indexed = true;
            }

            if !external {
                self.validate_member(node, &mut seen);
            }

            let separator = self.consume(TokenKind::Symbol(Symbol::Semicolon));
            members.push(ListEntry { node, separator });

            if self.position() == member_start {
                let token = self.take();
                let node = self.append_node(token, NodeKind::Error);

                members.push(ListEntry {
                    node,
                    separator: None,
                });
            }
        }

        if seen.private_fields > PRIVATE_MEMBER_LIMIT {
            self.diagnose(Diagnostic {
                span: self.node(name).span,
                message: "classes cannot have more than 255 private fields",
            });
        }

        if seen.private_methods > PRIVATE_MEMBER_LIMIT {
            self.diagnose(Diagnostic {
                span: self.node(name).span,
                message: "classes cannot have more than 255 private methods",
            });
        }

        let end = self.expect(TokenKind::Keyword(Keyword::End), "expected end");
        let members = self.append_list(members);

        self.append_node(
            start,
            NodeKind::Class {
                prefix,
                open,
                keyword,
                name,
                extends,
                with,
                members,
                end,
            },
        )
    }

    fn class_member(&mut self, external: bool) -> Result<NodeIndex, Diagnostic> {
        let start = self.position();

        let attributes = if self.at_attributes() {
            if !external {
                return Err(self.error("class method attributes are not allowed"));
            }

            Some(self.attributes())
        } else {
            None
        };

        let public = if !external && (self.named(b"public") || self.named(b"private")) {
            Some(self.take())
        } else {
            None
        };

        if self.at(TokenKind::Keyword(Keyword::Function)) {
            let keyword = Some(self.take());
            let name = Some(self.name());

            let node = if external {
                self.declared_function(start, attributes, None, keyword, name, true)
            } else {
                self.function(start, None, public, keyword, name, FunctionRole::Method)?
            };

            if !external {
                self.validate_method_self(node);
            }

            Ok(node)
        } else if attributes.is_some() {
            Err(self.error("expected method after attributes"))
        } else if let Some(public) = public {
            let binding = self.binding(false);

            Ok(self.append_node(start, NodeKind::Property { public, binding }))
        } else if external {
            Ok(self.type_field(false))
        } else {
            Err(self.error("expected class member"))
        }
    }

    fn validate_member(&mut self, member: NodeIndex, seen: &mut Members<'source>) {
        let (access, name, method) = match self.node(member).kind {
            NodeKind::Property { public, binding } => {
                let NodeKind::Binding { name, .. } = self.node(binding).kind else {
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

        let span = self.node(name).span;

        let private =
            access.is_some_and(|token| self.tokens[token.get()].bytes(self.source) == b"private");

        let reserved = text.starts_with(b"__");

        let naming = if private {
            if reserved {
                Some("private class members cannot begin with two underscores")
            } else if text.starts_with(b"_") {
                None
            } else {
                Some("private class members must begin with an underscore")
            }
        } else if text.starts_with(b"_") && !reserved {
            Some("public class members cannot begin with an underscore")
        } else {
            None
        };

        let message = if method {
            let message = naming.or_else(|| {
                if !reserved {
                    None
                } else if DISALLOWED_METAMETHODS.contains(&text) {
                    Some("classes cannot define this metamethod")
                } else if ALLOWED_METAMETHODS.contains(&text) {
                    None
                } else {
                    Some("method names beginning with two underscores are reserved")
                }
            });

            if let Some(message) = message {
                self.diagnose(Diagnostic { span, message });
            }

            if seen.names.insert(text) {
                seen.private_methods += usize::from(private);

                None
            } else {
                Some("duplicate class member")
            }
        } else if naming.is_some() {
            naming
        } else if reserved {
            Some("class properties cannot begin with two underscores")
        } else if seen.names.insert(text) {
            seen.private_fields += usize::from(private);

            None
        } else {
            Some("duplicate class member")
        };

        if let Some(message) = message {
            self.diagnose(Diagnostic { span, message });
        }
    }

    fn validate_method_self(&mut self, function: NodeIndex) {
        let NodeKind::Function { parameters, .. } = self.node(function).kind else {
            return;
        };

        let NodeKind::Parameters { ref parameters, .. } = self.node(parameters).kind else {
            return;
        };

        let Some(entry) = self.lists[parameters.0.clone()].first() else {
            return;
        };

        let NodeKind::Binding {
            name,
            annotation: Some(annotation),
            ..
        } = self.node(entry.node).kind
        else {
            return;
        };

        if matches!(self.node(name).kind, NodeKind::Name { token } if self.tokens[token.get()].bytes(self.source) == b"self")
        {
            self.diagnose(Diagnostic {
                span: self.node(annotation).span,
                message: "self parameter cannot have a type annotation",
            });
        }
    }

    fn class_reference(&mut self) -> NodeIndex {
        let start = self.position();
        let mut receiver = self.reference();

        loop {
            if let Some(dot) = self.consume(TokenKind::Symbol(Symbol::Dot)) {
                let name = self.name();

                receiver = self.append_node(
                    start,
                    NodeKind::Field {
                        receiver,
                        dot,
                        name,
                    },
                );
            } else if let Some(opening) = self.consume(TokenKind::Symbol(Symbol::LeftBracket)) {
                let key = self.expression();

                let closing = self.expect(
                    TokenKind::Symbol(Symbol::RightBracket),
                    "expected closing superclass index",
                );

                receiver = self.append_node(
                    start,
                    NodeKind::Index {
                        receiver,
                        opening,
                        key,
                        closing,
                    },
                );
            } else {
                break;
            }
        }

        receiver
    }
}
