use super::{Access, BindingIndex, FunctionIndex, Mutability, Reference, Semantics};

impl Semantics {
    pub(super) fn link(&mut self, references: &[(BindingIndex, Reference)]) {
        let grouped = references
            .iter()
            .map(|(binding, reference)| (binding.get(), *reference));

        self.references.fill(self.bindings.len(), grouped);
        let mut captures = Vec::new();
        let mut latest = vec![None; self.functions.len()];

        for binding in self.bindings() {
            self.bindings[binding.get()].mutability = self.mutability(binding);
            self.capture(binding, &mut latest, &mut captures);
        }

        self.captures.fill(
            self.functions.len(),
            captures
                .iter()
                .map(|(function, binding)| (function.get(), *binding)),
        );

        self.captors.fill(
            self.bindings.len(),
            captures
                .iter()
                .map(|(function, binding)| (binding.get(), *function)),
        );
    }

    fn mutability(&self, binding: BindingIndex) -> Mutability {
        let owner = self.owner(binding);

        self.references(binding)
            .iter()
            .filter(|reference| reference.access.is_reassignment())
            .map(|reference| {
                if self.scope(reference.scope).function == owner {
                    Mutability::Reassigned
                } else {
                    Mutability::Shared
                }
            })
            .max()
            .unwrap_or(Mutability::Fixed)
    }

    fn capture(
        &self,
        binding: BindingIndex,
        latest: &mut [Option<BindingIndex>],
        captures: &mut Vec<(FunctionIndex, BindingIndex)>,
    ) {
        if !self.binding(binding).kind.is_variable() {
            return;
        }

        let owner = self.owner(binding);

        for reference in self.references(binding) {
            if reference.access == Access::Inspect {
                continue;
            }

            let mut function = self.scope(reference.scope).function;

            while function != owner
                && latest[function.get()].replace(binding) != Some(binding)
                && let Some(parent) = self.function(function).parent
            {
                captures.push((function, binding));
                function = parent;
            }
        }
    }
}
