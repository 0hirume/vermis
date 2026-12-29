use std::ops::Range;

use super::Draft;
use super::margin::Margins;
use super::spacing::Spacing;
use crate::emitter::{Emitter, LineEnding, Output};
use crate::token::{Keyword, Span, Symbol, TokenKind};
use crate::tree::{NodeIndex, TokenIndex};

pub(super) struct Layout<'draft, 'tree, 'source> {
    draft: &'draft Draft<'tree, 'source>,
    emitter: Emitter<'draft, 'source>,
    context: Context<'source>,
    outer: Vec<Context<'source>>,
    spacing: (Spacing, Context<'source>),
    previous: Option<(TokenKind, Option<TokenIndex>)>,
    follows_statement: bool,
    line: (usize, usize),
    unit: Option<&'source [u8]>,
}

#[derive(Clone, Copy, Default)]
struct Context<'source> {
    origin: Option<Span>,
    indentation: &'source [u8],
    depth: usize,
}

impl<'draft, 'tree, 'source> Layout<'draft, 'tree, 'source> {
    pub(super) fn new(draft: &'draft Draft<'tree, 'source>) -> Self {
        let tree = draft.layer.tree;
        let mut emitter = Emitter::new(tree, LineEnding::of(tree.source));
        emitter.source(0..draft.leading(TokenIndex::new(0)).start);

        Self {
            draft,
            emitter,
            context: Context::default(),
            outer: Vec::new(),
            spacing: (Spacing::None, Context::default()),
            previous: None,
            follows_statement: false,
            line: (0, 0),
            unit: None,
        }
    }

    pub(super) fn finish(self) -> Output<'source> {
        self.emitter.finish()
    }

    pub(super) fn copy(&mut self, tokens: &Range<TokenIndex>, margins: Margins) {
        let tree = self.draft.layer.tree;
        let first = tree.token(tokens.start);

        let Some(last) = tokens.end.previous() else {
            return;
        };

        if margins.leading {
            self.leading(tokens.start);
        }

        let end = if margins.trailing {
            self.draft.trailing(last).end
        } else {
            tree.token(last).span().end
        };

        self.begin(first.kind, Some(tokens.start));
        self.emitter.source(first.span().start..end);
        self.previous = Some((tree.token(last).kind, Some(last)));
    }

    pub(super) fn token(&mut self, token: TokenIndex, margins: Margins, keyword: Option<Keyword>) {
        let (kind, bytes) = self.draft.layer.token(token);
        let keyword = keyword.filter(|keyword| kind != (*keyword).into());

        if margins.leading {
            self.leading(token);
        }

        self.begin(kind, Some(token));

        if let Some(keyword) = keyword {
            self.emitter.keyword(keyword);
        } else if let Some(token) = self.draft.layer.original(token) {
            self.emitter.token(token);
        } else {
            self.emitter.generated(kind, bytes);
        }

        if margins.trailing {
            self.trailing(token);
        }
    }

    pub(super) fn keyword(&mut self, keyword: Keyword) {
        self.begin(keyword.into(), None);
        self.emitter.keyword(keyword);
    }

    pub(super) fn symbol(&mut self, symbol: Symbol) {
        self.begin(symbol.into(), None);
        self.emitter.symbol(symbol);
    }

    pub(super) fn comment(&mut self, span: Span) {
        self.flush();
        self.emitter.source(span.start..span.end);
    }

    pub(super) fn leading(&mut self, token: TokenIndex) {
        let mut range = self.draft.leading(token);
        let tree = self.draft.layer.tree;
        let source = tree.source;

        if self.emitter.is_empty() && range.start > 0 {
            while matches!(source[range.clone()], [b'\r' | b'\n', ..]) {
                range.start += 1;
            }
        }

        if range.is_empty() {
            return;
        }

        if self.spacing.0 == Spacing::Line && !self.draft.starts_line(token) {
            self.flush();

            if tree.leading(token).is_empty() {
                return;
            }
        }

        self.spacing.0 = Spacing::None;
        self.emitter.source(range);
    }

    pub(super) fn trailing(&mut self, token: TokenIndex) {
        self.emitter.source(self.draft.trailing(token));
    }

    pub(super) fn padding(&mut self, token: TokenIndex) {
        if self.draft.layer.tree.leading(token).is_empty() {
            self.leading(token);
        }
    }

    pub(super) fn space(&mut self, spacing: Spacing) {
        if spacing > self.spacing.0 {
            self.spacing = (spacing, self.context);
        }
    }

    pub(super) fn end_statement(&mut self) {
        self.follows_statement = true;
    }

    pub(super) fn enter(&mut self, node: NodeIndex) {
        self.outer.push(self.context);

        if self.draft.layer.is_original(node) {
            self.context = Context {
                origin: Some(self.draft.layer.tree.node(node).span()),
                indentation: self.indentation(self.draft.anchor(node)),
                depth: 0,
            };

            self.emitter.attribute(self.context.origin);
        }
    }

    pub(super) fn indent(&mut self) {
        self.outer.push(self.context);
        self.context.depth += 1;
    }

    pub(super) fn leave(&mut self) {
        if let Some(context) = self.outer.pop() {
            self.context = context;
            self.emitter.attribute(context.origin);
        }
    }

    fn begin(&mut self, kind: TokenKind, token: Option<TokenIndex>) {
        if kind == TokenKind::EndOfFile {
            return;
        }

        if self.follows_statement
            && kind == Symbol::LeftParenthesis.into()
            && self.is_callable(token)
        {
            self.emitter.symbol(Symbol::Semicolon);
        }

        self.follows_statement = false;
        self.previous = Some((kind, token));
        self.flush();
    }

    fn is_callable(&self, parenthesis: Option<TokenIndex>) -> bool {
        let Some((kind, token)) = self.previous else {
            return false;
        };

        let is_unchanged = parenthesis.is_some_and(|parenthesis| {
            token.is_some()
                && self.draft.layer.original(parenthesis).is_some()
                && parenthesis.previous() == token
        });

        let ends_expression = matches!(
            kind,
            TokenKind::Name
                | TokenKind::QuotedString
                | TokenKind::RawString
                | TokenKind::InterpolatedStringSimple
                | TokenKind::InterpolatedStringEnd
                | TokenKind::Symbol(
                    Symbol::RightParenthesis
                        | Symbol::RightBracket
                        | Symbol::RightBrace
                        | Symbol::GreaterThan
                )
        );

        ends_expression && !is_unchanged
    }

    fn flush(&mut self) {
        let (spacing, context) = self.spacing;
        self.spacing.0 = Spacing::None;

        if self.emitter.is_empty() || self.emitter.is_line_ended() {
            return;
        }

        match spacing {
            Spacing::None => {}
            Spacing::Space if self.emitter.is_in_comment() => {}
            Spacing::Space => self.emitter.spaces(1),

            Spacing::Line => {
                self.emitter.newline();
                self.emitter.whitespace(context.indentation);

                if context.depth > 0 {
                    let unit = *self.unit.get_or_insert_with(|| self.draft.indentation());

                    for _ in 0..context.depth {
                        self.emitter.whitespace(unit);
                    }
                }
            }
        }
    }

    fn indentation(&mut self, offset: usize) -> &'source [u8] {
        let source = self.draft.layer.tree.source;
        let (known, line) = self.line;

        let (start, line) = if known <= offset {
            (known, line)
        } else {
            (0, 0)
        };

        let line = source[start..offset]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(line, |position| start + position + 1);

        self.line = (offset, line);

        let length = source[line..offset]
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();

        &source[line..line + length]
    }
}
