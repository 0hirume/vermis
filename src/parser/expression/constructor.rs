use crate::parser::Parser;
use crate::parser::literal::decodes_null;
use crate::token::{Symbol, TokenKind};
use crate::tree::{ListEntry, NodeIndex, TokenIndex, syntax};

impl Parser<'_> {
    pub(super) fn table(&mut self) -> NodeIndex {
        let start = self.position();
        let opening = self.take();
        let mark = self.pending.len();

        while !self.at(Symbol::RightBrace) && !self.at(TokenKind::EndOfFile) {
            let field_start = self.position();
            let node = self.table_field();
            let separator = self.field_separator();
            self.pending.push(ListEntry { node, separator });

            if self.position() == field_start {
                break;
            }

            if separator.is_none() {
                if !self.at(TokenKind::Name) && !self.at(Symbol::LeftBracket) {
                    break;
                }

                self.report("expected table field separator");
            }
        }

        let closing = self.expect(Symbol::RightBrace, "expected closing table");
        let fields = self.finish_list(mark);

        self.append_node(
            start,
            syntax::Table {
                opening,
                fields,
                closing,
            },
        )
    }

    fn table_field(&mut self) -> NodeIndex {
        let start = self.position();
        let opening = self.consume(Symbol::LeftBracket);

        let (key, closing, assignment) = if opening.is_some() {
            (
                Some(self.expression()),
                self.expect(Symbol::RightBracket, "expected closing field key"),
                self.expect(Symbol::Assignment, "expected field value"),
            )
        } else if self.at(TokenKind::Name) && self.lookahead_at(Symbol::Assignment) {
            (Some(self.name()), None, Some(self.take()))
        } else {
            (None, None, None)
        };

        let value = self.expression();

        self.append_node(
            start,
            syntax::TableField {
                opening,
                key,
                closing,
                assignment,
                value,
            },
        )
    }

    /// Consumes the separator after a field of a table or table type.
    pub(in crate::parser) fn field_separator(&mut self) -> Option<TokenIndex> {
        self.consume(Symbol::Comma)
            .or_else(|| self.consume(Symbol::Semicolon))
    }

    pub(in crate::parser) fn string(&mut self) -> NodeIndex {
        let start = self.position();

        if self.at(TokenKind::QuotedString)
            && decodes_null(self.current().bytes(self.tree.source)).is_none()
        {
            self.report("malformed string escape");
        }

        let token = self.take();

        self.append_node(start, syntax::String { token })
    }

    pub(super) fn interpolation(&mut self) -> NodeIndex {
        let start = self.position();
        let mark = self.pending.len();

        loop {
            let kind = self.kind;
            let segment = self.interpolation_segment();
            self.push_item(segment);

            if !matches!(
                kind,
                TokenKind::InterpolatedStringStart
                    | TokenKind::InterpolatedStringMiddle
                    | TokenKind::InvalidInterpolationDoubleBrace
            ) {
                break;
            }

            let expression = self.expression();
            self.push_item(expression);
        }

        let segments = self.finish_list(mark);

        self.append_node(start, syntax::Interpolation { segments })
    }

    /// Parses the text before, between or after the expressions of an interpolated string.
    fn interpolation_segment(&mut self) -> NodeIndex {
        match self.kind {
            TokenKind::InterpolatedStringStart
            | TokenKind::InterpolatedStringMiddle
            | TokenKind::InterpolatedStringEnd
            | TokenKind::InterpolatedStringSimple => {
                if decodes_null(self.current().bytes(self.tree.source)).is_none() {
                    self.report("malformed interpolation escape");
                }

                let token = self.take();

                self.append_node(token, syntax::String { token })
            }

            TokenKind::InvalidInterpolationDoubleBrace | TokenKind::MalformedString => {
                self.report("expected interpolation segment");
                let token = self.take();

                self.append_node(token, syntax::Error {})
            }

            _ => self.missing("expected interpolation segment"),
        }
    }
}
