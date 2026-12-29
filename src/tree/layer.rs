use super::walk::Parts;
use super::{ListEntry, NodeIndex, NodeKind, NodeList, Storage, Tag, TokenIndex, Tree};
use crate::token::{Token, TokenKind};

#[derive(Debug)]
pub(crate) struct Layer<'tree, 'source> {
    pub(crate) tree: &'tree Tree<'source>,
    text: Vec<u8>,
    tokens: Vec<Token>,
    storage: Storage,
}

impl<'tree, 'source> Layer<'tree, 'source> {
    pub(crate) fn new(tree: &'tree Tree<'source>) -> Self {
        Self {
            tree,
            text: Vec::new(),
            tokens: Vec::new(),
            storage: Storage::default(),
        }
    }

    pub(crate) fn push_token(&mut self, kind: TokenKind, text: &[u8]) -> TokenIndex {
        let start = self.text.len() as u32;
        self.text.extend_from_slice(text);
        let end = u32::try_from(self.text.len()).expect("added tokens are 4 GiB or larger");
        self.tokens.push(Token::new(kind, start, end));

        TokenIndex::new(self.tree.tokens.len() + self.tokens.len() - 1)
    }

    pub(crate) fn push_node(&mut self, kind: NodeKind) -> NodeIndex {
        let start = TokenIndex::new(0);
        let index = kind.store(&mut self.storage, start..start);

        NodeIndex::new(self.tree.storage.len() + index.get())
    }

    pub(crate) fn push_list(&mut self, entries: &[ListEntry]) -> NodeList {
        let list = self.storage.push_list(entries);

        list.offset(self.tree.storage.entries())
    }

    fn locate(&self, node: NodeIndex) -> (&Storage, NodeIndex) {
        match node.get().checked_sub(self.tree.storage.len()) {
            Some(index) => (&self.storage, NodeIndex::new(index)),
            None => (&self.tree.storage, node),
        }
    }

    pub(crate) fn is_original(&self, node: NodeIndex) -> bool {
        node.get() < self.tree.storage.len()
    }

    pub(crate) fn tag(&self, node: NodeIndex) -> Tag {
        let (storage, index) = self.locate(node);

        storage.record(index).tag
    }

    pub(crate) fn kind(&self, node: NodeIndex) -> NodeKind {
        let (storage, index) = self.locate(node);

        storage.kind(index)
    }

    pub(crate) fn parts(&self, node: NodeIndex) -> Parts<'_> {
        let (storage, index) = self.locate(node);

        Parts::new(storage, index)
    }

    pub(crate) fn list(&self, list: NodeList) -> &[ListEntry] {
        match (list.start as usize).checked_sub(self.tree.storage.entries()) {
            Some(start) => self.storage.list(NodeList::new(start, start + list.len())),
            None => self.tree.storage.list(list),
        }
    }

    pub(crate) fn original(&self, token: TokenIndex) -> Option<Token> {
        self.tree.tokens.get(token.get()).copied()
    }

    pub(crate) fn token(&self, token: TokenIndex) -> (TokenKind, &[u8]) {
        let (token, text) = match token.get().checked_sub(self.tree.tokens.len()) {
            Some(index) => (self.tokens[index], self.text.as_slice()),
            None => (self.tree.token(token), self.tree.source),
        };

        (token.kind, token.bytes(text))
    }
}
