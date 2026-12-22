use crate::parser::Parser;
use crate::token::{Keyword, Symbol};
use crate::tree::{Diagnostic, NodeIndex, NodeList, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn if_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let mark = self.pending.len();

        loop {
            let branch_start = self.position();
            let keyword = self.take();
            let scope = self.scopes.enter();
            let condition = self.condition();
            let then = self.expect(Keyword::Then, "expected then");
            let body = self.block(&[Keyword::ElseIf, Keyword::Else, Keyword::End]);
            self.scopes.leave(scope);

            let node = self.append_node(
                branch_start,
                syntax::Branch {
                    keyword,
                    condition,
                    then,
                    body,
                },
            );

            self.push_item(node);

            if !self.at(Keyword::ElseIf) {
                break;
            }
        }

        let otherwise = if self.at(Keyword::Else) {
            let otherwise_start = self.position();
            let keyword = self.take();
            let body = self.block(&[Keyword::End]);

            Some(self.append_node(otherwise_start, syntax::Else { keyword, body }))
        } else {
            None
        };

        let end = self.expect(Keyword::End, "expected end");
        let branches = self.finish_list(mark);

        self.append_node(
            start,
            syntax::If {
                branches,
                otherwise,
                end,
            },
        )
    }

    pub(super) fn while_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let scope = self.scopes.enter();
        let condition = self.condition();
        let do_keyword = self.expect(Keyword::Do, "expected do");

        let body = self.loop_block();
        self.scopes.leave(scope);

        let end = self.expect(Keyword::End, "expected end");

        self.append_node(
            start,
            syntax::While {
                keyword,
                condition,
                do_keyword,
                body,
                end,
            },
        )
    }

    pub(super) fn repeat_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let scope = self.scopes.enter();

        self.scopes.function.loop_depth += 1;
        let body = self.unscoped_block(&[Keyword::Until]);
        self.scopes.function.loop_depth -= 1;

        let until = self.expect(Keyword::Until, "expected until");
        let condition = self.expression();
        self.scopes.leave(scope);

        self.append_node(
            start,
            syntax::Repeat {
                keyword,
                body,
                until,
                condition,
            },
        )
    }

    /// Parses a loop body ending in `end`.
    fn loop_block(&mut self) -> NodeIndex {
        self.scopes.function.loop_depth += 1;
        let body = self.block(&[Keyword::End]);
        self.scopes.function.loop_depth -= 1;

        body
    }

    /// Consumes a keyword that leaves a loop, reporting `outside` if there is none.
    pub(super) fn loop_exit(&mut self, outside: &'static str) -> TokenIndex {
        if self.scopes.function.loop_depth == 0 {
            self.report(outside);
        }

        self.take()
    }

    pub(super) fn do_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let body = self.block(&[Keyword::End]);
        let end = self.expect(Keyword::End, "expected end");

        self.append_node(start, syntax::Do { keyword, body, end })
    }

    pub(super) fn for_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();
        let binding = self.binding();

        if self.at(Symbol::Assignment) {
            self.numeric_for(start, keyword, binding)
        } else {
            self.generic_for(start, keyword, binding)
        }
    }

    fn numeric_for(
        &mut self,
        node_start: TokenIndex,
        keyword: TokenIndex,
        binding: NodeIndex,
    ) -> NodeIndex {
        let assignment = Some(self.take());
        let start = self.expression();

        let range_separator = self.expect(Symbol::Comma, "expected range separator");

        let end = self.expression();
        let step_separator = self.consume(Symbol::Comma);
        let step = step_separator.map(|_| self.expression());
        let do_keyword = self.expect(Keyword::Do, "expected do");
        let scope = self.scopes.enter();
        self.declare(binding, false);
        let body = self.loop_block();
        self.scopes.leave(scope);

        let end_keyword = self.expect(Keyword::End, "expected end");

        self.append_node(
            node_start,
            syntax::NumericFor {
                keyword,
                binding,
                assignment,
                start,
                range_separator,
                end,
                step_separator,
                step,
                do_keyword,
                body,
                end_keyword,
            },
        )
    }

    fn generic_for(
        &mut self,
        start: TokenIndex,
        keyword: TokenIndex,
        binding: NodeIndex,
    ) -> NodeIndex {
        let bindings = self.separated_from(binding, Symbol::Comma, Self::binding);
        let in_keyword = self.expect(Keyword::In, "expected in");
        let values = self.expressions();
        let do_keyword = self.expect(Keyword::Do, "expected do");
        let scope = self.scopes.enter();

        self.declare_all(bindings, false);

        let body = self.loop_block();
        self.scopes.leave(scope);

        let end = self.expect(Keyword::End, "expected end");

        self.append_node(
            start,
            syntax::GenericFor {
                keyword,
                bindings,
                in_keyword,
                values,
                do_keyword,
                body,
                end,
            },
        )
    }

    pub(super) fn return_statement(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = self.take();

        let values = if self.at_block_end() || self.at(Symbol::Semicolon) {
            NodeList::EMPTY
        } else {
            self.expressions()
        };

        let node = self.append_node(start, syntax::Return { keyword, values });

        if !self.scopes.is_in_function() {
            if self.scopes.has_exports() {
                self.diagnose(Diagnostic {
                    span: self.node(node).span(),
                    message: "exports cannot be combined with a module return",
                });
            }

            self.module_return = true;
        }

        node
    }
}
