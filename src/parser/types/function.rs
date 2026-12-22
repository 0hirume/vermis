use crate::parser::Parser;
use crate::token::{Symbol, TokenKind};
use crate::tree::{ListEntry, NodeIndex, syntax};

impl Parser<'_> {
    /// Parses a type that starts with generics or a parenthesis: a function, pack or group.
    pub(super) fn function_type(
        &mut self,
        allow_pack: bool,
        attributes: Option<NodeIndex>,
    ) -> NodeIndex {
        let start = self.attributed_start(attributes);
        let generics = self.at(Symbol::LessThan).then(|| self.generics(false));
        let parameters_start = self.position();
        let opening = self.expect(Symbol::LeftParenthesis, "expected type parameters");
        let mark = self.pending.len();
        let has_named = self.type_parameters();
        let closing = self.expect(Symbol::RightParenthesis, "expected closing type parameters");

        let single = match self.pending[mark..] {
            [entry] if !self.is_pack(entry.node) => Some(entry.node),
            _ => None,
        };

        let is_function = self.at(Symbol::Arrow)
            || attributes.is_some()
            || generics.is_some()
            || has_named
            || (!allow_pack && single.is_none());

        if let Some(opening) = opening
            && let Some(annotation) = single
            && !is_function
            && (!allow_pack || self.at_type_suffix())
        {
            self.pending.truncate(mark);

            return self.append_node(
                start,
                syntax::TypeGroup {
                    opening,
                    annotation,
                    closing,
                },
            );
        }

        let types = self.finish_list(mark);

        if opening.is_some() && !is_function {
            return self.append_node(
                start,
                syntax::TypePack {
                    opening,
                    types,
                    closing,
                },
            );
        }

        let parameters = self.append_node(
            parameters_start,
            syntax::Parameters {
                opening,
                parameters: types,
                closing,
            },
        );

        let arrow = self.expect(Symbol::Arrow, "expected function type arrow");

        let returns = if arrow.is_some() {
            self.return_annotation()
        } else {
            self.missing("expected function return type")
        };

        self.append_node(
            start,
            syntax::TypeFunction {
                attributes,
                generics,
                parameters,
                arrow,
                returns,
            },
        )
    }

    /// Pushes function type parameters onto the pending stack, returning whether any is named.
    fn type_parameters(&mut self) -> bool {
        let mut has_named = false;

        if self.at(Symbol::RightParenthesis) {
            return false;
        }

        loop {
            if self.at_pack() {
                let node = self.pack();
                self.push_item(node);

                return has_named;
            }

            let is_named = self.at(TokenKind::Name) && self.lookahead_at(Symbol::Colon);
            has_named |= is_named;

            let node = if is_named {
                self.named_type_parameter()
            } else {
                self.annotation()
            };

            let separator = self.consume(Symbol::Comma);
            self.pending.push(ListEntry { node, separator });

            if separator.is_none() {
                return has_named;
            }
        }
    }

    fn named_type_parameter(&mut self) -> NodeIndex {
        let start = self.position();
        let name = self.name();
        let colon = self.take();
        let annotation = self.annotation();

        self.append_node(
            start,
            syntax::TypeParameter {
                name,
                colon,
                annotation,
            },
        )
    }
}
