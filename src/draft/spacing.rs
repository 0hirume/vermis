use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::Tag;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Spacing {
    None,
    Space,
    Line,
}

#[derive(Clone, Copy)]
pub(super) enum Piece {
    Token(TokenKind),
    Node(Tag),
}

pub(super) fn spacing(parent: Tag, previous: Piece, next: Piece) -> Spacing {
    match (parent, previous, next) {
        (Tag::Block | Tag::Class, Piece::Node(_), Piece::Node(_))
        | (Tag::Class, Piece::Node(_), Piece::Token(TokenKind::Keyword(Keyword::End))) => {
            Spacing::Line
        }

        (Tag::Binary | Tag::CompoundAssignment, ..) => Spacing::Space,

        (Tag::Interpolation | Tag::Attribute, ..)
        | (
            _,
            Piece::Token(TokenKind::Symbol(Symbol::LeftBrace)),
            Piece::Token(TokenKind::Symbol(Symbol::RightBrace)),
        ) => Spacing::None,

        _ if is_tight_after(parent, previous) || is_tight_before(parent, next) => Spacing::None,
        _ => Spacing::Space,
    }
}

fn is_tight_after(parent: Tag, piece: Piece) -> bool {
    let Piece::Token(TokenKind::Symbol(symbol)) = piece else {
        return false;
    };

    match symbol {
        Symbol::LeftParenthesis
        | Symbol::LeftBracket
        | Symbol::LessThan
        | Symbol::AttributeOpen
        | Symbol::Dot
        | Symbol::DoubleColon
        | Symbol::Ellipsis
        | Symbol::Length
        | Symbol::Subtract => true,

        Symbol::Colon => matches!(parent, Tag::MethodCall | Tag::FunctionName),
        _ => false,
    }
}

fn is_tight_before(parent: Tag, piece: Piece) -> bool {
    let symbol = match piece {
        Piece::Token(TokenKind::Symbol(symbol)) => symbol,
        Piece::Token(_) => return false,

        Piece::Node(tag) => {
            return matches!(
                tag,
                Tag::Arguments
                    | Tag::Parameters
                    | Tag::Generics
                    | Tag::InstantiationArguments
                    | Tag::TypeArguments
                    | Tag::Returns
            );
        }
    };

    match symbol {
        Symbol::RightParenthesis
        | Symbol::RightBracket
        | Symbol::GreaterThan
        | Symbol::Comma
        | Symbol::Semicolon
        | Symbol::Dot
        | Symbol::Colon
        | Symbol::DoubleColon
        | Symbol::Ellipsis
        | Symbol::QuestionMark => true,

        Symbol::LeftBracket => parent == Tag::Index,
        Symbol::LeftParenthesis => parent == Tag::TypeOf,
        _ => false,
    }
}
