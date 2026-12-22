use vermis::tree::{NodeIndex, Tag, TokenIndex, Tree};

use super::validation::check;

/// Parses source that must be valid.
///
/// # Panics
/// Panics on diagnostics or invalid storage.
pub(crate) fn accepted(source: &[u8]) -> Tree<'_> {
    let tree = check(source);

    assert!(
        tree.diagnostics.is_empty(),
        "{}: {:?}",
        source.escape_ascii(),
        tree.diagnostics
    );

    tree
}

/// Parses source that must be invalid.
///
/// # Panics
/// Panics if there are no diagnostics, or on invalid storage.
pub(crate) fn rejected(source: &[u8]) -> Tree<'_> {
    let tree = check(source);

    assert!(
        !tree.diagnostics.is_empty(),
        "accepted {}",
        source.escape_ascii()
    );

    tree
}

/// Finds the first node of a kind in preorder.
///
/// # Panics
/// Panics if there is none.
pub(crate) fn first(tree: &Tree<'_>, tag: Tag) -> NodeIndex {
    let mut pending = vec![tree.root()];

    while let Some(index) = pending.pop() {
        let node = tree.node(index);

        if node.tag() == tag {
            return index;
        }

        let mark = pending.len();
        pending.extend(node.children());
        pending[mark..].reverse();
    }

    panic!("no {tag:?} in {}", tree.source.escape_ascii());
}

/// Returns fields of a node that must have the given kind.
macro_rules! fields {
    ($tree:expr, $index:expr, $kind:ident { $($field:ident),+ }) => {
        match $tree.node($index).kind() {
            vermis::tree::NodeKind::$kind { $($field,)+ .. } => ($($field),+),
            kind => panic!("expected {}, found {kind:?}", stringify!($kind)),
        }
    };
}

pub(crate) use fields;

/// Returns a token's source bytes.
pub(crate) fn spelling<'source>(tree: &Tree<'source>, token: TokenIndex) -> &'source [u8] {
    tree.token(token).bytes(tree.source)
}

/// Returns the message of every diagnostic.
pub(crate) fn messages(tree: &Tree<'_>) -> Vec<&'static str> {
    tree.diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
}
