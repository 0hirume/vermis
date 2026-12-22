use crate::parser::Parser;
use crate::token::{Symbol, TokenKind};
use crate::tree::{NodeIndex, Tag, syntax};

impl Parser<'_> {
    /// Parses generic parameters, permitting defaults when requested.
    pub(in crate::parser) fn generics(&mut self, defaults: bool) -> NodeIndex {
        let start = self.position();

        let Some(opening) = self.consume(Symbol::LessThan) else {
            return self.missing("expected generics");
        };

        let mut has_pack = false;
        let mut has_default = false;

        let parameters = self.separated(Symbol::Comma, |parser| {
            let parameter_start = parser.position();
            let name = parser.name();
            let ellipsis = parser.consume(Symbol::Ellipsis);

            if has_pack && ellipsis.is_none() {
                parser.report("type parameters must precede packs");
            }

            has_pack |= ellipsis.is_some();
            let assignment = parser.consume(Symbol::Assignment);

            if assignment.is_some() && !defaults {
                parser.report("generic defaults are only allowed in type aliases");
            }

            let default = if assignment.is_some() {
                has_default = true;

                Some(parser.generic_default(ellipsis.is_some()))
            } else {
                has_default.then(|| parser.missing("expected generic default"))
            };

            parser.append_node(
                parameter_start,
                syntax::Generic {
                    name,
                    ellipsis,
                    assignment,
                    default,
                },
            )
        });

        let closing = self.expect(Symbol::GreaterThan, "expected closing generics");

        self.append_node(
            start,
            syntax::Generics {
                opening,
                parameters,
                closing,
            },
        )
    }

    fn generic_default(&mut self, is_pack: bool) -> NodeIndex {
        if !is_pack {
            return self.annotation();
        }

        let default = self.type_argument();

        if !matches!(
            self.node(default).tag(),
            Tag::TypePack | Tag::GenericPack | Tag::VariadicType | Tag::Missing
        ) {
            self.report("expected type pack default");
        }

        default
    }

    pub(super) fn at_pack(&self) -> bool {
        self.at(Symbol::Ellipsis)
            || (self.at(TokenKind::Name) && self.lookahead_at(Symbol::Ellipsis))
    }

    pub(in crate::parser) fn pack(&mut self) -> NodeIndex {
        let start = self.position();

        if let Some(ellipsis) = self.consume(Symbol::Ellipsis) {
            let annotation = self.annotation();

            return self.append_node(
                start,
                syntax::VariadicType {
                    ellipsis,
                    annotation,
                },
            );
        }

        let name = self.name();
        let ellipsis = self.expect(Symbol::Ellipsis, "expected generic pack");

        self.append_node(start, syntax::GenericPack { name, ellipsis })
    }
}
