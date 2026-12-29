use std::mem;

use super::{
    Access, Binding, BindingIndex, BindingKind, Function, FunctionIndex, Mutability, Reference,
    Scope, ScopeIndex, Semantics, Space,
};

use crate::names::{Mark, Names};
use crate::tree::{ListEntry, NodeIndex, NodeKind, NodeList, Tag, TokenIndex, Tree};

/// Finds what every name in a tree refers to.
#[must_use]
pub fn resolve(tree: &Tree<'_>) -> Semantics {
    resolve_with(tree, Semantics::default())
}

/// Finds what every name refers to like [`resolve`], reusing the memory of an earlier result.
#[must_use]
pub fn resolve_with(tree: &Tree<'_>, semantics: Semantics) -> Semantics {
    let mut resolver = Resolver::new(tree, semantics);
    resolver.pending.push(Task::Visit(tree.root()));

    while let Some(task) = resolver.pending.pop() {
        resolver.run(task);
    }

    let mut semantics = resolver.semantics;
    semantics.link(&resolver.references);

    semantics
}

pub(super) struct Resolver<'tree> {
    pub(super) tree: &'tree Tree<'tree>,
    pub(super) semantics: Semantics,
    references: Vec<(BindingIndex, Reference)>,
    pub(super) locals: Names<'tree, BindingIndex>,
    globals: Names<'tree, BindingIndex>,
    pending: Vec<Task>,
    scope: ScopeIndex,
    pub(super) exported: Option<NodeIndex>,
    signature: Option<BindingIndex>,
    is_inspecting: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Task {
    Visit(NodeIndex),
    Method(NodeIndex),
    Assign(NodeIndex, Access),
    Declare(NodeIndex),
    EndSignature(Option<BindingIndex>),
    EndInspection(bool),
    Leave(Mark),
}

impl<'tree> Resolver<'tree> {
    fn new(tree: &'tree Tree<'tree>, mut semantics: Semantics) -> Self {
        semantics.bindings.clear();
        semantics.scopes.clear();
        semantics.functions.clear();
        semantics.names.clear();
        semantics.names.resize(tree.nodes().len(), None);

        semantics.functions.push(Function {
            node: tree.root(),
            parent: None,
        });

        semantics.scopes.push(Scope {
            parent: None,
            node: tree.root(),
            function: FunctionIndex::new(0),
        });

        Self {
            tree,
            semantics,
            references: Vec::new(),
            locals: Names::new(Vec::new()),
            globals: Names::new(Vec::new()),
            pending: Vec::new(),
            scope: ScopeIndex::new(0),
            exported: None,
            signature: None,
            is_inspecting: false,
        }
    }

    fn run(&mut self, task: Task) {
        match task {
            Task::Visit(node) => self.visit(node),
            Task::Method(node) => self.function(node, None),
            Task::Assign(node, access) => self.assign(node, access),
            Task::Declare(node) => self.declare(node),
            Task::EndSignature(outer) => self.signature = outer,
            Task::EndInspection(outer) => self.is_inspecting = outer,

            Task::Leave(mark) => {
                self.locals.leave(mark);

                if let Some(parent) = self.semantics.scope(self.scope).parent {
                    self.scope = parent;
                }
            }
        }
    }

    pub(super) fn schedule(&mut self, tasks: impl IntoIterator<Item = Task>) {
        let mark = self.pending.len();
        self.pending.extend(tasks);
        self.pending[mark..].reverse();
    }

    pub(super) fn descend(&mut self, node: NodeIndex) {
        self.schedule(self.tree.node(node).children().map(Task::Visit));
    }

    pub(super) fn enter(&mut self, node: NodeIndex) {
        self.enter_within(node, self.semantics.scope(self.scope).function);
    }

    fn enter_within(&mut self, node: NodeIndex, function: FunctionIndex) {
        self.pending.push(Task::Leave(self.locals.enter()));

        self.semantics.scopes.push(Scope {
            parent: Some(self.scope),
            node,
            function,
        });

        self.scope = ScopeIndex::new(self.semantics.scopes.len() - 1);
    }

