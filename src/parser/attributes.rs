use std::ops::Range;

use super::Parser;
use crate::token::{Symbol, TokenKind};
use crate::tree::{Diagnostic, ListEntry, NodeIndex, NodeKind};

const ATTRIBUTES: &[&[u8]] = &[b"checked", b"native", b"deprecated", b"noinline"];

impl<'source> Parser<'source> {
    pub(super) fn attributes(&mut self) -> NodeIndex {
        let start = self.position();
        let mut attributes = Vec::new();
        let mut seen = Vec::new();

        while self.at_attributes() {
            let attribute_start = self.position();

            let node = if self.at(TokenKind::Attribute) {
                let token = self.take();
                let name = self.append_node(attribute_start, NodeKind::Name { token });

                let node = self.append_node(
                    attribute_start,
                    NodeKind::Attribute {
                        name,
                        arguments: None,
                    },
                );

                self.validate_attribute(node, &mut seen);

                node
            } else {
                let opening = self.take();
                let mut entries = Vec::new();

                loop {
                    let entry_start = self.position();
                    let name = self.name();

                    let arguments = if matches!(
                        self.current().kind,
                        TokenKind::Symbol(Symbol::LeftParenthesis | Symbol::LeftBrace)
                            | TokenKind::QuotedString
                            | TokenKind::RawString
                    ) {
                        Some(self.required("arguments", Self::arguments))
                    } else {
                        None
                    };

                    let node =
                        self.append_node(entry_start, NodeKind::Attribute { name, arguments });

                    self.validate_attribute(node, &mut seen);

                    let separator = self.consume(TokenKind::Symbol(Symbol::Comma));
                    entries.push(ListEntry { node, separator });

                    if separator.is_none() {
                        break;
                    }
                }

                let closing = self.expect(
                    TokenKind::Symbol(Symbol::RightBracket),
                    "expected closing attributes",
                );

                let attributes = self.append_list(entries);

                self.append_node(
                    attribute_start,
                    NodeKind::AttributeGroup {
                        opening,
                        attributes,
                        closing,
                    },
                )
            };

            attributes.push(ListEntry {
                node,
                separator: None,
            });
        }

        let attributes = self.append_list(attributes);

        self.append_node(start, NodeKind::Attributes { attributes })
    }

    pub(super) fn at_attributes(&self) -> bool {
        matches!(
            self.current().kind,
            TokenKind::Attribute | TokenKind::Symbol(Symbol::AttributeOpen)
        )
    }

    fn validate_attribute(&mut self, attribute: NodeIndex, seen: &mut Vec<&'source [u8]>) {
        let NodeKind::Attribute { name, arguments } = self.node(attribute).kind else {
            return;
        };

        let NodeKind::Name { token } = self.node(name).kind else {
            return;
        };

        let token = self.tokens[token.get()];
        let text = token.bytes(self.source);

        let text = if token.kind == TokenKind::Attribute {
            &text[1..]
        } else {
            text
        };

        let span = self.node(name).span;

        let values = arguments.map_or(0..0, |arguments| match self.node(arguments).kind {
            NodeKind::Arguments { ref values, .. } => values.0.clone(),
            _ => 0..0,
        });

        for index in values.clone() {
            if !self.is_literal(self.lists[index].node) {
                self.diagnose(Diagnostic {
                    span: arguments.map_or(span, |arguments| self.node(arguments).span),
                    message: "attribute arguments must be literals",
                });
            }
        }

        let message = if text.is_empty() {
            "attribute name is missing"
        } else if !ATTRIBUTES.contains(&text) {
            "unknown attribute"
        } else {
            if seen.contains(&text) {
                self.diagnose(Diagnostic {
                    span,
                    message: "duplicate attribute",
                });
            }

            seen.push(text);

            if text == b"deprecated" {
                self.validate_deprecated(name, values);
            }

            return;
        };

        self.diagnose(Diagnostic { span, message });
    }

    fn validate_deprecated(&mut self, name: NodeIndex, values: Range<usize>) {
        let value = match values.len() {
            0 => return,
            1 => self.lists[values.start].node,

            _ => {
                self.diagnose(Diagnostic {
                    span: self.node(name).span,
                    message: "deprecated takes at most one argument",
                });

                return;
            }
        };

        let NodeKind::Table { ref fields, .. } = self.node(value).kind else {
            self.diagnose(Diagnostic {
                span: self.node(value).span,
                message: "deprecated argument must be a table",
            });

            return;
        };

        for index in fields.0.clone() {
            let NodeKind::TableField {
                opening,
                key,
                value,
                ..
            } = self.node(self.lists[index].node).kind
            else {
                continue;
            };

            let message = match (opening, key) {
                (None, Some(key))
                    if self
                        .identifier(key)
                        .is_some_and(|key| key == b"use" || key == b"reason") =>
                {
                    if matches!(self.node(value).kind, NodeKind::String { .. }) {
                        continue;
                    }

                    Diagnostic {
                        span: self.node(value).span,
                        message: "deprecated use and reason must be strings",
                    }
                }

                (None, Some(key)) => Diagnostic {
                    span: self.node(key).span,
                    message: "deprecated accepts only use and reason",
                },

                _ => Diagnostic {
                    span: self.node(value).span,
                    message: "deprecated accepts only use and reason",
                },
            };

            self.diagnose(message);
        }
    }

    fn is_literal(&self, node: NodeIndex) -> bool {
        match self.node(node).kind {
            NodeKind::Nil { .. }
            | NodeKind::Boolean { .. }
            | NodeKind::Number { .. }
            | NodeKind::String { .. } => true,

            NodeKind::Table { ref fields, .. } => {
                self.lists[fields.0.clone()].iter().all(|entry| {
                    matches!(
                        self.node(entry.node).kind,
                        NodeKind::TableField {
                            opening: None,
                            value,
                            ..
                        } if self.is_literal(value)
                    )
                })
            }

            _ => false,
        }
    }
}
