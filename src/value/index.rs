use crate::index::index;

index!(
    /// Index into a file's definitions.
    pub DefinitionIndex,
    "definition index overflow"
);

index!(
    pub(super) KnownIndex,
    "value index overflow"
);
