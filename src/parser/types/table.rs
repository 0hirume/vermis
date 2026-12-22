use crate::parser::Parser;
use crate::parser::literal::decodes_null;
use crate::token::{Symbol, TokenKind};
use crate::tree::{Diagnostic, ListEntry, NodeIndex, NodeKind, Tag, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn type_table(&mut self, declaration: bool) -> NodeIndex {
        let start = self.position();
        let opening = self.take();
        let mark = self.pending.len();
        let mut table_access = None;
        let mut element = None;
        let mut indexed = false;

        while !self.at(Symbol::RightBrace) && !self.at(TokenKind::EndOfFile) {
            let field_start = self.position();
            let access = self.access();

            if self.pending.len() == mark
                && !self.at(Symbol::LeftBracket)
                && !(self.at(TokenKind::Name) && self.lookahead_at(Symbol::Colon))
            {
                table_access = access;
                element = Some(self.annotation());
                break;
            }

            let node = self.type_field_contents(field_start, access, declaration);

            if matches!(self.node(node).tag(), Tag::TypeIndexer) {
                if indexed {
                    self.diagnose(Diagnostic {
                        span: self.node(node).span(),
                        message: "table type has more than one indexer",
                    });
                }

                indexed = true;
            }

            let separator = self.field_separator();
            self.pending.push(ListEntry { node, separator });

            if separator.is_none() || self.position() == field_start {
                break;
            }
        }

        let closing = self.expect(Symbol::RightBrace, "expected closing table type");

        let fields = self.finish_list(mark);

        self.append_node(
            start,
            syntax::TypeTable {
                opening,
                access: table_access,
                element,
                fields,
                closing,
            },
        )
    }

    /// Parses a table type field, optionally in a declaration context.
    pub(in crate::parser) fn type_field(&mut self, declaration: bool) -> NodeIndex {
        let start = self.position();
        let access = self.access();

        self.type_field_contents(start, access, declaration)
    }

    fn type_field_contents(
        &mut self,
        start: TokenIndex,
        access: Option<TokenIndex>,
        declaration: bool,
    ) -> NodeIndex {
        let opening = self.consume(Symbol::LeftBracket);

        let is_property = opening.is_some()
            && matches!(self.kind, TokenKind::QuotedString | TokenKind::RawString)
            && self.lookahead_at(Symbol::RightBracket);

        let key = if opening.is_some() {
            self.annotation()
        } else {
            self.name()
        };

        if is_property {
            self.validate_property_name(key);
        }

        let closing = if opening.is_some() {
            self.expect(Symbol::RightBracket, "expected closing type index")
        } else {
            None
        };

        let colon = self.expect(Symbol::Colon, "expected field type");

        let annotation = if declaration && opening.is_none() {
            self.declaration_annotation()
        } else {
            self.annotation()
        };

        match opening {
            Some(opening) if !is_property => self.append_node(
                start,
                syntax::TypeIndexer {
                    access,
                    opening,
                    key,
                    closing,
                    colon,
                    annotation,
                },
            ),

            _ => self.append_node(
                start,
                syntax::TypeField {
                    access,
                    opening,
                    key,
                    closing,
                    colon,
                    annotation,
                },
            ),
        }
    }

    fn validate_property_name(&mut self, key: NodeIndex) {
        let NodeKind::String { token } = self.node(key).kind() else {
            return;
        };

        let bytes = self.text(token);

        let has_null = match self.tree.token(token).kind {
            TokenKind::QuotedString => decodes_null(bytes) == Some(true),
            _ => bytes.contains(&0),
        };

        if has_null {
            self.diagnose(Diagnostic {
                span: self.node(key).span(),
                message: "property names cannot contain a NUL character",
            });
        }
    }

    fn access(&mut self) -> Option<TokenIndex> {
        if (self.named(b"read") || self.named(b"write")) && !self.lookahead_at(Symbol::Colon) {
            Some(self.take())
        } else {
            None
        }
    }
}
