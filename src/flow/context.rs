use super::builder::{Task, perform};
use super::effects::{LOADS, STORES};
use super::{Effects, Operation, Source, Step};
use crate::semantic::{BindingIndex, BindingKind, FunctionIndex, Mutability, Semantics};
use crate::token::{Keyword, TokenKind};
use crate::tree::{ListEntry, NodeIndex, NodeKind, NodeList, Tag, TokenIndex, Tree};

#[derive(Clone, Copy)]
pub(super) struct Context<'tree> {
    pub(super) tree: &'tree Tree<'tree>,
    pub(super) semantics: &'tree Semantics,
    pub(super) function: FunctionIndex,
}

impl<'tree> Context<'tree> {
    #[inline]
    pub(super) fn kind(self, node: NodeIndex) -> NodeKind {
        self.tree.node(node).kind()
    }

    pub(super) fn list(self, list: NodeList) -> &'tree [ListEntry] {
        self.tree.list(list)
    }

    pub(super) fn visits(self, list: NodeList) -> impl Iterator<Item = Task> + 'tree {
        self.list(list).iter().map(|entry| Task::Visit(entry.node))
    }

    pub(super) fn token(self, token: TokenIndex) -> TokenKind {
        self.tree.token(token).kind
    }

    pub(super) fn is_logical(self, operator: TokenIndex) -> bool {
        matches!(
            self.token(operator),
            TokenKind::Keyword(Keyword::And | Keyword::Or)
        )
    }

    #[inline]
    pub(super) fn is_local(self, node: NodeIndex) -> bool {
        self.local(node).is_some()
    }

    #[inline]
    pub(super) fn local(self, mut node: NodeIndex) -> Option<BindingIndex> {
        loop {
            node = match self.kind(node) {
                NodeKind::Group { expression, .. } | NodeKind::Assertion { expression, .. } => {
                    expression
                }

                NodeKind::Name { .. } => {
                    return self.semantics.resolve(node).filter(|binding| {
                        self.semantics.binding(*binding).kind != BindingKind::Global
                            && self.semantics.owner(*binding) == self.function
                    });
                }

                _ => return None,
            };
        }
    }

    pub(super) fn is_error(self, callee: NodeIndex) -> bool {
        self.semantics.resolve(callee).is_some_and(|binding| {
            let binding = self.semantics.binding(binding);

            binding.kind == BindingKind::Global
                && binding.mutability == Mutability::Fixed
                && self.tree.text(callee) == b"error"
        })
    }

    pub(super) fn operands(self, first: NodeIndex, second: NodeIndex) -> [Task; 2] {
        if self.is_local(first) && !self.is_local(second) {
            [Task::Visit(second), Task::Visit(first)]
        } else {
            [Task::Visit(first), Task::Visit(second)]
        }
    }

    pub(super) fn target_operands(
        self,
        target: NodeIndex,
        is_local: bool,
    ) -> impl Iterator<Item = NodeIndex> + use<'tree> {
        let (receiver, key) = match self.kind(target) {
            NodeKind::Field { receiver, .. } => (Some(receiver), None),
            NodeKind::Index { receiver, key, .. } => (Some(receiver), Some(key)),
            _ => (None, None),
        };

        receiver
            .into_iter()
            .chain(key)
            .filter(move |operand| self.is_local(*operand) == is_local)
    }

    pub(super) fn load(self, target: NodeIndex) -> Task {
        if self.tree.node(target).tag() == Tag::Name {
            Task::Visit(target)
        } else {
            perform(target, Operation::Get, LOADS)
        }
    }

    pub(super) fn store(self, target: NodeIndex, source: Source) -> Option<Step> {
        match self.tree.node(target).tag() {
            Tag::Field | Tag::Index | Tag::FunctionName => Some(Step {
                node: target,
                operation: Operation::Set(source),
                effects: STORES,
            }),

            _ => self.write(target, source),
        }
    }

    pub(super) fn stores(
        self,
        targets: NodeList,
        values: NodeList,
    ) -> impl Iterator<Item = Task> + 'tree {
        self.list(targets)
            .iter()
            .enumerate()
            .filter_map(move |(position, target)| {
                self.store(target.node, self.source(values, position))
            })
            .map(Task::Step)
    }

    #[inline]
    pub(super) fn read(self, name: NodeIndex) -> Option<Step> {
        let index = self.semantics.resolve(name)?;
        let binding = self.semantics.binding(index);

        let is_fixed =
            binding.kind != BindingKind::Global && binding.mutability == Mutability::Fixed;

        Some(Step {
            node: name,
            operation: Operation::Read(index),
            effects: if is_fixed {
                Effects::NONE
            } else {
                Effects::READS
            },
        })
    }

    pub(super) fn write(self, node: NodeIndex, source: Source) -> Option<Step> {
        let node = match self.kind(node) {
            NodeKind::Binding { name, .. } => name,
            _ => node,
        };

        let index = self.semantics.resolve(node)?;
        let binding = self.semantics.binding(index);

        let is_declaration = binding.kind != BindingKind::Global
            && binding.name.or(binding.declaration) == Some(node);

        Some(Step {
            node,
            operation: Operation::Write(index, source),
            effects: if is_declaration {
                Effects::NONE
            } else {
                Effects::WRITES
            },
        })
    }

    pub(super) fn source(self, values: NodeList, position: usize) -> Source {
        let values = self.list(values);

        if let Some(value) = values.get(position) {
            return Source::Value(value.node);
        }

        match values.last() {
            Some(last)
                if matches!(
                    self.tree.node(last.node).tag(),
                    Tag::Call | Tag::MethodCall | Tag::Variadic
                ) =>
            {
                Source::Rest(last.node)
            }

            _ => Source::Nil,
        }
    }
}
