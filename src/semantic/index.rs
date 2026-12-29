use crate::index::index;

index!(
    /// Index into a file's bindings.
    pub BindingIndex,
    "binding index overflow"
);

index!(
    /// Index into a file's functions, where the module comes first.
    pub FunctionIndex,
    "function index overflow"
);

index!(
    /// Index into a file's scopes, where that of the module comes first.
    pub ScopeIndex,
    "scope index overflow"
);
