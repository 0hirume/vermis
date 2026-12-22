use crate::parser::Parser;
use crate::token::{Symbol, TokenKind};
use crate::tree::{Diagnostic, NodeIndex, NodeKind, NodeList, Tag, TokenIndex, syntax};

const ATTRIBUTES: &[&[u8]] = &[b"checked", b"native", b"deprecated", b"noinline"];

impl<'source> Parser<'source> {
    pub(in crate::parser) fn attributes(&mut self) -> NodeIndex {
        let start = self.position();
        let mark = self.pending.len();
        let mut seen = Vec::new();

        while self.at_attributes() {
            let node = if self.at(TokenKind::Attribute) {
                self.plain_attribute(&mut seen)
            } else {
                self.attribute_group(&mut seen)
            };

            self.push_item(node);
        }

        let attributes = self.finish_list(mark);

        self.append_node(start, syntax::Attributes { attributes })
    }

    fn plain_attribute(&mut self, seen: &mut Vec<&'source [u8]>) -> NodeIndex {
        let token = self.take();
        let name = self.append_node(token, syntax::Name { token });

        let node = self.append_node(
            token,
            syntax::Attribute {
                name,
                arguments: None,
            },
        );

        self.validate_attribute(node, seen);

        node
    }

    fn attribute_group(&mut self, seen: &mut Vec<&'source [u8]>) -> NodeIndex {
        let start = self.position();
        let opening = self.take();

        let attributes = self.separated(Symbol::Comma, |parser| {
            let node = parser.attribute();
            parser.validate_attribute(node, seen);

            node
        });

        let closing = self.expect(Symbol::RightBracket, "expected closing attributes");

        self.append_node(
            start,
            syntax::AttributeGroup {
                opening,
                attributes,
                closing,
            },
        )
    }

    fn attribute(&mut self) -> NodeIndex {
        let start = self.position();
        let name = self.name();

        let has_arguments = matches!(
            self.kind,
            TokenKind::Symbol(Symbol::LeftParenthesis | Symbol::LeftBrace)
                | TokenKind::QuotedString
                | TokenKind::RawString
        );

        let arguments = has_arguments.then(|| self.required(Self::arguments));

        self.append_node(start, syntax::Attribute { name, arguments })
    }

    /// Returns where a declaration starts, including its leading attributes.
    pub(in crate::parser) fn attributed_start(&self, attributes: Option<NodeIndex>) -> TokenIndex {
        attributes.map_or_else(|| self.position(), |node| self.node(node).tokens().start)
    }

    pub(super) fn at_attributes(&self) -> bool {
        matches!(
            self.kind,
            TokenKind::Attribute | TokenKind::Symbol(Symbol::AttributeOpen)
        )
    }

    fn validate_attribute(&mut self, attribute: NodeIndex, seen: &mut Vec<&'source [u8]>) {
        let NodeKind::Attribute { name, arguments } = self.node(attribute).kind() else {
            return;
        };

        let NodeKind::Name { token } = self.node(name).kind() else {
            return;
        };

        let token = self.tree.token(token);
        let text = token.bytes(self.tree.source);

        let text = if token.kind == TokenKind::Attribute {
            &text[1..]
        } else {
            text
        };

        let span = self.node(name).span();

        let values = match arguments.map(|arguments| self.node(arguments).kind()) {
            Some(NodeKind::Arguments { values, .. }) => values,
            _ => NodeList::EMPTY,
        };

        for index in 0..values.len() {
            if !self.is_literal(self.tree.list(values)[index].node) {
                self.diagnose(Diagnostic {
                    span: arguments.map_or(span, |arguments| self.node(arguments).span()),
                    message: "attribute arguments must be literals",
                });
            }
        }

        let error = if text.is_empty() {
            Some("attribute name is missing")
        } else if !ATTRIBUTES.contains(&text) {
            Some("unknown attribute")
        } else if seen.contains(&text) {
            Some("duplicate attribute")
        } else {
            None
        };

        if let Some(message) = error {
            self.diagnose(Diagnostic { span, message });
        }

        seen.push(text);

        if text == b"deprecated" {
            self.validate_deprecated(name, values);
        }
    }

    fn validate_deprecated(&mut self, name: NodeIndex, values: NodeList) {
        let value = match *self.tree.list(values) {
            [] => return,
            [entry] => entry.node,

            _ => {
                self.diagnose(Diagnostic {
                    span: self.node(name).span(),
                    message: "deprecated takes at most one argument",
                });

                return;
            }
        };

        let NodeKind::Table { fields, .. } = self.node(value).kind() else {
            self.diagnose(Diagnostic {
                span: self.node(value).span(),
                message: "deprecated argument must be a table",
            });

            return;
        };

        for index in 0..fields.len() {
            let field = self.tree.list(fields)[index].node;

            if let Some(diagnostic) = self.deprecated_field_error(field) {
                self.diagnose(diagnostic);
            }
        }
    }

    fn deprecated_field_error(&self, field: NodeIndex) -> Option<Diagnostic> {
        let NodeKind::TableField {
            opening,
            key,
            value,
            ..
        } = self.node(field).kind()
        else {
            return None;
        };

        let key = key.filter(|_| opening.is_none());

        let is_known = key
            .and_then(|key| self.identifier(key))
            .is_some_and(|key| key == b"use" || key == b"reason");

        if !is_known {
            return Some(Diagnostic {
                span: self.node(key.unwrap_or(value)).span(),
                message: "deprecated accepts only use and reason",
            });
        }

        let is_string = matches!(self.node(value).tag(), Tag::String);

        (!is_string).then(|| Diagnostic {
            span: self.node(value).span(),
            message: "deprecated use and reason must be strings",
        })
    }

    fn is_literal(&self, node: NodeIndex) -> bool {
        match self.node(node).kind() {
            NodeKind::Nil { .. }
            | NodeKind::Boolean { .. }
            | NodeKind::Number { .. }
            | NodeKind::String { .. } => true,

            NodeKind::Table { fields, .. } => self.tree.list(fields).iter().all(|entry| {
                matches!(
                    self.node(entry.node).kind(),
                    NodeKind::TableField {
                        opening: None,
                        value,
                        ..
                    } if self.is_literal(value)
                )
            }),

            _ => false,
        }
    }
}
