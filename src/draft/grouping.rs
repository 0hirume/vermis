use super::Draft;
use crate::parser::{UNARY_PRIORITY, priority};
use crate::token::Keyword;
use crate::tree::{NodeIndex, NodeKind, Tag};

#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) parent: NodeIndex,
    pub(super) position: usize,
}

impl Draft<'_, '_> {
    pub(super) fn needs_group(&self, node: NodeIndex, place: Place) -> bool {
        let tag = self.tag(node);
        let is_first = place.position == 0;

        match self.kind(place.parent) {
            NodeKind::Binary { operator, .. } => {
                let (kind, _) = self.layer.token(operator);

                self.is_open_ended(node)
                    || priority(kind).is_some_and(|(left, right)| {
                        if is_first {
                            self.trailing_priority(node) < left
                        } else {
                            self.leading_priority(node) <= right
                        }
                    })
            }

            NodeKind::Unary { .. } => {
                self.is_open_ended(node) || self.leading_priority(node) <= UNARY_PRIORITY
            }

            NodeKind::Assertion { .. } if is_first => {
                self.is_open_ended(node) || matches!(tag, Tag::Binary | Tag::Unary)
            }

            NodeKind::Call { .. }
            | NodeKind::MethodCall { .. }
            | NodeKind::Field { .. }
            | NodeKind::Index { .. }
            | NodeKind::Instantiate { .. }
                if is_first =>
            {
                self.is_open_ended(node)
                    || matches!(
                        tag,
                        Tag::Binary
                            | Tag::Unary
                            | Tag::Number
                            | Tag::String
                            | Tag::Boolean
                            | Tag::Nil
                            | Tag::Variadic
                            | Tag::Function
                            | Tag::Interpolation
                            | Tag::Table
                    )
            }

            NodeKind::TypeUnion { .. } | NodeKind::TypeIntersection { .. } if !is_first => {
                matches!(
                    tag,
                    Tag::TypeFunction | Tag::TypeUnion | Tag::TypeIntersection | Tag::TypeOptional
                )
            }

            NodeKind::TypeUnion { .. } | NodeKind::TypeOptional { .. } => {
                matches!(tag, Tag::TypeFunction | Tag::TypeIntersection)
            }

            NodeKind::TypeIntersection { .. } => {
                matches!(tag, Tag::TypeFunction | Tag::TypeUnion | Tag::TypeOptional)
            }

            _ => false,
        }
    }

    pub(super) fn branch_keyword(&self, node: NodeIndex, place: Place) -> Option<Keyword> {
        let is_continued = match self.tag(node) {
            Tag::Branch => place.position > 0,
            Tag::Conditional => self.lacks_else(place),
            _ => return None,
        };

        Some(if is_continued {
            Keyword::ElseIf
        } else {
            Keyword::If
        })
    }

    pub(super) fn lacks_else(&self, place: Place) -> bool {
        matches!(
            self.kind(place.parent),
            NodeKind::Conditional {
                else_keyword: None,
                ..
            }
        ) && place.position + 1 == self.layer.parts(place.parent).count()
    }

    fn is_open_ended(&self, mut node: NodeIndex) -> bool {
        loop {
            node = match self.kind(node) {
                NodeKind::Conditional { .. } | NodeKind::Assertion { .. } => return true,
                NodeKind::Binary { right, .. } if self.layer.is_original(node) => right,
                NodeKind::Unary { operand, .. } if self.layer.is_original(node) => operand,
                _ => return false,
            };
        }
    }

    fn leading_priority(&self, node: NodeIndex) -> u8 {
        self.priority(node).map_or(u8::MAX, |(left, _)| left)
    }

    fn trailing_priority(&self, node: NodeIndex) -> u8 {
        if self.tag(node) == Tag::Unary {
            return UNARY_PRIORITY;
        }

        self.priority(node).map_or(u8::MAX, |(_, right)| right)
    }

    fn priority(&self, node: NodeIndex) -> Option<(u8, u8)> {
        match self.kind(node) {
            NodeKind::Binary { operator, .. } => priority(self.layer.token(operator).0),
            _ => None,
        }
    }
}
