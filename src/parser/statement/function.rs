use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{Diagnostic, ListEntry, NodeIndex, NodeKind, NodeList, Tag, TokenIndex, syntax};

/// Role of a function in its enclosing scope.
#[derive(Clone, Copy)]
pub(in crate::parser) enum FunctionRole {
    /// Anonymous function expression.
    Expression,

    /// Assignment to a variable or field.
    Statement,

    /// Local binding visible inside its own body.
    Local {
        /// Whether the binding is constant.
        constant: bool,
    },

    /// Class method.
    Method,

    /// Type function.
    Type,
}

/// Syntax before the signature of a function.
#[derive(Clone, Copy)]
pub(super) struct FunctionHead {
    pub(super) start: TokenIndex,
    pub(super) attributes: Option<NodeIndex>,
    pub(super) prefix: Option<TokenIndex>,
    pub(super) keyword: Option<TokenIndex>,
    pub(super) name: Option<NodeIndex>,
}

impl Parser<'_> {
    pub(super) fn function_name(&mut self) -> NodeIndex {
        let start = self.position();
        let first = self.reference();
        let path = self.separated_from(first, Symbol::Dot, Self::name);
        let colon = self.consume(Symbol::Colon);
        let method = colon.map(|_| self.name());

        self.append_node(
            start,
            syntax::FunctionName {
                path,
                colon,
                method,
            },
        )
    }

    pub(in crate::parser) fn function_expression(&mut self) -> NodeIndex {
        self.required(|parser| {
            parser.nested(|parser| {
                let start = parser.position();

                let attributes = if parser.at_attributes() {
                    Some(parser.attributes())
                } else {
                    None
                };

                let keyword =
                    parser.expect(Keyword::Function, "expected function after attributes");

                parser.function(
                    FunctionHead {
                        start,
                        attributes,
                        prefix: None,
                        keyword,
                        name: None,
                    },
                    FunctionRole::Expression,
                )
            })
        })
    }

    pub(super) fn function(&mut self, head: FunctionHead, role: FunctionRole) -> Parsed {
        self.nested(|parser| {
            let (generics, parameters, returns) = parser.signature(false, false);

            if let Some(name) = head.name {
                match role {
                    FunctionRole::Local { constant } => parser.declare(name, constant),
                    FunctionRole::Statement => parser.reassign_function(name),
                    FunctionRole::Expression | FunctionRole::Method | FunctionRole::Type => {}
                }
            }

            let body = Some(parser.function_body(head.name, parameters, role));
            let end = parser.expect(Keyword::End, "expected end");

            Ok(parser.append_function(head, generics, parameters, returns, body, end))
        })
    }

    fn function_body(
        &mut self,
        name: Option<NodeIndex>,
        parameters: NodeIndex,
        role: FunctionRole,
    ) -> NodeIndex {
        let parameters = match self.node(parameters).kind() {
            NodeKind::Parameters { parameters, .. } => parameters,
            _ => NodeList::EMPTY,
        };

        let last = self.tree.list(parameters).last();
        let is_variadic = last.is_some_and(|entry| self.node(entry.node).tag() == Tag::Variadic);
        let is_type = matches!(role, FunctionRole::Type);
        let scope = self.scopes.enter_function(is_type, is_variadic);

        if name.is_some_and(|name| self.is_method_name(name)) {
            self.scopes.declare(b"self", false);
        }

        self.declare_all(parameters, false);
        let body = self.block(&[Keyword::End]);
        self.scopes.leave_function(scope);

        body
    }

    fn is_method_name(&self, name: NodeIndex) -> bool {
        matches!(
            self.node(name).kind(),
            NodeKind::FunctionName { colon: Some(_), .. }
        )
    }

    /// Parses a function without a body.
    pub(super) fn declared_function(&mut self, head: FunctionHead, is_method: bool) -> NodeIndex {
        let (generics, parameters, returns) = self.signature(true, is_method);

        self.append_function(head, generics, parameters, returns, None, None)
    }

    fn append_function(
        &mut self,
        head: FunctionHead,
        generics: Option<NodeIndex>,
        parameters: NodeIndex,
        returns: Option<NodeIndex>,
        body: Option<NodeIndex>,
        end: Option<TokenIndex>,
    ) -> NodeIndex {
        self.append_node(
            head.start,
            syntax::Function {
                attributes: head.attributes,
                prefix: head.prefix,
                keyword: head.keyword,
                name: head.name,
                generics,
                parameters,
                returns,
                body,
                end,
            },
        )
    }

    fn signature(
        &mut self,
        declaration: bool,
        method: bool,
    ) -> (Option<NodeIndex>, NodeIndex, Option<NodeIndex>) {
        let generics = if self.at(Symbol::LessThan) {
            if declaration && method {
                self.report("extern methods cannot have generic parameters");
            }

            Some(self.generics(false))
        } else {
            None
        };

        let parameters = self.parameters(declaration, method);

        let returns = if matches!(self.kind, TokenKind::Symbol(Symbol::Colon | Symbol::Arrow)) {
            let start = self.position();

            if self.at(Symbol::Arrow) {
                self.report("function return annotations require a colon");
            }

            let colon = self.take();
            let annotation = self.return_annotation();

            Some(self.append_node(start, syntax::Returns { colon, annotation }))
        } else {
            None
        };

        (generics, parameters, returns)
    }

    fn parameters(&mut self, declaration: bool, method: bool) -> NodeIndex {
        self.required(|parser| {
            parser.nested(|parser| Ok(parser.parameter_contents(declaration, method)))
        })
    }

    fn parameter_contents(&mut self, declaration: bool, method: bool) -> NodeIndex {
        let start = self.position();
        let opening = self.expect(Symbol::LeftParenthesis, "expected parameters");
        let mark = self.pending.len();

        if self.at(Symbol::RightParenthesis) {
            if method {
                self.report("method declaration requires a self parameter");
            }
        } else {
            self.parameter_list(declaration, method);
        }

        let closing = self.expect(Symbol::RightParenthesis, "expected closing parameters");
        let parameters = self.finish_list(mark);

        self.append_node(
            start,
            syntax::Parameters {
                opening,
                parameters,
                closing,
            },
        )
    }

    /// Pushes parameters onto the pending stack; a variadic parameter ends the list.
    fn parameter_list(&mut self, declaration: bool, method: bool) {
        let mut is_receiver = method;

        loop {
            if self.at(Symbol::Ellipsis) {
                if is_receiver {
                    self.report("self must be the first method parameter");
                }

                let node = self.variadic_parameter(declaration);

                return self.push_item(node);
            }

            let node = self.binding();

            if is_receiver {
                self.validate_receiver(node);
            } else if declaration {
                self.validate_annotated(node);
            }

            is_receiver = false;
            let separator = self.consume(Symbol::Comma);
            self.pending.push(ListEntry { node, separator });

            if separator.is_none() {
                return;
            }
        }
    }

    fn variadic_parameter(&mut self, declaration: bool) -> NodeIndex {
        let start = self.position();
        let ellipsis = self.take();
        let colon = self.consume(Symbol::Colon);

        let annotation = colon.map(|_| {
            if self.at(TokenKind::Name) && self.lookahead_at(Symbol::Ellipsis) {
                self.pack()
            } else {
                self.annotation()
            }
        });

        if declaration && annotation.is_none() {
            self.report("declaration parameters must be annotated");
        }

        self.append_node(
            start,
            syntax::Variadic {
                ellipsis,
                colon,
                annotation,
            },
        )
    }

    fn validate_receiver(&mut self, binding: NodeIndex) {
        if let NodeKind::Binding {
            name, annotation, ..
        } = self.node(binding).kind()
            && (annotation.is_some() || self.identifier(name) != Some(b"self".as_slice()))
        {
            self.diagnose(Diagnostic {
                span: self.node(binding).span(),
                message: "self must be the unannotated first method parameter",
            });
        }
    }

    fn validate_annotated(&mut self, binding: NodeIndex) {
        if let NodeKind::Binding {
            annotation: None, ..
        } = self.node(binding).kind()
        {
            self.diagnose(Diagnostic {
                span: self.node(binding).span(),
                message: "declaration parameters must be annotated",
            });
        }
    }

    /// Reports a function statement that replaces a constant.
    fn reassign_function(&mut self, name: NodeIndex) {
        if let NodeKind::FunctionName {
            path, colon: None, ..
        } = self.node(name).kind()
            && let [entry] = *self.tree.list(path)
        {
            self.reassign(entry.node);
        }
    }
}
