use crate::parser::{Parsed, Parser};
use crate::token::{Symbol, TokenKind};
use crate::tree::{Diagnostic, NodeIndex, Tag, syntax};

impl Parser<'_> {
    pub(super) fn assignment_statement(&mut self) -> Parsed {
        let start = self.position();
        let first = self.primary()?;
        let is_assignment = self.at(Symbol::Assignment) || is_compound_assignment(self.kind);

        let is_call = matches!(self.node(first).tag(), Tag::Call | Tag::MethodCall);

        if is_call && !is_assignment && !self.at(Symbol::Comma) {
            return Ok(self.append_node(start, syntax::CallStatement { call: first }));
        }

        if is_compound_assignment(self.kind) {
            self.validate_target(first);
            let operator = self.take();
            let value = self.expression();

            return Ok(self.append_node(
                start,
                syntax::CompoundAssignment {
                    target: first,
                    operator,
                    value,
                },
            ));
        }

        let targets = self.separated_from(first, Symbol::Comma, |parser| {
            parser.required(Self::primary)
        });

        let is_compound = is_compound_assignment(self.kind);

        if !is_compound && !self.at(Symbol::Assignment) {
            return Err("expected assignment or call");
        }

        for index in 0..targets.len() {
            self.validate_target(self.tree.list(targets)[index].node);
        }

        if is_compound {
            return Err("compound assignment requires one target");
        }

        let assignment = Some(self.take());
        let values = self.expressions();

        Ok(self.append_node(
            start,
            syntax::Assignment {
                targets,
                assignment,
                values,
            },
        ))
    }

    fn validate_target(&mut self, target: NodeIndex) {
        if !matches!(
            self.node(target).tag(),
            Tag::Name | Tag::Field | Tag::Index | Tag::Missing
        ) {
            self.diagnose(Diagnostic {
                span: self.node(target).span(),
                message: "invalid assignment target",
            });
        }

        self.reassign(target);
    }
}

pub(super) fn is_compound_assignment(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Symbol(
            Symbol::AddAssignment
                | Symbol::SubtractAssignment
                | Symbol::MultiplyAssignment
                | Symbol::DivideAssignment
                | Symbol::FloorDivideAssignment
                | Symbol::ModuloAssignment
                | Symbol::PowerAssignment
                | Symbol::ConcatenateAssignment
        )
    )
}
