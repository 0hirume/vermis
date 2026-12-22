use super::function::{FunctionHead, FunctionRole};
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{Diagnostic, NodeIndex, NodeKind, NodeList, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn alias_statement(&mut self) -> Parsed {
        let start = self.position();
        let keyword = self.take();

        if self.at(Keyword::Function) {
            let function_keyword = Some(self.take());
            let name = Some(self.name());

            return self.function(
                FunctionHead {
                    start,
                    attributes: None,
                    prefix: Some(keyword),
                    keyword: function_keyword,
                    name,
                },
                FunctionRole::Type,
            );
        }

        let name = self.name();

        let generics = if self.at(Symbol::LessThan) {
            Some(self.generics(true))
        } else {
            None
        };

        let assignment = self.expect(Symbol::Assignment, "expected type definition");

        let annotation = self.annotation();

        Ok(self.append_node(
            start,
            syntax::TypeAlias {
                keyword,
                name,
                generics,
                assignment,
                annotation,
            },
        ))
    }

    pub(super) fn export_statement(&mut self, attributes: Option<NodeIndex>) -> Parsed {
        let start = self.attributed_start(attributes);
        let keyword = self.take();

        let declaration = if attributes.is_none()
            && self.named(b"type")
            && matches!(
                self.lookahead().kind,
                TokenKind::Name | TokenKind::Keyword(Keyword::Function) | TokenKind::EndOfFile
            ) {
            self.alias_statement()?
        } else {
            self.exported_value(keyword, attributes)?
        };

        Ok(self.append_node(
            start,
            syntax::Export {
                attributes,
                keyword,
                declaration,
            },
        ))
    }

    fn exported_value(&mut self, keyword: TokenIndex, attributes: Option<NodeIndex>) -> Parsed {
        let span = self.tree.token(keyword).span();

        if self.block_depth != 1 {
            self.diagnose(Diagnostic {
                span,
                message: "only top-level statements can be exported",
            });
        }

        if self.module_return {
            self.diagnose(Diagnostic {
                span,
                message: "exports cannot be combined with a module return",
            });
        }

        let declaration = self.exported_declaration(attributes)?;
        self.export_names(declaration)?;

        Ok(declaration)
    }

    fn exported_declaration(&mut self, attributes: Option<NodeIndex>) -> Parsed {
        if self.at(Keyword::Function) {
            let start = self.position();
            let keyword = Some(self.take());
            let name = Some(self.name());
            let role = FunctionRole::Local { constant: true };

            self.function(
                FunctionHead {
                    start,
                    attributes: None,
                    prefix: None,
                    keyword,
                    name,
                },
                role,
            )
        } else if attributes.is_some() {
            Err("expected exported function after attributes")
        } else if self.named(b"class") && self.lookahead_at(TokenKind::Name) {
            Ok(self.class_statement(None, None, true))
        } else if self.named(b"open") && self.lookahead_named(b"class") {
            let open = Some(self.take());

            Ok(self.class_statement(None, open, true))
        } else {
            self.statement()
        }
    }

    /// Records the names that a declaration exports, reporting prefixes that forbid it.
    fn export_names(&mut self, declaration: NodeIndex) -> Result<(), &'static str> {
        match self.node(declaration).kind() {
            NodeKind::Local { bindings, .. } | NodeKind::Constant { bindings, .. } => {
                self.export_bindings(bindings);
            }

            NodeKind::Function {
                prefix: Some(prefix),
                ..
            } => match self.text(prefix) {
                b"declare" => return Err("declared functions cannot be exported"),

                b"local" | b"const" => self.diagnose(Diagnostic {
                    span: self.tree.token(prefix).span(),
                    message: "exported functions must not have a local or const prefix",
                }),

                _ => {}
            },

            NodeKind::Class {
                prefix: Some(prefix),
                ..
            } => self.diagnose(Diagnostic {
                span: self.tree.token(prefix).span(),
                message: "exported classes must not have a local or const prefix",
            }),

            NodeKind::Function {
                name: Some(name), ..
            }
            | NodeKind::Class { name, .. } => self.export(name),

            NodeKind::Function { name: None, .. } | NodeKind::Missing => {}
            _ => return Err("expected exportable declaration"),
        }

        Ok(())
    }

    fn export_bindings(&mut self, bindings: NodeList) {
        for index in 0..bindings.len() {
            let binding = self.tree.list(bindings)[index].node;

            if let NodeKind::Binding { name, .. } = self.node(binding).kind() {
                self.export(name);
            }
        }
    }

    pub(super) fn declaration_statement(&mut self, attributes: Option<NodeIndex>) -> Parsed {
        let start = self.attributed_start(attributes);
        let keyword = self.take();

        let external = if self.named(b"extern") {
            Some(self.take())
        } else {
            None
        };

        let declaration = if external.is_some() {
            if attributes.is_some() {
                return Err("expected declared function after attributes");
            }

            if !self.named(b"type") {
                return Err("expected extern type");
            }

            self.extern_type()
        } else if self.at(Keyword::Function) {
            let function_keyword = Some(self.take());
            let name = Some(self.name());

            return Ok(self.declared_function(
                FunctionHead {
                    start,
                    attributes,
                    prefix: Some(keyword),
                    keyword: function_keyword,
                    name,
                },
                false,
            ));
        } else {
            if attributes.is_some() {
                return Err("expected declared function after attributes");
            }

            let binding_start = self.position();
            let name = self.name();
            let colon = self.expect(Symbol::Colon, "expected declared type");
            let annotation = Some(self.declaration_annotation());

            self.append_node(
                binding_start,
                syntax::Binding {
                    name,
                    colon,
                    annotation,
                },
            )
        };

        Ok(self.append_node(
            start,
            syntax::Declaration {
                keyword,
                external,
                declaration,
            },
        ))
    }
}
