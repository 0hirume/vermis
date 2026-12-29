/// Number of chains that names are spread over.
const CHAINS: u32 = 1024;

/// Names visible at one position in the source, with what each stands for.
pub(crate) struct Names<'source, T> {
    entries: Vec<Entry<'source, T>>,

    /// Number of entries up to the innermost one in each chain.
    chains: Vec<u32>,
}

struct Entry<'source, T> {
    name: &'source [u8],
    value: T,
    chain: u32,

    /// Number of entries up to the next one in the chain.
    outer: u32,
}

/// Names to restore at the end of a scope.
#[derive(Clone, Copy)]
pub(crate) struct Mark(usize);

impl<'source, T> Names<'source, T> {
    /// Creates an empty scope, reusing `chains` that [`Self::into_chains`] returned.
    pub(crate) fn new(mut chains: Vec<u32>) -> Self {
        chains.resize(CHAINS as usize, 0);

        Self {
            entries: Vec::new(),
            chains,
        }
    }

    /// Releases the chains, which are empty once every scope has ended.
    pub(crate) fn into_chains(self) -> Vec<u32> {
        debug_assert!(self.entries.is_empty());

        self.chains
    }

    pub(crate) fn enter(&self) -> Mark {
        Mark(self.entries.len())
    }

    /// Removes names declared since the scope began.
    pub(crate) fn leave(&mut self, mark: Mark) {
        for entry in self.entries.drain(mark.0..).rev() {
            self.chains[entry.chain as usize] = entry.outer;
        }
    }

    /// Brings a name into scope for the rest of the enclosing scope.
    pub(crate) fn declare(&mut self, name: &'source [u8], value: T) {
        let chain = chain(name);
        let outer = self.chains[chain as usize];

        self.entries.push(Entry {
            name,
            value,
            chain,
            outer,
        });

        self.chains[chain as usize] = self.entries.len() as u32;
    }

    pub(crate) fn resolve(&self, name: &[u8], is_match: impl Fn(&T) -> bool) -> Option<&T> {
        let mut count = self.chains[chain(name) as usize] as usize;

        while let Some(index) = count.checked_sub(1) {
            let entry = &self.entries[index];

            if entry.name == name && is_match(&entry.value) {
                return Some(&entry.value);
            }

            count = entry.outer as usize;
        }

        None
    }
}

/// Returns the chain that holds declarations of `name`.
fn chain(name: &[u8]) -> u32 {
    let hash = name.iter().fold(0_u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    });

    (hash ^ hash >> 15) % CHAINS
}
