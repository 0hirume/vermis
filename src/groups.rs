#[derive(Debug)]
pub(crate) struct Groups<T> {
    starts: Vec<u32>,
    items: Vec<T>,
}

impl<T: Copy> Groups<T> {
    pub(crate) fn fill(
        &mut self,
        count: usize,
        items: impl DoubleEndedIterator<Item = (usize, T)> + Clone,
    ) {
        self.starts.clear();
        self.starts.resize(count + 1, 0);
        self.items.clear();

        for (group, item) in items.clone() {
            self.starts[group] += 1;
            self.items.push(item);
        }

        let mut end = 0;

        for start in &mut self.starts {
            end += *start;
            *start = end;
        }

        for (group, item) in items.rev() {
            let start = &mut self.starts[group];
            *start -= 1;
            self.items[*start as usize] = item;
        }
    }

    pub(crate) fn get(&self, group: usize) -> &[T] {
        let start = self.starts[group] as usize;
        let end = self.starts[group + 1] as usize;

        &self.items[start..end]
    }
}

impl<T> Default for Groups<T> {
    fn default() -> Self {
        Self {
            starts: Vec::new(),
            items: Vec::new(),
        }
    }
}
