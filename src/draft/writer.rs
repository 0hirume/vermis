use std::collections::HashSet;
use std::ops::Range;

use super::Draft;
use super::edit::{Change, Edit};
use super::grouping::Place;
use super::layout::Layout;
use super::margin::Margins;
use super::spacing::{Piece, Spacing, spacing};
use super::task::{Task, Visit};
use crate::emitter::Output;
use crate::token::{Keyword, Symbol};
use crate::tree::{NodeIndex, Part, Tag, TokenIndex};

pub(super) struct Writer<'draft, 'tree, 'source> {
    pub(super) draft: &'draft Draft<'tree, 'source>,
    layout: Layout<'draft, 'tree, 'source>,
    pub(super) pending: Vec<Task>,
    edited: Vec<TokenIndex>,
    open: HashSet<NodeIndex>,
}

impl<'draft, 'tree, 'source> Writer<'draft, 'tree, 'source> {
    pub(super) fn new(draft: &'draft Draft<'tree, 'source>) -> Self {
        let mut edited: Vec<_> = draft
            .edits
            .keys()
            .filter(|node| draft.layer.is_original(**node))
            .map(|node| draft.layer.tree.node(*node).tokens().start)
            .collect();

        edited.sort_unstable();

        Self {
            draft,
            layout: Layout::new(draft),
            pending: Vec::new(),
            edited,
            open: HashSet::new(),
        }
    }

    pub(super) fn run(mut self) -> Output<'source> {
        let root = self.draft.layer.tree.root();

        self.pending
            .push(Task::Node(Visit::kept(root, None, Margins::ALL)));

        while let Some(task) = self.pending.pop() {
            self.perform(task);
        }

