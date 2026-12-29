use std::ops::Range;

use super::edit::Change;
use super::grouping::Place;
use super::margin::Margins;
use super::spacing::{Piece, Spacing, spacing};
use super::task::{Task, Visit};
use super::writer::Writer;
use crate::token::{Symbol, TokenKind};
use crate::tree::{ListEntry, NodeIndex, NodeKind, Tag, TokenIndex};

#[derive(Clone, Copy)]
enum Entry {
    Kept(ListEntry),
    Inserted { node: NodeIndex, anchor: NodeIndex },
}

impl Entry {
    fn node(self) -> NodeIndex {
        match self {
            Self::Kept(entry) => entry.node,
            Self::Inserted { node, .. } => node,
        }
    }
}

struct Siblings<'list> {
    parent: Tag,
    separator: Option<Symbol>,
    first: Option<NodeIndex>,
    tokens: &'list Range<TokenIndex>,
    margins: Margins,
}

impl Siblings<'_> {
    fn spacing(&self, previous: Tag, next: Tag, starts_line: bool) -> Spacing {
        if starts_line {
            return Spacing::Line;
        }

        let previous = self.separator.map_or(Piece::Node(previous), |separator| {
            Piece::Token(separator.into())
        });

        spacing(self.parent, previous, Piece::Node(next)).min(Spacing::Space)
    }
}

