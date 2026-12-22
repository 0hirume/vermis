use super::assignment::is_compound_assignment;
use super::function::{FunctionHead, FunctionRole};
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::syntax;

impl Parser<'_> {
    pub(in crate::parser) fn statement(&mut self) -> Parsed {
        self.nested(Self::statement_contents)
    }

    fn statement_contents(&mut self) -> Parsed {
        match self.kind {
            TokenKind::Keyword(Keyword::Local) => self.local(false, None),

            TokenKind::Keyword(Keyword::Function) => {
                let start = self.position();
                let keyword = Some(self.take());
                let name = Some(self.function_name());

                self.function(
                    FunctionHead {
                        start,
                        attributes: None,
                        prefix: None,
                        keyword,
                        name,
                    },
                    FunctionRole::Statement,
                )
            }

            TokenKind::Attribute | TokenKind::Symbol(Symbol::AttributeOpen) => {
                self.attributed_statement()
            }

            TokenKind::Keyword(Keyword::If) => Ok(self.if_statement()),
            TokenKind::Keyword(Keyword::While) => Ok(self.while_statement()),
            TokenKind::Keyword(Keyword::Repeat) => Ok(self.repeat_statement()),
            TokenKind::Keyword(Keyword::Do) => Ok(self.do_statement()),
            TokenKind::Keyword(Keyword::For) => Ok(self.for_statement()),
            TokenKind::Keyword(Keyword::Return) => Ok(self.return_statement()),

            TokenKind::Keyword(Keyword::Break) => {
                let keyword = self.loop_exit("break statement must be inside a loop");

                Ok(self.append_node(keyword, syntax::Break { keyword }))
            }

            TokenKind::Name => self.contextual_statement(),
            _ => self.assignment_statement(),
        }
    }

    fn attributed_statement(&mut self) -> Parsed {
        let start = self.position();
        let attributes = Some(self.attributes());

        if self.named(b"export") {
            self.export_statement(attributes)
        } else if self.named(b"declare") {
            self.declaration_statement(attributes)
        } else if self.at(Keyword::Local) {
            if !self.lookahead_at(Keyword::Function) {
                return Err("expected function after attributes");
            }

            self.local(false, attributes)
        } else if self.named(b"const") {
            if !self.lookahead_at(Keyword::Function) {
                return Err("expected function after attributes");
            }

            self.local(true, attributes)
        } else if self.at(Keyword::Function) || self.at(TokenKind::EndOfFile) {
            let keyword = self.expect(
                Keyword::Function,
                "expected function declaration after attributes",
            );

            let name = Some(self.function_name());

            self.function(
                FunctionHead {
                    start,
                    attributes,
                    prefix: None,
                    keyword,
                    name,
                },
                FunctionRole::Statement,
            )
        } else {
            Err("expected function declaration after attributes")
        }
    }

    fn contextual_statement(&mut self) -> Parsed {
        let next = self.lookahead().kind;

        let declaration = matches!(
            next,
            TokenKind::Name | TokenKind::Keyword(Keyword::Function) | TokenKind::EndOfFile
        );

        if self.named(b"const") && declaration {
            self.local(true, None)
        } else if self.named(b"type") && declaration {
            self.alias_statement()
        } else if self.named(b"declare") && declaration {
            self.declaration_statement(None)
        } else if self.named(b"export")
            && matches!(
                next,
                TokenKind::Name
                    | TokenKind::Keyword(Keyword::Local | Keyword::Function)
                    | TokenKind::EndOfFile
            )
        {
            self.export_statement(None)
        } else if self.named(b"class") && matches!(next, TokenKind::Name | TokenKind::EndOfFile) {
            Ok(self.class_statement(None, None, false))
        } else if self.named(b"open") && matches!(next, TokenKind::Name | TokenKind::EndOfFile) {
            let open = Some(self.take());

            if !self.named(b"class") {
                return Err("expected class after open");
            }

            Ok(self.class_statement(None, open, false))
        } else if self.named(b"continue") && !continues_expression(next) {
            let keyword = self.loop_exit("continue statement must be inside a loop");

            Ok(self.append_node(keyword, syntax::Continue { keyword }))
        } else {
            self.assignment_statement()
        }
    }
}

/// Whether a token after `continue` makes it a variable.
fn continues_expression(kind: TokenKind) -> bool {
    is_compound_assignment(kind)
        || matches!(
            kind,
            TokenKind::QuotedString
                | TokenKind::RawString
                | TokenKind::Symbol(
                    Symbol::Assignment
                        | Symbol::LeftParenthesis
                        | Symbol::Dot
                        | Symbol::LeftBracket
                        | Symbol::Colon
                        | Symbol::LeftBrace
                        | Symbol::Comma
                        | Symbol::LessThan
                        | Symbol::GreaterThan
                        | Symbol::DoubleColon
                        | Symbol::Add
                        | Symbol::Subtract
                        | Symbol::Multiply
                        | Symbol::Divide
                        | Symbol::FloorDivide
                        | Symbol::Modulo
                        | Symbol::Power
                        | Symbol::Concatenate
                        | Symbol::Equal
                        | Symbol::NotEqual
                        | Symbol::LessThanOrEqual
                        | Symbol::GreaterThanOrEqual
                        | Symbol::Ellipsis
                )
        )
}
