use super::{Draft, literal};
use crate::lexer::{Lexemes, lex};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{ListEntry, NodeIndex, NodeKind, NodeList, Tag, TokenIndex};

impl Draft<'_, '_> {
    /// Adds a node of any kind, whose tokens, nodes and lists may be new or original.
    ///
    /// A statement belongs in a [`NodeKind::Block`], also if that is the only one.
    pub fn node(&mut self, kind: NodeKind) -> NodeIndex {
        self.layer.push_node(kind)
    }

    /// Adds a list, with a separator between its nodes if they need one.
    pub fn entries(&mut self, nodes: &[NodeIndex], separator: Option<Symbol>) -> NodeList {
        let separator = separator.map(|separator| self.symbol(separator));

        let entries: Vec<_> = nodes
            .iter()
            .enumerate()
            .map(|(position, node)| ListEntry {
                node: *node,
                separator: separator.filter(|_| position + 1 < nodes.len()),
            })
            .collect();

        self.layer.push_list(&entries)
    }

    /// Adds a token with the given spelling.
    pub fn token(&mut self, kind: TokenKind, text: &[u8]) -> TokenIndex {
        self.layer.push_token(kind, text)
    }

    /// Adds a reserved keyword.
    pub fn keyword(&mut self, keyword: Keyword) -> TokenIndex {
        self.token(keyword.into(), keyword.bytes())
    }

    /// Adds punctuation or an operator.
    pub fn symbol(&mut self, symbol: Symbol) -> TokenIndex {
        self.token(symbol.into(), symbol.bytes())
    }

    /// Adds a name.
    ///
    /// # Panics
    /// Panics if `text` is not an identifier.
    pub fn name(&mut self, text: &str) -> NodeIndex {
        assert!(is_identifier(text.as_bytes()), "{text:?} is not a name");
        let token = self.token(TokenKind::Name, text.as_bytes());

        self.node(NodeKind::Name { token })
    }

    /// Adds a number, or an expression with its value if it is negative or NaN.
    pub fn number(&mut self, value: f64) -> NodeIndex {
        if value.is_nan() {
            let zero = self.number(0.0);

            return self.binary(zero, Symbol::Divide, zero);
        }

        let text = literal::number(value.abs());
        let token = self.token(TokenKind::Number, text.as_bytes());
        let number = self.node(NodeKind::Number { token });

        if value.is_sign_negative() {
            self.unary(Symbol::Subtract, number)
        } else {
            number
        }
    }

    /// Adds a string with the given value.
    pub fn string(&mut self, value: &[u8]) -> NodeIndex {
        let text = literal::string(value);
        let token = self.token(TokenKind::QuotedString, text.as_bytes());

        self.node(NodeKind::String { token })
    }

    /// Adds `true` or `false`.
    pub fn boolean(&mut self, value: bool) -> NodeIndex {
        let token = self.keyword(if value { Keyword::True } else { Keyword::False });

        self.node(NodeKind::Boolean { token })
    }

    /// Adds `nil`.
    pub fn nil(&mut self) -> NodeIndex {
        let token = self.keyword(Keyword::Nil);

        self.node(NodeKind::Nil { token })
    }

    /// Adds parentheses around an expression, which limit it to one value.
    pub fn group(&mut self, expression: NodeIndex) -> NodeIndex {
        let opening = self.symbol(Symbol::LeftParenthesis);
        let closing = Some(self.symbol(Symbol::RightParenthesis));

        self.node(NodeKind::Group {
            opening,
            expression,
            closing,
        })
    }

    /// Adds a unary operation.
    ///
    /// # Panics
    /// Panics if the operator is not a keyword or symbol.
    pub fn unary(&mut self, operator: impl Into<TokenKind>, operand: NodeIndex) -> NodeIndex {
        let operator = self.operator(operator.into());

        self.node(NodeKind::Unary { operator, operand })
    }

    /// Adds a binary operation.
    ///
    /// # Panics
    /// Panics if the operator is not a keyword or symbol.
    pub fn binary(
        &mut self,
        left: NodeIndex,
        operator: impl Into<TokenKind>,
        right: NodeIndex,
    ) -> NodeIndex {
        let operator = self.operator(operator.into());

        self.node(NodeKind::Binary {
            left,
            operator,
            right,
        })
    }

    /// Adds access to a named field.
    ///
    /// # Panics
    /// Panics if `name` is not an identifier.
    pub fn field(&mut self, receiver: NodeIndex, name: &str) -> NodeIndex {
        let dot = self.symbol(Symbol::Dot);
        let name = self.name(name);

        self.node(NodeKind::Field {
            receiver,
            dot,
            name,
        })
    }

