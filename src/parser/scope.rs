use std::collections::HashSet;

use super::Parser;
use crate::tree::{Diagnostic, NodeIndex, NodeKind, NodeList, Tag};

/// Number of chains that locals are spread over.
const CHAINS: usize = 1024;

/// Names visible at the parser's position.
pub(super) struct Scopes<'source> {
    locals: Vec<Local<'source>>,

    /// Number of locals up to the innermost one in each chain.
    chains: Vec<u32>,

    exports: HashSet<&'source [u8]>,

    /// Function whose body is being read, or the module.
    pub(super) function: Function,
}

/// Local binding.
struct Local<'source> {
    name: &'source [u8],
    constant: bool,

    /// Depth of the function that declares it.
    depth: usize,

    chain: usize,

    /// Number of locals up to the next one in the chain.
    outer: u32,
}

/// What the enclosing function allows in its body.
#[derive(Clone, Copy)]
pub(super) struct Function {
    /// Number of functions around the parser's position.
    depth: usize,

    /// Depth of the enclosing type function, or zero.
    type_depth: usize,

    /// Number of loops around the parser's position within the function.
    pub(super) loop_depth: usize,

    /// Whether `...` has a value.
    pub(super) is_variadic: bool,
}

/// Bindings to restore at the end of a scope.
#[derive(Clone, Copy)]
pub(super) struct Scope(usize);

/// State to restore at the end of a function.
#[derive(Clone, Copy)]
pub(super) struct FunctionScope {
    scope: Scope,
    outer: Function,
}

impl<'source> Scopes<'source> {
    /// Creates the scope of a module, reusing `chains` that [`Self::into_chains`] returned.
    pub(super) fn new(mut chains: Vec<u32>) -> Self {
        chains.resize(CHAINS, 0);

        Self {
            locals: Vec::new(),
            chains,
            exports: HashSet::new(),
            function: Function {
                depth: 0,
                type_depth: 0,
                loop_depth: 0,
                is_variadic: true,
            },
        }
    }

    /// Releases the chains, which are empty once every scope has ended.
    pub(super) fn into_chains(self) -> Vec<u32> {
        debug_assert!(self.locals.is_empty());

        self.chains
    }

    pub(super) fn enter(&self) -> Scope {
        Scope(self.locals.len())
    }

    /// Removes bindings declared since the scope began.
    pub(super) fn leave(&mut self, scope: Scope) {
        for local in self.locals.drain(scope.0..).rev() {
            self.chains[local.chain] = local.outer;
        }
    }

    pub(super) fn enter_function(&mut self, is_type: bool, is_variadic: bool) -> FunctionScope {
        let outer = self.function;
        let depth = outer.depth + 1;

        self.function = Function {
            depth,
            type_depth: if is_type { depth } else { outer.type_depth },
            loop_depth: 0,
            is_variadic,
        };

        FunctionScope {
            scope: self.enter(),
            outer,
        }
    }

    pub(super) fn leave_function(&mut self, function: FunctionScope) {
        self.leave(function.scope);
        self.function = function.outer;
    }

    pub(super) fn is_in_function(&self) -> bool {
        self.function.depth > 0
    }

    pub(super) fn has_exports(&self) -> bool {
        !self.exports.is_empty()
    }

    /// Brings a name into scope for the rest of the enclosing scope.
    pub(super) fn declare(&mut self, name: &'source [u8], constant: bool) {
        let chain = chain(name);
        let outer = self.chains[chain];

        self.locals.push(Local {
            name,
            constant,
            depth: self.function.depth,
            chain,
            outer,
        });

        self.chains[chain] = self.locals.len() as u32;
    }

    fn resolve(&self, name: &[u8]) -> Option<&Local<'source>> {
        let mut count = self.chains[chain(name)] as usize;

        while let Some(index) = count.checked_sub(1) {
            let local = &self.locals[index];

            if local.name == name {
                return Some(local);
            }

            count = local.outer as usize;
        }

        None
    }

    fn is_outside_type_function(&self, local: &Local<'_>) -> bool {
        local.depth < self.function.type_depth
    }
}

impl<'source> Parser<'source> {
    /// Brings a name or binding into scope for the rest of the enclosing scope.
    pub(super) fn declare(&mut self, node: NodeIndex, constant: bool) {
        let name = match self.node(node).kind() {
            NodeKind::Binding { name, .. } => name,
            _ => node,
        };

        if let Some(name) = self.identifier(name) {
            self.scopes.declare(name, constant);
        }
    }

    /// Brings a list of bindings into scope for the rest of the enclosing scope.
    pub(super) fn declare_all(&mut self, bindings: NodeList, constant: bool) {
        for index in 0..bindings.len() {
            self.declare(self.tree.list(bindings)[index].node, constant);
        }
    }

    /// Parses a name that refers to a variable.
    pub(super) fn reference(&mut self) -> NodeIndex {
        let name = self.name();

        if self.scopes.function.type_depth > 0
            && self
                .resolve(name)
                .is_some_and(|local| self.scopes.is_outside_type_function(local))
        {
            self.diagnose(Diagnostic {
                span: self.node(name).span(),
                message: "type functions cannot reference outer locals",
            });
        }

        name
    }

    /// Reports reassignment of a constant through a referenced name.
    pub(super) fn reassign(&mut self, target: NodeIndex) {
        if self
            .resolve(target)
            .is_some_and(|local| local.constant && !self.scopes.is_outside_type_function(local))
        {
            self.diagnose(Diagnostic {
                span: self.node(target).span(),
                message: "constants cannot be reassigned",
            });
        }
    }

    /// Records an exported name, reporting duplicates.
    pub(super) fn export(&mut self, name: NodeIndex) {
        if let Some(text) = self.identifier(name)
            && !self.scopes.exports.insert(text)
        {
            self.diagnose(Diagnostic {
                span: self.node(name).span(),
                message: "duplicate export",
            });
        }
    }

    /// Reports assignment to a constant or, inside a type function, to an outer local.
    pub(super) fn assign(&mut self, target: NodeIndex) {
        let message = match self.resolve(target) {
            Some(local) if self.scopes.is_outside_type_function(local) => {
                "type functions cannot assign to outer locals"
            }

            Some(local) if local.constant => "constants cannot be reassigned",
            _ => return,
        };

        self.diagnose(Diagnostic {
            span: self.node(target).span(),
            message,
        });
    }

    /// Returns a name node's text.
    pub(super) fn identifier(&self, node: NodeIndex) -> Option<&'source [u8]> {
        let node = self.node(node);

        (node.tag() == Tag::Name).then(|| self.text(node.tokens().start))
    }

    fn resolve(&self, name: NodeIndex) -> Option<&Local<'source>> {
        self.scopes.resolve(self.identifier(name)?)
    }
}

/// Returns the chain that holds locals called `name`.
fn chain(name: &[u8]) -> usize {
    let hash = name.iter().fold(0_u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    });

    (hash ^ hash >> 15) as usize % CHAINS
}
