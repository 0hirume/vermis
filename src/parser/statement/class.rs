use super::function::{FunctionHead, FunctionRole};
use super::member::Members;
use crate::parser::block::BLOCK_ENDS;
use crate::parser::{Parsed, Parser};
use crate::token::{Keyword, Symbol};
use crate::tree::{Diagnostic, ListEntry, NodeIndex, NodeList, Tag, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn class_statement(
        &mut self,
        prefix: Option<TokenIndex>,
        open: Option<TokenIndex>,
        exported: bool,
    ) -> NodeIndex {
        let start = prefix.or(open).unwrap_or_else(|| self.position());
        let keyword = Some(self.take());
        let name = self.name();
        let extends = self.extends(Self::class_reference);

        if prefix.is_some() || exported {
            let constant = exported || prefix.is_some_and(|prefix| self.text(prefix) == b"const");

            self.declare(name, constant);
        } else {
            self.assign(name);
        }

        let mut seen = Members::default();

        let members = self.members(Self::class_member, |parser, member| {
            parser.validate_member(member, &mut seen);
        });

        self.validate_member_counts(name, &seen);
        let end = self.expect(Keyword::End, "expected end");

        self.append_node(
            start,
            syntax::Class {
                prefix,
                open,
                keyword,
                name,
                extends,
                with: None,
                members,
                end,
            },
        )
    }

    /// Parses the type in `declare extern type`.
    pub(super) fn extern_type(&mut self) -> NodeIndex {
        let start = self.position();
        let keyword = Some(self.take());
        let name = self.name();
        let extends = self.extends(Self::name);

        let with = if self.named(b"with") {
            Some(self.take())
        } else {
            self.report("expected with");

            None
        };

        let mut indexed = false;

        let members = self.members(Self::extern_member, |parser, member| {
            if matches!(parser.node(member).tag(), Tag::TypeIndexer) {
                if indexed {
                    parser.diagnose(Diagnostic {
                        span: parser.node(member).span(),
                        message: "extern type has more than one indexer",
                    });
                }

                indexed = true;
            }
        });

        let end = self.expect(Keyword::End, "expected end");

        self.append_node(
            start,
            syntax::Class {
                prefix: None,
                open: None,
                keyword,
                name,
                extends,
                with,
                members,
                end,
            },
        )
    }

    fn extends(&mut self, superclass: fn(&mut Self) -> NodeIndex) -> Option<NodeIndex> {
        if !self.named(b"extends") {
            return None;
        }

        let start = self.position();
        let keyword = self.take();
        let superclass = superclass(self);

        Some(self.append_node(
            start,
            syntax::Extends {
                keyword,
                superclass,
            },
        ))
    }

    /// Parses semicolon-separated members up to `end`, validating each parsed member.
    fn members(
        &mut self,
        member: fn(&mut Self) -> Parsed,
        mut validate: impl FnMut(&mut Self, NodeIndex),
    ) -> NodeList {
        let mark = self.pending.len();

        while !self.at_block_end() {
            let member_start = self.position();
            let checkpoint = self.checkpoint();

            let node = match self.nested(member) {
                Ok(node) => node,

                Err(message) => self.recover_failed(checkpoint, member_start, message, BLOCK_ENDS),
            };

            validate(self, node);
            let separator = self.consume(Symbol::Semicolon);
            self.pending.push(ListEntry { node, separator });
            self.skip_stalled(member_start);
        }

        self.finish_list(mark)
    }

    fn class_member(&mut self) -> Parsed {
        let start = self.position();

        if self.at_attributes() {
            return Err("class method attributes are not allowed");
        }

        let public = if self.named(b"public") || self.named(b"private") {
            Some(self.take())
        } else {
            None
        };

        if self.at(Keyword::Function) {
            let keyword = Some(self.take());
            let name = Some(self.name());

            let node = self.function(
                FunctionHead {
                    start,
                    attributes: None,
                    prefix: public,
                    keyword,
                    name,
                },
                FunctionRole::Method,
            )?;

            self.validate_method_self(node);

            Ok(node)
        } else if let Some(public) = public {
            let binding = self.binding();

            Ok(self.append_node(start, syntax::Property { public, binding }))
        } else {
            Err("expected class member")
        }
    }

    fn extern_member(&mut self) -> Parsed {
        let start = self.position();

        let attributes = if self.at_attributes() {
            Some(self.attributes())
        } else {
            None
        };

        if self.at(Keyword::Function) {
            let keyword = Some(self.take());
            let name = Some(self.name());

            Ok(self.declared_function(
                FunctionHead {
                    start,
                    attributes,
                    prefix: None,
                    keyword,
                    name,
                },
                true,
            ))
        } else if attributes.is_some() {
            Err("expected method after attributes")
        } else {
            Ok(self.type_field(false))
        }
    }

    fn class_reference(&mut self) -> NodeIndex {
        let start = self.position();
        let mut receiver = self.reference();

        loop {
            receiver = if self.at(Symbol::Dot) {
                self.field(start, receiver)
            } else if self.at(Symbol::LeftBracket) {
                self.index(start, receiver, "expected closing superclass index")
            } else {
                return receiver;
            };
        }
    }
}