    /// Adds access to a computed field.
    pub fn index(&mut self, receiver: NodeIndex, key: NodeIndex) -> NodeIndex {
        let opening = self.symbol(Symbol::LeftBracket);
        let closing = Some(self.symbol(Symbol::RightBracket));

        self.node(NodeKind::Index {
            receiver,
            opening,
            key,
            closing,
        })
    }

    /// Adds a function call.
    pub fn call(&mut self, callee: NodeIndex, arguments: &[NodeIndex]) -> NodeIndex {
        let arguments = self.arguments(arguments);

        self.node(NodeKind::Call { callee, arguments })
    }

    /// Adds a method call.
    ///
    /// # Panics
    /// Panics if `method` is not an identifier.
    pub fn method_call(
        &mut self,
        receiver: NodeIndex,
        method: &str,
        arguments: &[NodeIndex],
    ) -> NodeIndex {
        let colon = self.symbol(Symbol::Colon);
        let method = self.name(method);
        let arguments = self.arguments(arguments);

        self.node(NodeKind::MethodCall {
            receiver,
            colon,
            method,
            instantiation: None,
            arguments,
        })
    }

    /// Adds a function expression without annotations.
    pub fn function(&mut self, parameters: &[NodeIndex], body: NodeIndex) -> NodeIndex {
        let keyword = Some(self.keyword(Keyword::Function));
        let opening = Some(self.symbol(Symbol::LeftParenthesis));
        let parameters = self.bindings(parameters);
        let closing = Some(self.symbol(Symbol::RightParenthesis));
        let end = Some(self.keyword(Keyword::End));

        let parameters = self.node(NodeKind::Parameters {
            opening,
            parameters,
            closing,
        });

        self.node(NodeKind::Function {
            attributes: None,
            prefix: None,
            keyword,
            name: None,
            generics: None,
            parameters,
            returns: None,
            body: Some(body),
            end,
        })
    }

    /// Adds a block of statements.
    pub fn block(&mut self, statements: &[NodeIndex]) -> NodeIndex {
        let statements = self.entries(statements, None);

        self.node(NodeKind::Block { statements })
    }

    /// Adds a `local` statement. Names may be plain or have annotations.
    pub fn local(&mut self, names: &[NodeIndex], values: &[NodeIndex]) -> NodeIndex {
        let keyword = self.keyword(Keyword::Local);
        let bindings = self.bindings(names);
        let assignment = (!values.is_empty()).then(|| self.symbol(Symbol::Assignment));
        let values = self.entries(values, Some(Symbol::Comma));

        self.node(NodeKind::Local {
            keyword,
            bindings,
            assignment,
            values,
        })
    }

    /// Adds an assignment to variables and fields.
    pub fn assignment(&mut self, targets: &[NodeIndex], values: &[NodeIndex]) -> NodeIndex {
        let targets = self.entries(targets, Some(Symbol::Comma));
        let assignment = Some(self.symbol(Symbol::Assignment));
        let values = self.entries(values, Some(Symbol::Comma));

        self.node(NodeKind::Assignment {
            targets,
            assignment,
            values,
        })
    }

    /// Adds a call as a statement.
    pub fn call_statement(&mut self, call: NodeIndex) -> NodeIndex {
        self.node(NodeKind::CallStatement { call })
    }

    /// Adds a `return` statement.
    pub fn return_statement(&mut self, values: &[NodeIndex]) -> NodeIndex {
        let keyword = self.keyword(Keyword::Return);
        let values = self.entries(values, Some(Symbol::Comma));

        self.node(NodeKind::Return { keyword, values })
    }

    fn arguments(&mut self, values: &[NodeIndex]) -> NodeIndex {
        let opening = Some(self.symbol(Symbol::LeftParenthesis));
        let values = self.entries(values, Some(Symbol::Comma));
        let closing = Some(self.symbol(Symbol::RightParenthesis));

        self.node(NodeKind::Arguments {
            opening,
            values,
            closing,
        })
    }

    fn bindings(&mut self, names: &[NodeIndex]) -> NodeList {
        let bindings: Vec<_> = names
            .iter()
            .map(|name| {
                if self.tag(*name) == Tag::Name {
                    self.node(NodeKind::Binding {
                        name: *name,
                        colon: None,
                        annotation: None,
                    })
                } else {
                    *name
                }
            })
            .collect();

        self.entries(&bindings, Some(Symbol::Comma))
    }

    fn operator(&mut self, operator: TokenKind) -> TokenIndex {
        let text = operator.spelling().expect("operators have one spelling");

        self.token(operator, text)
    }
}

fn is_identifier(text: &[u8]) -> bool {
    let Lexemes { tokens, .. } = lex(text);

    tokens[0].kind == TokenKind::Name && tokens[0].bytes(text) == text
}
