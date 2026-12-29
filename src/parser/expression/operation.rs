use crate::parser::literal::is_valid_number;
use crate::parser::recovery::EXPRESSION_NESTING_LIMIT;
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeList, syntax};

pub(crate) const UNARY_PRIORITY: u8 = 8;

impl Parser<'_> {
    /// Parses an expression, recovering missing operands.
    pub(in crate::parser) fn expression(&mut self) -> NodeIndex {
        self.subexpression(0)
    }

    pub(in crate::parser) fn expressions(&mut self) -> NodeList {
        self.separated(Symbol::Comma, Self::expression)
    }

    fn subexpression(&mut self, minimum: u8) -> NodeIndex {
        self.required(|parser| {
            parser.nested_within(EXPRESSION_NESTING_LIMIT, |parser| parser.binary(minimum))
        })
    }

    fn binary(&mut self, minimum: u8) -> Parsed {
        let start = self.position();

        let mut left = match self.kind {
            TokenKind::Symbol(Symbol::Subtract | Symbol::Length)
            | TokenKind::Keyword(Keyword::Not) => {
                let operator = self.take();
                let operand = self.subexpression(UNARY_PRIORITY);

                self.append_node(start, syntax::Unary { operator, operand })
            }

            _ => {
                let expression = self.atom()?;

                if let Some(operator) = self.consume(Symbol::DoubleColon) {
                    let annotation = self.annotation();

                    self.append_node(
                        start,
                        syntax::Assertion {
                            expression,
                            operator,
                            annotation,
                        },
                    )
                } else {
                    expression
                }
            }
        };

        while let Some((priority, right_priority)) = priority(self.kind) {
            if priority <= minimum {
                break;
            }

            let operator = self.take();
            let right = self.subexpression(right_priority);

            left = self.append_node(
                start,
                syntax::Binary {
                    left,
                    operator,
                    right,
                },
            );
        }

        Ok(left)
    }

    fn atom(&mut self) -> Parsed {
        let start = self.position();

        let node = match self.kind {
            TokenKind::Number => {
                if !is_valid_number(self.current().bytes(self.tree.source)) {
                    self.report("malformed number");
                }

                let token = self.take();

                self.append_node(start, syntax::Number { token })
            }

            TokenKind::QuotedString | TokenKind::RawString => self.string(),

            TokenKind::InterpolatedStringStart
            | TokenKind::InterpolatedStringSimple
            | TokenKind::InvalidInterpolationDoubleBrace => self.interpolation(),

            TokenKind::Keyword(Keyword::Nil) => {
                let token = self.take();

                self.append_node(start, syntax::Nil { token })
            }

            TokenKind::Keyword(Keyword::True | Keyword::False) => {
                let token = self.take();

                self.append_node(start, syntax::Boolean { token })
            }

            TokenKind::Symbol(Symbol::Ellipsis) => {
                if !self.scopes.function.is_variadic {
                    self.report("function has no variadic parameter");
                }

                let ellipsis = self.take();

                self.append_node(
                    start,
                    syntax::Variadic {
                        ellipsis,
                        colon: None,
                        annotation: None,
                    },
                )
            }

            TokenKind::Keyword(Keyword::Function)
            | TokenKind::Attribute
            | TokenKind::Symbol(Symbol::AttributeOpen) => self.function_expression(),

            TokenKind::Keyword(Keyword::If) => self.conditional(),
            TokenKind::Symbol(Symbol::LeftBrace) => self.table(),

            TokenKind::MalformedString
            | TokenKind::MalformedComment
            | TokenKind::InvalidUnicode
            | TokenKind::InvalidCharacter { .. } => {
                self.report("expected expression");
                self.take();

                self.append_node(start, syntax::Error {})
            }

            _ => return self.primary(),
        };

        Ok(node)
    }

    fn conditional(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let scope = self.scopes.enter();
        let condition = self.condition();
        let then = self.expect(Keyword::Then, "expected then");
        let truthy = self.expression();
        self.scopes.leave(scope);

        let (else_keyword, falsy) = if self.at(Keyword::ElseIf) {
            let falsy = self.required(|parser| parser.nested(|parser| Ok(parser.conditional())));

            (None, falsy)
        } else {
            let else_keyword = self.expect(Keyword::Else, "expected else");

            (else_keyword, self.expression())
        };

        self.append_node(
            start,
            syntax::Conditional {
                keyword,
                condition,
                then,
                truthy,
                else_keyword,
                falsy,
            },
        )
    }
}

pub(crate) fn priority(kind: TokenKind) -> Option<(u8, u8)> {
    Some(match kind {
        TokenKind::Keyword(Keyword::Or) => (1, 1),
        TokenKind::Keyword(Keyword::And) => (2, 2),

        TokenKind::Symbol(
            Symbol::Equal
            | Symbol::NotEqual
            | Symbol::LessThan
            | Symbol::LessThanOrEqual
            | Symbol::GreaterThan
            | Symbol::GreaterThanOrEqual,
        ) => (3, 3),

        TokenKind::Symbol(Symbol::Concatenate) => (5, 4),
        TokenKind::Symbol(Symbol::Add | Symbol::Subtract) => (6, 6),

        TokenKind::Symbol(
            Symbol::Multiply | Symbol::Divide | Symbol::FloorDivide | Symbol::Modulo,
        ) => (7, 7),

        TokenKind::Symbol(Symbol::Power) => (10, 9),
        _ => return None,
    })
}
