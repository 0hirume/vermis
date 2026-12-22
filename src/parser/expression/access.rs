use crate::parser::{Parsed, Parser};
use crate::token::{Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeList, TokenIndex, syntax};

impl Parser<'_> {
    /// Parses a name, inserting a missing node on failure.
    pub(in crate::parser) fn name(&mut self) -> NodeIndex {
        if !self.at(TokenKind::Name) {
            return self.missing("expected name");
        }

        let token = self.take();

        self.append_node(token, syntax::Name { token })
    }

    pub(in crate::parser) fn primary(&mut self) -> Parsed {
        let start = self.position();

        let left = if let Some(opening) = self.consume(Symbol::LeftParenthesis) {
            let expression = self.expression();

            let closing = self.expect(Symbol::RightParenthesis, "expected closing expression");

            self.append_node(
                start,
                syntax::Group {
                    opening,
                    expression,
                    closing,
                },
            )
        } else if self.at(TokenKind::Name) {
            self.reference()
        } else {
            return Err("expected expression");
        };

        self.postfix(start, left)
    }

    fn postfix(&mut self, start: TokenIndex, mut left: NodeIndex) -> Parsed {
        loop {
            let position = self.position();

            left = match self.kind {
                TokenKind::Symbol(Symbol::Dot) => self.field(start, left),

                TokenKind::Symbol(Symbol::LeftBracket) => {
                    self.index(start, left, "expected closing index")
                }

                TokenKind::Symbol(Symbol::Colon) => self.method_call(start, left),

                TokenKind::Symbol(Symbol::LeftParenthesis | Symbol::LeftBrace)
                | TokenKind::QuotedString
                | TokenKind::RawString => {
                    let arguments = self.arguments()?;

                    self.append_node(
                        start,
                        syntax::Call {
                            callee: left,
                            arguments,
                        },
                    )
                }

                TokenKind::Symbol(Symbol::LessThan) if self.lookahead_at(Symbol::LessThan) => {
                    let arguments = self.instantiation_arguments();

                    self.append_node(
                        start,
                        syntax::Instantiate {
                            expression: left,
                            arguments,
                        },
                    )
                }

                _ => return Ok(left),
            };

            if self.position() == position {
                return Ok(left);
            }
        }
    }

    /// Parses a dot and the name after it.
    pub(in crate::parser) fn field(&mut self, start: TokenIndex, receiver: NodeIndex) -> NodeIndex {
        let dot = self.take();
        let name = self.name();

        self.append_node(
            start,
            syntax::Field {
                receiver,
                dot,
                name,
            },
        )
    }

    /// Parses a bracketed key, reporting `unclosed` if its closing bracket is absent.
    pub(in crate::parser) fn index(
        &mut self,
        start: TokenIndex,
        receiver: NodeIndex,
        unclosed: &'static str,
    ) -> NodeIndex {
        let opening = self.take();
        let key = self.expression();
        let closing = self.expect(Symbol::RightBracket, unclosed);

        self.append_node(
            start,
            syntax::Index {
                receiver,
                opening,
                key,
                closing,
            },
        )
    }

    fn method_call(&mut self, start: TokenIndex, receiver: NodeIndex) -> NodeIndex {
        let colon = self.take();
        let method = self.name();

        let is_instantiated = self.at(Symbol::LessThan) && self.lookahead_at(Symbol::LessThan);
        let instantiation = is_instantiated.then(|| self.instantiation_arguments());
        let arguments = self.required(Self::arguments);

        self.append_node(
            start,
            syntax::MethodCall {
                receiver,
                colon,
                method,
                instantiation,
                arguments,
            },
        )
    }

    pub(in crate::parser) fn arguments(&mut self) -> Parsed {
        let start = self.position();

        let (opening, values, closing) = match self.kind {
            TokenKind::Symbol(Symbol::LeftParenthesis) => {
                if self.follows_newline() {
                    self.report("ambiguous call across a newline");
                }

                let opening = Some(self.take());

                let values = if self.at(Symbol::RightParenthesis) {
                    NodeList::EMPTY
                } else {
                    self.expressions()
                };

                let closing = self.expect(Symbol::RightParenthesis, "expected closing arguments");

                (opening, values, closing)
            }

            TokenKind::Symbol(Symbol::LeftBrace) => {
                let node = self.required(|parser| parser.nested(|parser| Ok(parser.table())));

                (None, self.single_list(node), None)
            }

            TokenKind::QuotedString | TokenKind::RawString => {
                let node = self.string();

                (None, self.single_list(node), None)
            }

            _ => return Err("expected call arguments"),
        };

        Ok(self.append_node(
            start,
            syntax::Arguments {
                opening,
                values,
                closing,
            },
        ))
    }
}
