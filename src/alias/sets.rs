#[derive(Debug, Default)]
pub(super) struct Sets {
    parents: Vec<u32>,
    sizes: Vec<u32>,
    escaped: Vec<bool>,
}

impl Sets {
    pub(super) fn reset(&mut self, count: usize) {
        self.parents.clear();
        self.parents.extend(0..count as u32);
        self.sizes.clear();
        self.sizes.resize(count, 1);
        self.escaped.clear();
        self.escaped.resize(count, false);
    }

    pub(super) fn find(&mut self, element: usize) -> usize {
        let mut element = element as u32;

        while self.parents[element as usize] != element {
            let parent = self.parents[element as usize];
            self.parents[element as usize] = self.parents[parent as usize];
            element = parent;
        }

        element as usize
    }

    pub(super) fn join(&mut self, first: usize, second: usize) {
        let first = self.find(first);
        let second = self.find(second);

        if first == second {
            return;
        }

        let (root, child) = if self.sizes[first] < self.sizes[second] {
            (second, first)
        } else {
            (first, second)
        };

        self.parents[child] = root as u32;
        self.sizes[root] += self.sizes[child];
        self.escaped[root] |= self.escaped[child];
    }

    pub(super) fn escape(&mut self, element: usize) {
        let root = self.find(element);
        self.escaped[root] = true;
    }

    pub(super) fn is_escaped(&self, root: usize) -> bool {
        self.escaped[root]
    }
}