impl Writer<'_, '_, '_> {
    pub(super) fn original_entries(
        &mut self,
        parent: NodeIndex,
        list: &[ListEntry],
        tokens: &Range<TokenIndex>,
        margins: Margins,
    ) {
        if self.lacks_parentheses(parent, list) {
            let has_comments = self.draft.comments(tokens.start).next().is_some();

            if margins.leading && has_comments {
                self.pending.push(Task::Leading(tokens.start));
            }

            self.pending.push(Task::Symbol(Symbol::LeftParenthesis));
            self.separated_entries(parent, list, tokens, Margins::NONE);
            self.pending.push(Task::Symbol(Symbol::RightParenthesis));

            let final_token = tokens.end.previous().filter(|_| margins.trailing);
            self.pending.extend(final_token.map(Task::Trailing));
        } else {
            self.separated_entries(parent, list, tokens, margins);
        }
    }

    fn lacks_parentheses(&self, parent: NodeIndex, list: &[ListEntry]) -> bool {
        matches!(
            self.draft.kind(parent),
            NodeKind::Arguments { opening: None, .. }
        ) && list
            .iter()
            .any(|entry| self.edit(entry.node).is_some_and(|edit| !edit.is_empty()))
    }

    fn separated_entries(
        &mut self,
        parent: NodeIndex,
        list: &[ListEntry],
        tokens: &Range<TokenIndex>,
        margins: Margins,
    ) {
        let tag = self.draft.tag(parent);
        let is_terminated = list.last().is_some_and(|entry| entry.separator.is_some());
        let entries = self.edited_entries(list, false);
        let mut previous = None;

        let siblings = Siblings {
            parent: tag,
            separator: self.separator(tag, list),
            first: list.first().map(|entry| entry.node),
            tokens,
            margins,
        };

        for (position, entry) in entries.iter().enumerate() {
            let place = Place { parent, position };
            let needs_separator = position + 1 < entries.len() || is_terminated;

            if tag == Tag::Block && position > 0 {
                self.pending.push(Task::Statement);
            }

            match *entry {
                Entry::Kept(entry) => {
                    self.kept_entry(&siblings, entry, place, previous, needs_separator);
                }

                Entry::Inserted { node, anchor } => {
                    self.pending.push(Task::Open(anchor));
                    self.inserted_entry(&siblings, node, anchor, place, previous);

                    if needs_separator {
                        self.pending.extend(siblings.separator.map(Task::Symbol));
                    }

                    self.moved_trailing(tag, node);
                    self.pending.push(Task::Close(anchor));
                }
            }

            previous = Some(*entry);
        }
    }

    fn kept_entry(
        &mut self,
        siblings: &Siblings<'_>,
        entry: ListEntry,
        place: Place,
        previous: Option<Entry>,
        needs_separator: bool,
    ) {
        let draft = self.draft;
        let node = entry.node;
        let tokens = draft.tokens(node);

        let starts_line = tokens
            .as_ref()
            .is_some_and(|tokens| draft.starts_line(tokens.start));

        let mut margins = tokens.as_ref().map_or(Margins::NONE, |tokens| {
            siblings.margins.within(siblings.tokens, tokens)
        });

        if let Some(Entry::Inserted { node: inserted, .. }) = previous {
            let spacing = siblings.spacing(draft.tag(inserted), draft.tag(node), starts_line);
            self.pending.push(Task::Space(spacing));
        } else if previous.is_none() && siblings.first != Some(node) && !starts_line {
            margins.leading = false;
            self.pad(siblings.first);

            if let Some(tokens) = &tokens {
                self.leading_comments(tokens.start);
            }
        }

        let gains_separator = entry.separator.is_none()
            && needs_separator
            && siblings.separator.is_some()
            && margins.trailing;

        let own = Margins {
            trailing: margins.trailing && !gains_separator,
            ..margins
        };

        self.pending
            .push(Task::Node(Visit::kept(node, Some(place), own)));

        match entry.separator {
            Some(separator) if needs_separator || siblings.parent == Tag::Block => {
                let margins = Margins {
                    leading: true,
                    trailing: margins.trailing,
                };

                self.pending.push(Task::Token(separator, margins, None));
            }

            Some(separator) => self.pending.push(Task::Trailing(separator)),

            None if needs_separator => {
                self.pending.extend(siblings.separator.map(Task::Symbol));
            }

            None => {}
        }

        if gains_separator {
            let final_token = tokens.and_then(|tokens| tokens.end.previous());
            self.pending.extend(final_token.map(Task::Trailing));
        }
    }

    fn inserted_entry(
        &mut self,
        siblings: &Siblings<'_>,
        node: NodeIndex,
        anchor: NodeIndex,
        place: Place,
        previous: Option<Entry>,
    ) {
        let draft = self.draft;

        let starts_line = draft
            .tokens(anchor)
            .is_some_and(|tokens| draft.starts_line(tokens.start));

        if let Some(previous) = previous {
            let previous = draft.tag(previous.node());
            let spacing = siblings.spacing(previous, draft.tag(node), starts_line);
            self.pending.push(Task::Space(spacing));
        } else if starts_line {
            self.pending.push(Task::Space(Spacing::Line));
        } else {
            self.pad(siblings.first);
        }

        self.moved_leading(node);
        self.pending.push(Task::Node(Visit::moved(node, place)));
    }

    pub(super) fn added_entries(
        &mut self,
        parent: NodeIndex,
        list: &[ListEntry],
        previous: &mut Option<Piece>,
    ) {
        let draft = self.draft;
        let tag = draft.tag(parent);
        let separator = self.separator(tag, list);
        let is_terminated = list.last().is_some_and(|entry| entry.separator.is_some());
        let entries = self.edited_entries(list, true);

        for (position, entry) in entries.iter().enumerate() {
            let node = entry.node();
            let place = Place { parent, position };
            let visit = Task::Node(Visit::moved(node, place));
            let needs_separator = position + 1 < entries.len() || is_terminated;

            if tag == Tag::Block && position > 0 {
                self.pending.push(Task::Statement);
            }

            self.follow(tag, previous, Piece::Node(draft.tag(node)));

            let own = match *entry {
                Entry::Kept(entry) => {
                    self.moved_leading(node);
                    self.pending.push(visit);

                    entry.separator
                }

                Entry::Inserted { anchor, .. } => {
                    self.pending.push(Task::Open(anchor));
                    self.moved_leading(node);
                    self.pending.extend([visit, Task::Close(anchor)]);

                    None
                }
            };

            if needs_separator || tag == Tag::Block {
                if let Some(own) = own {
                    let (kind, _) = draft.layer.token(own);
                    self.follow(tag, previous, Piece::Token(kind));
                    self.pending.push(Task::Token(own, Margins::NONE, None));
                } else if let Some(separator) = separator {
                    self.follow(tag, previous, Piece::Token(separator.into()));
                    self.pending.push(Task::Symbol(separator));
                }
            }

            self.moved_trailing(tag, node);
        }
    }

    fn pad(&mut self, first: Option<NodeIndex>) {
        let tokens = first.and_then(|first| self.draft.tokens(first));

        self.pending
            .extend(tokens.map(|tokens| Task::Padding(tokens.start)));
    }

    fn edited_entries(&self, list: &[ListEntry], is_added: bool) -> Vec<Entry> {
        let mut entries = Vec::with_capacity(list.len());

        for entry in list {
            let anchor = entry.node;

            let inserted = |node: &NodeIndex| Entry::Inserted {
                node: *node,
                anchor,
            };

            let Some(edit) = self.edit(anchor) else {
                entries.push(Entry::Kept(*entry));

                continue;
            };

            let is_moved = is_added && self.draft.layer.is_original(anchor);
            entries.extend(edit.before.iter().map(inserted));

            if is_moved || !matches!(edit.change, Change::Remove) {
                entries.push(Entry::Kept(*entry));
            }

            entries.extend(edit.after.iter().map(inserted));
        }

        entries
    }

    fn separator(&self, parent: Tag, list: &[ListEntry]) -> Option<Symbol> {
        if parent == Tag::Block {
            return None;
        }

        let own = list.iter().find_map(|entry| entry.separator);

        if let Some(own) = own {
            return match self.draft.layer.token(own).0 {
                TokenKind::Symbol(symbol) => Some(symbol),
                _ => None,
            };
        }

        match parent {
            Tag::FunctionName => Some(Symbol::Dot),

            Tag::Local
            | Tag::Constant
            | Tag::Assignment
            | Tag::Return
            | Tag::GenericFor
            | Tag::Parameters
            | Tag::Arguments
            | Tag::Table
            | Tag::Generics
            | Tag::TypeTable
            | Tag::TypePack
            | Tag::TypeArguments
            | Tag::AttributeGroup => Some(Symbol::Comma),

            _ => None,
        }
    }
}
