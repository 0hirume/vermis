use super::grouping::Place;
use super::margin::Margins;
use super::spacing::Spacing;
use crate::token::{Keyword, Span, Symbol};
use crate::tree::{NodeIndex, TokenIndex};

#[derive(Clone, Copy)]
pub(super) enum Task {
    Node(Visit),
    Syntax(Visit),
    Token(TokenIndex, Margins, Option<Keyword>),
    Keyword(Keyword),
    Symbol(Symbol),
    Leading(TokenIndex),
    Trailing(TokenIndex),
    Comment(Span),
    Padding(TokenIndex),
    Space(Spacing),
    Statement,
    Open(NodeIndex),
    Close(NodeIndex),
    Indent,
    Dedent,
}

#[derive(Clone, Copy)]
pub(super) struct Visit {
    pub(super) node: NodeIndex,
    pub(super) place: Option<Place>,
    pub(super) margins: Margins,
    pub(super) is_moved: bool,
    pub(super) exchange: Option<(NodeIndex, NodeIndex)>,
}

impl Visit {
    pub(super) fn kept(node: NodeIndex, place: Option<Place>, margins: Margins) -> Self {
        Self {
            node,
            place,
            margins,
            is_moved: false,
            exchange: None,
        }
    }

    pub(super) fn moved(node: NodeIndex, place: Place) -> Self {
        Self {
            node,
            place: Some(place),
            margins: Margins::NONE,
            is_moved: true,
            exchange: None,
        }
    }
}
