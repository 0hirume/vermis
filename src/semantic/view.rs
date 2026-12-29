use super::{Binding, BindingIndex, Function, FunctionIndex, Reference, Scope, ScopeIndex};
use crate::groups::Groups;
use crate::tree::NodeIndex;

/// Names of a file, what they refer to, and which functions share them.
#[derive(Debug, Default)]
pub struct Semantics {
    pub(super) bindings: Vec<Binding>,
    pub(super) scopes: Vec<Scope>,
    pub(super) functions: Vec<Function>,
    pub(super) names: Vec<Option<BindingIndex>>,
    pub(super) references: Groups<Reference>,
    pub(super) captures: Groups<BindingIndex>,
    pub(super) captors: Groups<FunctionIndex>,
}

impl Semantics {
    /// Returns every binding in the order that names appear.
    pub fn bindings(
        &self,
    ) -> impl DoubleEndedIterator<Item = BindingIndex> + ExactSizeIterator + use<> {
        (0..self.bindings.len()).map(BindingIndex::new)
    }

    /// Returns a binding by index.
    #[inline]
    #[must_use]
    pub fn binding(&self, index: BindingIndex) -> Binding {
        self.bindings[index.get()]
    }

    /// Returns every scope in source order, so that each follows the one around it.
    pub fn scopes(
        &self,
    ) -> impl DoubleEndedIterator<Item = ScopeIndex> + ExactSizeIterator + use<> {
        (0..self.scopes.len()).map(ScopeIndex::new)
    }

    /// Returns a scope by index.
    #[inline]
    #[must_use]
    pub fn scope(&self, index: ScopeIndex) -> Scope {
        self.scopes[index.get()]
    }

    /// Returns the module and every function in source order, so that each follows the one around
    /// it.
    pub fn functions(
        &self,
    ) -> impl DoubleEndedIterator<Item = FunctionIndex> + ExactSizeIterator + use<> {
        (0..self.functions.len()).map(FunctionIndex::new)
    }

    /// Returns a function by index.
    #[inline]
    #[must_use]
    pub fn function(&self, index: FunctionIndex) -> Function {
        self.functions[index.get()]
    }

    /// Returns the function that a binding belongs to, which is the module for a global.
    #[must_use]
    pub fn owner(&self, index: BindingIndex) -> FunctionIndex {
        self.scope(self.binding(index).scope).function
    }

    /// Returns the binding that a name node declares or refers to, or the receiver that a function
    /// node declares.
    #[inline]
    #[must_use]
    pub fn resolve(&self, node: NodeIndex) -> Option<BindingIndex> {
        self.names[node.get()]
    }

    /// Returns the uses of a binding in source order, without its declaration.
    #[must_use]
    pub fn references(&self, index: BindingIndex) -> &[Reference] {
        self.references.get(index.get())
    }

    /// Returns the variables of enclosing functions that a function or those within it use.
    #[must_use]
    pub fn captures(&self, index: FunctionIndex) -> &[BindingIndex] {
        self.captures.get(index.get())
    }

    /// Returns the functions that capture a binding.
    #[must_use]
    pub fn captors(&self, index: BindingIndex) -> &[FunctionIndex] {
        self.captors.get(index.get())
    }
}
