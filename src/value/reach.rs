use std::ops::Range;

use super::{Definition, DefinitionIndex, Operand, Origin, Values};
use crate::flow::{BlockIndex, Flow, Operation};
use crate::groups::Groups;
use crate::semantic::{BindingIndex, BindingKind, Mutability, Semantics};
use crate::tree::NodeIndex;

pub(super) struct Reach<'flow> {
    semantics: &'flow Semantics,
    flow: &'flow Flow,
    values: &'flow mut Values,
    operands: Vec<(usize, Operand)>,
    stored: Vec<(usize, (BlockIndex, DefinitionIndex))>,
    awaited: Vec<(usize, (BlockIndex, NodeIndex))>,
    entries: Vec<Cell>,
    exits: Vec<Cell>,
    merges: Vec<Merge>,
    inputs: Vec<(BlockIndex, Reaching)>,
    path: Vec<BlockIndex>,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    binding: Option<BindingIndex>,
    reaching: Reaching,
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Reaching {
    #[default]
    Undeclared,

    Definition(DefinitionIndex),
    Merge(usize),
}

struct Merge {
    block: BlockIndex,
    inputs: Range<usize>,
    only: Option<Reaching>,
    definition: Option<DefinitionIndex>,
}

impl<'flow> Reach<'flow> {
    pub(super) fn new(
        semantics: &'flow Semantics,
        flow: &'flow Flow,
        values: &'flow mut Values,
    ) -> Self {
        let blocks = flow.len();

        Self {
            semantics,
            flow,
            values,
            operands: Vec::new(),
            stored: Vec::new(),
            awaited: Vec::new(),
            entries: vec![Cell::default(); blocks],
            exits: vec![Cell::default(); blocks],
            merges: Vec::new(),
            inputs: Vec::new(),
            path: Vec::new(),
        }
    }

    pub(super) fn run(mut self) {
        self.collect();

        let bindings = self.semantics.bindings();
        let mut stored = Groups::default();
        stored.fill(bindings.len(), self.stored.iter().copied());
        let mut awaited = Groups::default();
        awaited.fill(bindings.len(), self.awaited.iter().copied());

        for binding in bindings {
            let reads = awaited.get(binding.get());

            if !reads.is_empty() {
                self.connect(binding, stored.get(binding.get()), reads);
            }
        }

        self.values
            .operands
            .fill(self.values.definitions.len(), self.operands.iter().copied());

        self.link();
    }

    fn collect(&mut self) {
        let mut latest = vec![None; self.semantics.bindings().len()];

        for function in self.semantics.functions() {
            for block in self.flow.blocks(function) {
                for step in self.flow.steps(block) {
                    match step.operation {
                        Operation::Write(binding, _) => {
                            let Some(mutability) = self.tracked(binding) else {
                                continue;
                            };

                            let definition = self.define(binding, Origin::Write(step.node));
                            self.values.names[step.node.get()] = Some(definition);
                            latest[binding.get()] = Some((block, definition));

                            if mutability == Mutability::Reassigned {
                                self.stored.push((binding.get(), (block, definition)));
                            }
                        }

                        Operation::Read(binding) => {
                            let Some(mutability) = self.tracked(binding) else {
                                continue;
                            };

                            let is_fixed = mutability == Mutability::Fixed;

                            if let Some((origin, definition)) = latest[binding.get()]
                                && (is_fixed || origin == block)
                            {
                                self.values.names[step.node.get()] = Some(definition);
                            } else if !is_fixed
                                && self.flow.block(block).is_reachable
                                && self.semantics.owner(binding) == function
                            {
                                self.awaited.push((binding.get(), (block, step.node)));
                            }
                        }

                        _ => {}
                    }
                }
            }
        }
    }

    fn tracked(&self, binding: BindingIndex) -> Option<Mutability> {
        let binding = self.semantics.binding(binding);

        (binding.kind != BindingKind::Global && binding.mutability != Mutability::Shared)
            .then_some(binding.mutability)
    }

    fn define(&mut self, binding: BindingIndex, origin: Origin) -> DefinitionIndex {
        let definitions = &mut self.values.definitions;
        definitions.push(Definition { binding, origin });

        DefinitionIndex::new(definitions.len() - 1)
    }

    fn connect(
        &mut self,
        binding: BindingIndex,
        stored: &[(BlockIndex, DefinitionIndex)],
        reads: &[(BlockIndex, NodeIndex)],
    ) {
        self.merges.clear();
        self.inputs.clear();

        for (block, definition) in stored {
            self.exits[block.get()] = Cell {
                binding: Some(binding),
                reaching: Reaching::Definition(*definition),
            };
        }

        for (block, _) in reads {
            self.enter(binding, *block);
        }

        let mut position = 0;

        while let Some(merge) = self.merges.get(position) {
            let start = self.inputs.len();

            for block in self.flow.predecessors(merge.block) {
                if self.flow.block(*block).is_reachable {
                    let reaching = self.leave(binding, *block);
                    self.inputs.push((*block, reaching));
                }
            }

            self.merges[position].inputs = start..self.inputs.len();
            position += 1;
        }

        self.simplify();
        self.define_merges(binding);

        for (block, node) in reads {
            let reaching = self.enter(binding, *block);
            self.values.names[node.get()] = self.definition(reaching);
        }
    }