        self.layout.finish()
    }

    fn perform(&mut self, task: Task) {
        match task {
            Task::Node(visit) => self.node(visit),
            Task::Syntax(visit) => self.syntax(visit),
            Task::Token(token, margins, keyword) => self.layout.token(token, margins, keyword),
            Task::Keyword(keyword) => self.layout.keyword(keyword),
            Task::Symbol(symbol) => self.layout.symbol(symbol),
            Task::Leading(token) => self.layout.leading(token),
            Task::Trailing(token) => self.layout.trailing(token),
            Task::Comment(span) => self.layout.comment(span),
            Task::Padding(token) => self.layout.padding(token),
            Task::Space(spacing) => self.layout.space(spacing),
            Task::Statement => self.layout.end_statement(),

            Task::Open(node) => {
                self.open.insert(node);
                self.layout.enter(node);
            }

            Task::Close(node) => {
                self.open.remove(&node);
                self.layout.leave();
            }

            Task::Indent => self.layout.indent(),
            Task::Dedent => self.layout.leave(),
        }
    }

    fn schedule(&mut self, tasks: impl IntoIterator<Item = Task>) {
        let mark = self.pending.len();
        self.pending.extend(tasks);
        self.pending[mark..].reverse();
    }

    pub(super) fn edit(&self, node: NodeIndex) -> Option<&'draft Edit> {
        if self.open.contains(&node) {
            return None;
        }

        self.draft.edits.get(&node)
    }

    fn node(&mut self, visit: Visit) {
        match self.edit(visit.node).map(|edit| edit.change) {
            None | Some(Change::Keep) => self.syntax(visit),

            Some(Change::Remove) => {
                if visit.is_moved && self.draft.layer.is_original(visit.node) {
                    self.syntax(visit);
                }
            }

            Some(Change::Replace(replacement)) => self.replace(visit, replacement),
        }
    }

    fn replace(&mut self, visit: Visit, replacement: NodeIndex) {
        let Visit { node, margins, .. } = visit;
        let (place, first_replacement) = visit.exchange.unwrap_or((node, replacement));

        if visit.exchange.is_some() && replacement == place {
            return self.syntax(Visit {
                node: first_replacement,
                ..visit
            });
        }

        let tokens = self.draft.tokens(node);
        let first = tokens.as_ref().map(|tokens| tokens.start);
        let last = tokens.and_then(|tokens| tokens.end.previous());
        let leading = first.filter(|_| margins.leading).map(Task::Leading);
        let trailing = last.filter(|_| margins.trailing).map(Task::Trailing);

        let replacement = Task::Node(Visit {
            node: replacement,
            margins: Margins::NONE,
            is_moved: true,
            exchange: Some((place, first_replacement)),
            ..visit
        });

        self.schedule(
            leading
                .into_iter()
                .chain([Task::Open(node), replacement, Task::Close(node)])
                .chain(trailing),
        );
    }

    fn syntax(&mut self, visit: Visit) {
        let draft = self.draft;
        let Visit { node, margins, .. } = visit;

        if let Some(place) = visit.place
            && visit.is_moved
        {
            let settled = Task::Syntax(Visit {
                is_moved: false,
                ..visit
            });

            if draft.needs_group(node, place) {
                return self.schedule([
                    Task::Symbol(Symbol::LeftParenthesis),
                    settled,
                    Task::Symbol(Symbol::RightParenthesis),
                ]);
            }

            if draft.lacks_else(place) && draft.tag(node) != Tag::Conditional {
                return self.schedule([
                    Task::Keyword(Keyword::Else),
                    Task::Space(Spacing::Space),
                    settled,
                ]);
            }
        }

        let keyword = visit
            .place
            .and_then(|place| draft.branch_keyword(node, place));

        let mark = self.pending.len();

        if !draft.layer.is_original(node) {
            self.added(visit, keyword);
        } else if let Some(tokens) = draft.tokens(node) {
            let is_same =
                keyword.is_none_or(|keyword| draft.layer.token(tokens.start).0 == keyword.into());

            if draft.tag(node) == Tag::Error || (is_same && !self.is_edited(&tokens)) {
                return self.layout.copy(&tokens, margins);
            }

            self.original(visit, &tokens, keyword);
        }

        self.pending[mark..].reverse();
    }

    fn is_edited(&self, tokens: &Range<TokenIndex>) -> bool {
        let position = self.edited.partition_point(|token| *token < tokens.start);

        self.edited
            .get(position)
            .is_some_and(|token| *token <= tokens.end)
    }

    fn original(&mut self, visit: Visit, tokens: &Range<TokenIndex>, mut keyword: Option<Keyword>) {
        let draft = self.draft;
        let Visit { node, margins, .. } = visit;

        for (position, part) in draft.layer.parts(node).enumerate() {
            match part {
                Some(Part::Token(token)) => {
                    let margins = margins.within(tokens, &(token..token.next()));

                    self.pending
                        .push(Task::Token(token, margins, keyword.take()));
                }

                Some(Part::Node(child)) => {
                    let margins = draft
                        .tokens(child)
                        .map_or(Margins::NONE, |part| margins.within(tokens, &part));

                    let place = Place {
                        parent: node,
                        position,
                    };

                    self.pending
                        .push(Task::Node(Visit::kept(child, Some(place), margins)));
                }

                Some(Part::List(list)) => {
                    self.original_entries(node, draft.list(list), tokens, margins);
                }

                None => {}
            }
        }
    }

    fn added(&mut self, visit: Visit, mut keyword: Option<Keyword>) {
        let draft = self.draft;
        let node = visit.node;
        let tag = draft.tag(node);
        let mut previous = None;

        let is_nested = tag == Tag::Block
            && visit
                .place
                .is_some_and(|place| draft.tag(place.parent) != Tag::Root);

        if is_nested {
            self.pending.push(Task::Indent);
        }

        let mark = self.pending.len();

        for (position, part) in draft.layer.parts(node).enumerate() {
            match part {
                Some(Part::Token(token)) => {
                    let (kind, _) = draft.layer.token(token);
                    self.follow(tag, &mut previous, Piece::Token(kind));

                    self.pending
                        .push(Task::Token(token, Margins::NONE, keyword.take()));
                }

                Some(Part::Node(child)) => {
                    self.follow(tag, &mut previous, Piece::Node(draft.tag(child)));

                    let place = Place {
                        parent: node,
                        position,
                    };

                    self.pending.push(Task::Node(Visit::moved(child, place)));
                }

                Some(Part::List(list)) => {
                    if tag == Tag::Block && !list.is_empty() {
                        self.pending.push(Task::Space(Spacing::Line));
                    }

                    self.added_entries(node, draft.list(list), &mut previous);
                }

                None => {}
            }
        }

        let is_empty = self.pending.len() == mark;

        if is_nested {
            self.pending.push(Task::Dedent);
        }

        if tag == Tag::Block && !is_empty {
            self.pending.push(Task::Space(Spacing::Line));
        }
    }

    pub(super) fn follow(&mut self, parent: Tag, previous: &mut Option<Piece>, next: Piece) {
        if let Some(previous) = previous.replace(next) {
            self.pending
                .push(Task::Space(spacing(parent, previous, next)));
        }
    }
}
