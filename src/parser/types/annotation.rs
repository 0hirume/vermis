use crate::parser::recovery::EXPRESSION_NESTING_LIMIT;
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeKind, Tag, TokenIndex, syntax};

impl Parser<'_> {
    /// Parses a type annotation.
    pub(in crate::parser) fn annotation(&mut self) -> NodeIndex {
        self.annotation_context(false, false)
    }

    /// Parses a declaration annotation, allowing function type attributes.
    pub(in crate::parser) fn declaration_annotation(&mut self) -> NodeIndex {
        self.annotation_context(false, true)
    }

    /// Parses a type argument, including type packs.
    pub(super) fn type_argument(&mut self) -> NodeIndex {
        self.annotation_context(true, false)
    }

    /// Parses a return annotation, where Luau applies a type suffix to a pack of one type and a tail.
    pub(in crate::parser) fn return_annotation(&mut self) -> NodeIndex {
        let start = self.position();
        let annotation = self.type_argument();

        if self.at_type_suffix() && self.is_type_with_tail(annotation) {
            self.type_suffix(start, annotation, None)
        } else {
            annotation
        }
    }

    fn is_type_with_tail(&self, annotation: NodeIndex) -> bool {
        let NodeKind::TypePack { types, .. } = self.node(annotation).kind() else {
            return false;
        };

        match self.tree.list(types) {
            [first, tail] => !self.is_pack(first.node) && self.is_pack(tail.node),
            _ => false,
        }
    }

    pub(super) fn is_pack(&self, node: NodeIndex) -> bool {
        matches!(self.node(node).tag(), Tag::GenericPack | Tag::VariadicType)
    }

    pub(super) fn at_type_suffix(&self) -> bool {
        matches!(
            self.kind,
            TokenKind::Symbol(Symbol::QuestionMark | Symbol::Pipe | Symbol::Ampersand)
        )
    }

    fn annotation_context(&mut self, allow_pack: bool, declaration: bool) -> NodeIndex {
        self.required(|parser| {
            parser.nested_within(EXPRESSION_NESTING_LIMIT, |parser| {
                if allow_pack && parser.at_pack() {
                    Ok(parser.pack())
                } else {
                    Ok(parser.composite(allow_pack, declaration))
                }
            })
        })
    }

    fn composite(&mut self, allow_pack: bool, declaration: bool) -> NodeIndex {
        let start = self.position();

        let leading = self
            .consume(Symbol::Pipe)
            .or_else(|| self.consume(Symbol::Ampersand));

        let is_plain = leading.is_none();

        let left = self
            .required(|parser| parser.simple_type(allow_pack && is_plain, declaration && is_plain));

        if matches!(self.node(left).tag(), Tag::TypePack) {
            return left;
        }

        self.type_suffix(start, left, leading)
    }

    /// Parses the operators after a type, folding them into nodes that start at `start`.
    fn type_suffix(
        &mut self,
        start: TokenIndex,
        mut left: NodeIndex,
        leading: Option<TokenIndex>,
    ) -> NodeIndex {
        let mut separator = leading.map(|token| self.tree.token(token).kind);

        if let Some(operator) = leading {
            left = self.append_type_operation(start, None, operator, left);
        }

        while self.at_type_suffix() {
            let is_optional = self.at(Symbol::QuestionMark);

            let kind = if is_optional {
                Symbol::Pipe.into()
            } else {
                self.kind
            };

            if separator.is_some_and(|previous| previous != kind) {
                self.report(if is_optional {
                    "optional intersection requires parentheses"
                } else {
                    "mixed union and intersection requires parentheses"
                });
            }

            separator = Some(kind);
            let operator = self.take();

            left = if is_optional {
                self.append_node(
                    start,
                    syntax::TypeOptional {
                        annotation: left,
                        question_mark: operator,
                    },
                )
            } else {
                let right = self
                    .required(|parser| parser.nested(|parser| parser.simple_type(false, false)));

                self.append_type_operation(start, Some(left), operator, right)
            };
        }

        left
    }

    fn append_type_operation(
        &mut self,
        start: TokenIndex,
        left: Option<NodeIndex>,
        operator: TokenIndex,
        right: NodeIndex,
    ) -> NodeIndex {
        if self.tree.token(operator).kind == TokenKind::Symbol(Symbol::Pipe) {
            self.append_node(
                start,
                syntax::TypeUnion {
                    left,
                    operator,
                    right,
                },
            )
        } else {
            self.append_node(
                start,
                syntax::TypeIntersection {
                    left,
                    operator,
                    right,
                },
            )
        }
    }

    fn simple_type(&mut self, allow_pack: bool, declaration: bool) -> Parsed {
        let start = self.position();

        let node = match self.kind {
            TokenKind::Keyword(Keyword::Nil) => {
                let token = self.take();

                self.append_node(start, syntax::Nil { token })
            }

            TokenKind::Keyword(Keyword::True | Keyword::False) => {
                let token = self.take();

                self.append_node(start, syntax::Boolean { token })
            }

            TokenKind::QuotedString | TokenKind::RawString => self.string(),
            TokenKind::Symbol(Symbol::LeftBrace) => self.type_table(declaration),

            TokenKind::Symbol(Symbol::LeftParenthesis | Symbol::LessThan) => {
                self.function_type(allow_pack, None)
            }

            TokenKind::Attribute | TokenKind::Symbol(Symbol::AttributeOpen) => {
                if !declaration {
                    self.report("function type attributes require a declaration");
                }

                let attributes = self.attributes();

                self.function_type(false, Some(attributes))
            }

            TokenKind::Name => self.type_reference(),

            _ => return Err("expected type"),
        };

        Ok(node)
    }
}
