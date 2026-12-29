use crate::index::index;

index!(
    /// Index into a file's blocks.
    pub BlockIndex,
    "block index overflow"
);

index!(
    pub(super) Label,
    "label index overflow"
);
