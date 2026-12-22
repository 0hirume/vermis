use std::cmp::Ordering;

use super::function::{FunctionHead, FunctionRole};
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::{NodeIndex, NodeList, Tag, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn local(&mut self, constant: bool, attributes: Option<NodeIndex>) -> Parsed {
        let start = self.attributed_start(attributes);
        let keyword = self.take();

        if self.at(Keyword::Function) {
            let function_keyword = Some(self.take());
            let name = Some(self.name());

            return self.function(
                FunctionHead {
                    start,
                    attributes,
                    prefix: Some(keyword),
                    keyword: function_keyword,
                    name,
                },
                FunctionRole::Local { constant },
            );
        }

        if attributes.is_some() {
            self.report("expected function after attributes");
        }

        if self.named(b"class") && self.lookahead_at(TokenKind::Name) {
            return Ok(self.class_statement(Some(keyword), None, false));
        }

        if self.named(b"open") && self.lookahead_named(b"class") {
            let open = self.take();

            return Ok(self.class_statement(Some(keyword), Some(open), false));
        }

        let bindings = self.separated(Symbol::Comma, Self::binding);
        let assignment = self.consume(Symbol::Assignment);

        let values = if assignment.is_some() {
            self.expressions()
        } else if constant {
            let node = self.missing("expected constant initializer");

            self.single_list(node)
        } else {
            NodeList::EMPTY
        };

        if constant && assignment.is_some() {
            self.validate_initializers(bindings, values);
        }

        self.declare_all(bindings, constant);

        Ok(self.append_local(start, constant, keyword, bindings, assignment, values))
    }

    /// Reports a constant declaration whose values cannot match its bindings one to one.
    fn validate_initializers(&mut self, bindings: NodeList, values: NodeList) {
        let is_expandable = self.tree.list(values).last().is_some_and(|entry| {
            matches!(
                self.node(entry.node).tag(),
                Tag::Call | Tag::MethodCall | Tag::Variadic
            )
        });

        if is_expandable {
            return;
        }

        match values.len().cmp(&bindings.len()) {
            Ordering::Less => self.report("not enough constant initializers"),
            Ordering::Greater => self.report("too many constant initializers"),
            Ordering::Equal => {}
        }
    }

    pub(super) fn binding(&mut self) -> NodeIndex {
        let start = self.position();
        let name = self.name();
        let colon = self.consume(Symbol::Colon);
        let annotation = colon.map(|_| self.annotation());

        self.append_node(
            start,
            syntax::Binding {
                name,
                colon,
                annotation,
            },
        )
    }

    pub(in crate::parser) fn condition(&mut self) -> NodeIndex {
        self.required(|parser| parser.nested(|parser| Ok(parser.condition_contents())))
    }

    fn condition_contents(&mut self) -> NodeIndex {
        let constant = self.named(b"const") && self.lookahead_at(TokenKind::Name);

        if !constant && !self.at(Keyword::Local) {
            return self.expression();
        }

        let start = self.position();
        let keyword = self.take();
        let binding = self.binding();
        let bindings = self.single_list(binding);

        let assignment = self.expect(
            Symbol::Assignment,
            "expected condition initializer; only one binding is allowed",
        );

        let value = self.expression();
        self.declare(binding, constant);
        let values = self.single_list(value);

        self.append_local(start, constant, keyword, bindings, assignment, values)
    }

    fn append_local(
        &mut self,
        start: TokenIndex,
        constant: bool,
        keyword: TokenIndex,
        bindings: NodeList,
        assignment: Option<TokenIndex>,
        values: NodeList,
    ) -> NodeIndex {
        if constant {
            self.append_node(
                start,
                syntax::Constant {
                    keyword,
                    bindings,
                    assignment,
                    values,
                },
            )
        } else {
            self.append_node(
                start,
                syntax::Local {
                    keyword,
                    bindings,
                    assignment,
                    values,
                },
            )
        }
    }
}