    pub(super) fn function(&mut self, node: NodeIndex, binding: Option<BindingIndex>) {
        let NodeKind::Function {
            generics,
            parameters,
            returns,
            body,
            ..
        } = self.tree.node(node).kind()
        else {
            return self.visit(node);
        };

        if body.is_some() {
            let functions = &mut self.semantics.functions;
            let function = FunctionIndex::new(functions.len());

            functions.push(Function {
                node,
                parent: Some(self.semantics.scopes[self.scope.get()].function),
            });

            self.enter_within(node, function);
        } else {
            self.enter(node);
        }

        let outer = mem::replace(&mut self.signature, binding);

        let signature = generics
            .into_iter()
            .chain([parameters])
            .chain(returns)
            .map(Task::Visit);

        let body = body
            .into_iter()
            .flat_map(|body| [Task::Declare(node), Task::Visit(body)]);

        self.schedule(signature.chain([Task::EndSignature(outer)]).chain(body));
    }

    pub(super) fn binding(&self, declaration: NodeIndex, kind: BindingKind) -> Binding {
        Binding {
            name: None,
            declaration: Some(declaration),
            value: None,
            scope: self.scope,
            shadows: None,
            kind,
            mutability: Mutability::Fixed,
            is_constant: false,
            is_exported: self.exported == Some(declaration),
        }
    }

    pub(super) fn bind(&mut self, node: NodeIndex, binding: Binding) -> Option<BindingIndex> {
        let name = match self.tree.node(node).kind() {
            NodeKind::Binding { name, .. } => name,
            _ => node,
        };

        let text = self.identifier(name)?;

        let index = self.bind_text(
            text,
            Binding {
                name: Some(name),
                ..binding
            },
        );

        self.semantics.names[name.get()] = Some(index);

        Some(index)
    }

    pub(super) fn bind_text(&mut self, text: &'tree [u8], binding: Binding) -> BindingIndex {
        let index = BindingIndex::new(self.semantics.bindings.len());

        let shadows = self.locals.resolve(text, |outer| {
            self.semantics.binding(*outer).kind.space() == binding.kind.space()
        });

        let binding = Binding {
            shadows: shadows.copied(),
            ..binding
        };

        self.semantics.bindings.push(binding);
        self.locals.declare(text, index);

        index
    }

    pub(super) fn refer(&mut self, node: NodeIndex, space: Space, access: Access) {
        let Some(name) = self.identifier(node) else {
            return;
        };

        let binding = self
            .locals
            .resolve(name, |index| self.is_visible(*index, space))
            .copied()
            .unwrap_or_else(|| self.global(node, name, space));

        self.record(node, binding, access);
    }

    pub(super) fn record(&mut self, node: NodeIndex, binding: BindingIndex, access: Access) {
        let access = if self.is_inspecting {
            Access::Inspect
        } else {
            access
        };

        let reference = Reference {
            node,
            scope: self.scope,
            access,
        };

        self.semantics.names[node.get()] = Some(binding);
        self.references.push((binding, reference));
    }

    pub(super) fn global(
        &mut self,
        node: NodeIndex,
        name: &'tree [u8],
        space: Space,
    ) -> BindingIndex {
        let bindings = &mut self.semantics.bindings;

        let known = self
            .globals
            .resolve(name, |index| bindings[index.get()].kind.space() == space);

        if let Some(index) = known {
            return *index;
        }

        let index = BindingIndex::new(bindings.len());

        bindings.push(Binding {
            name: Some(node),
            declaration: None,
            value: None,
            scope: ScopeIndex::new(0),
            shadows: None,

            kind: match space {
                Space::Value => BindingKind::Global,
                Space::Type => BindingKind::GlobalType,
            },

            mutability: Mutability::Fixed,
            is_constant: false,
            is_exported: false,
        });

        self.globals.declare(name, index);

        index
    }

    fn is_visible(&self, index: BindingIndex, space: Space) -> bool {
        let kind = self.semantics.binding(index).kind;

        let is_match = match space {
            Space::Value => kind.space() == Space::Value || kind == BindingKind::TypeFunction,
            Space::Type => kind.space() == Space::Type,
        };

        is_match && self.signature != Some(index)
    }

    pub(super) fn inspect(&mut self, expression: NodeIndex) {
        let outer = mem::replace(&mut self.is_inspecting, true);

        self.schedule([Task::Visit(expression), Task::EndInspection(outer)]);
    }

    pub(super) fn identifier(&self, node: NodeIndex) -> Option<&'tree [u8]> {
        (self.tree.node(node).tag() == Tag::Name).then(|| self.tree.text(node))
    }

    pub(super) fn list(&self, list: NodeList) -> &'tree [ListEntry] {
        self.tree.list(list)
    }

    pub(super) fn spelling(&self, token: Option<TokenIndex>) -> &'tree [u8] {
        token.map_or(b"", |token| self.tree.token(token).bytes(self.tree.source))
    }
}
