use crate::parser::Parser;
use crate::token::Symbol;
use crate::tree::{NodeIndex, NodeList, syntax};

impl Parser<'_> {
    pub(super) fn type_reference(&mut self) -> NodeIndex {
        if self.named(b"typeof") && !self.lookahead_at(Symbol::Dot) {
            return self.type_of();
        }

        let start = self.position();
        let first = self.name();
        let dot = self.consume(Symbol::Dot);

        let (namespace, name) = if dot.is_some() {
            (Some(first), self.name())
        } else {
            (None, first)
        };

        let arguments = self.at(Symbol::LessThan).then(|| self.type_arguments());

        self.append_node(
            start,
            syntax::TypeName {
                namespace,
                dot,
                name,
                arguments,
            },
        )
    }

    fn type_of(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let opening = self.expect(Symbol::LeftParenthesis, "expected typeof expression");
        let expression = self.expression();
        let closing = self.expect(Symbol::RightParenthesis, "expected closing typeof");

        self.append_node(
            start,
            syntax::TypeOf {
                keyword,
                opening,
                expression,
                closing,
            },
        )
    }

    fn type_arguments(&mut self) -> NodeIndex {
        let start = self.position();
        let opening = self.take();

        let arguments = if self.at(Symbol::GreaterThan) {
            NodeList::EMPTY
        } else {
            self.separated(Symbol::Comma, Self::type_argument)
        };

        let closing = self.expect(Symbol::GreaterThan, "expected closing type arguments");

        self.append_node(
            start,
            syntax::TypeArguments {
                opening,
                arguments,
                closing,
            },
        )
    }

    pub(in crate::parser) fn instantiation_arguments(&mut self) -> NodeIndex {
        let start = self.position();
        let opening = self.take();
        let arguments = self.type_arguments();

        let closing = self.expect(Symbol::GreaterThan, "expected closing instantiation");

        self.append_node(
            start,
            syntax::InstantiationArguments {
                opening,
                arguments,
                closing,
            },
        )
    }
}