    fn leave(&mut self, binding: BindingIndex, block: BlockIndex) -> Reaching {
        let exit = self.exits[block.get()];

        if exit.binding == Some(binding) {
            exit.reaching
        } else {
            self.enter(binding, block)
        }
    }

    fn enter(&mut self, binding: BindingIndex, mut block: BlockIndex) -> Reaching {
        let mark = self.path.len();

        let reaching = loop {
            let entry = self.entries[block.get()];

            if entry.binding == Some(binding) {
                break entry.reaching;
            }

            self.path.push(block);

            let mut predecessors = self
                .flow
                .predecessors(block)
                .iter()
                .filter(|block| self.flow.block(**block).is_reachable);

            let Some(predecessor) = predecessors.next() else {
                break Reaching::Undeclared;
            };

            if predecessors.next().is_some() {
                self.merges.push(Merge {
                    block,
                    inputs: 0..0,
                    only: None,
                    definition: None,
                });

                break Reaching::Merge(self.merges.len() - 1);
            }

            let exit = self.exits[predecessor.get()];

            if exit.binding == Some(binding) {
                break exit.reaching;
            }

            block = *predecessor;
        };

        for block in self.path.drain(mark..) {
            self.entries[block.get()] = Cell {
                binding: Some(binding),
                reaching,
            };
        }

        reaching
    }

    fn simplify(&mut self) {
        let mut is_changed = true;

        while is_changed {
            is_changed = false;

            for position in 0..self.merges.len() {
                if self.merges[position].only.is_none()
                    && let Some(only) = self.only_input(position)
                {
                    self.merges[position].only = Some(only);
                    is_changed = true;
                }
            }
        }
    }

    fn only_input(&self, position: usize) -> Option<Reaching> {
        let mut inputs = self.inputs[self.merges[position].inputs.clone()]
            .iter()
            .map(|(_, reaching)| self.simplified(*reaching))
            .filter(|reaching| *reaching != Reaching::Merge(position));

        let first = inputs.next()?;

        inputs.all(|input| input == first).then_some(first)
    }

    fn simplified(&self, mut reaching: Reaching) -> Reaching {
        while let Reaching::Merge(position) = reaching
            && let Some(only) = self.merges[position].only
        {
            reaching = only;
        }

        reaching
    }

    fn define_merges(&mut self, binding: BindingIndex) {
        for position in 0..self.merges.len() {
            if self.merges[position].only.is_none() {
                let origin = Origin::Merge(self.merges[position].block);
                self.merges[position].definition = Some(self.define(binding, origin));
            }
        }

        for merge in &self.merges {
            if let Some(definition) = merge.definition {
                for (block, reaching) in &self.inputs[merge.inputs.clone()] {
                    let operand = Operand {
                        block: *block,
                        definition: self.definition(*reaching),
                    };

                    self.operands.push((definition.get(), operand));
                }
            }
        }
    }

    fn definition(&self, reaching: Reaching) -> Option<DefinitionIndex> {
        match self.simplified(reaching) {
            Reaching::Undeclared => None,
            Reaching::Definition(definition) => Some(definition),
            Reaching::Merge(position) => self.merges[position].definition,
        }
    }

    fn link(self) {
        let values = self.values;

        let reads: Vec<_> = self
            .semantics
            .functions()
            .flat_map(|function| self.flow.blocks(function))
            .flat_map(|block| self.flow.steps(block))
            .filter(|step| matches!(step.operation, Operation::Read(_)))
            .filter_map(|step| Some((values.names[step.node.get()]?.get(), step.node)))
            .collect();

        values
            .reads
            .fill(values.definitions.len(), reads.iter().copied());

        let mut pending: Vec<_> = values
            .definitions()
            .filter(|definition| {
                let binding = values.definition(*definition).binding;

                !values.reads(*definition).is_empty() || !self.semantics.captors(binding).is_empty()
            })
            .collect();

        values.used.resize(values.definitions.len(), false);

        while let Some(definition) = pending.pop() {
            if !values.used[definition.get()] {
                values.used[definition.get()] = true;

                pending.extend(
                    values
                        .operands
                        .get(definition.get())
                        .iter()
                        .filter_map(|operand| operand.definition),
                );
            }
        }
    }
}
