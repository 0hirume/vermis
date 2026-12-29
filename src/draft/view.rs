use std::collections::HashMap;

use super::edit::Edit;
use super::writer::Writer;
use crate::emitter::Output;
use crate::tree::{Layer, ListEntry, NodeIndex, NodeKind, NodeList, Tag, Tree};

/// Changes to a tree, which itself stays as it is.
///
/// New nodes share the index types of the tree, so that each can hold the other. A node may be used
/// in several places, and its edits apply in all of them.
///
/// Emitting keeps the source of everything that is not edited, down to its comments and whitespace.
/// Parentheses are added where precedence requires them. The tree should have no diagnostics, as
/// malformed syntax can leave out tokens.
///
/// Analyses describe a tree rather than a draft. To analyze changed code, parse the text of its
/// [`Output`], whose map leads back to the original source. Moved code can refer to other variables
/// there, as names are resolved where the code ends up.
#[derive(Debug)]
pub struct Draft<'tree, 'source> {
    pub(super) layer: Layer<'tree, 'source>,
    pub(super) edits: HashMap<NodeIndex, Edit>,
}

impl<'tree, 'source> Draft<'tree, 'source> {
    /// Creates a draft without changes.
    #[must_use]
    pub fn new(tree: &'tree Tree<'source>) -> Self {
        Self {
            layer: Layer::new(tree),
            edits: HashMap::new(),
        }
    }

    /// Returns the kind of a new or original node, without its fields.
    #[must_use]
    pub fn tag(&self, node: NodeIndex) -> Tag {
        self.layer.tag(node)
    }

    /// Returns the syntax of a new or original node, without its edits.
    #[must_use]
    pub fn kind(&self, node: NodeIndex) -> NodeKind {
        self.layer.kind(node)
    }

    /// Returns the entries of a new or original list, without their edits.
    #[must_use]
    pub fn list(&self, list: NodeList) -> &[ListEntry] {
        self.layer.list(list)
    }

    /// Writes the code with every edit made.
    ///
    /// # Panics
    /// Panics if the code is 4 GiB or larger.
    #[must_use]
    pub fn emit(&self) -> Output<'source> {
        Writer::new(self).run()
    }
}
