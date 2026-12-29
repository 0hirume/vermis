use std::iter;

use super::context::Context;
use super::index::Label;
use super::{Block, BlockIndex, Effects, Exit, Flow, Operation, Source, Step};
use crate::semantic::{Function, FunctionIndex, Semantics};
use crate::tree::{NodeIndex, NodeKind, Tree};

/// Traces what every function of a file does.
///
/// `semantics` must describe the same tree.
#[must_use]
pub fn trace(tree: &Tree<'_>, semantics: &Semantics) -> Flow {
    trace_with(tree, semantics, Flow::default())
}

/// Traces what every function does like [`trace`], reusing the memory of an earlier result.
#[must_use]
pub fn trace_with(tree: &Tree<'_>, semantics: &Semantics, mut flow: Flow) -> Flow {
    flow.functions.clear();
    flow.blocks.clear();
    flow.steps.clear();
    flow.effects.clear();
    flow.effects.resize(tree.nodes().len(), Effects::NONE);
    flow.locations.clear();
    flow.locations.resize(tree.nodes().len(), None);

    let mut builder = Builder {
        context: Context {
            tree,
            semantics,
            function: FunctionIndex::new(0),
        },
        flow,
        pending: Vec::new(),
        blocks: Vec::new(),
        labels: Vec::new(),
        loops: Vec::new(),
        start: 0,
        is_open: false,
    };

    for function in semantics.functions() {
        builder.context.function = function;
        builder.function(semantics.function(function));
    }

    builder.finish()
}

pub(super) struct Builder<'tree> {
    pub(super) context: Context<'tree>,
    flow: Flow,
    pub(super) pending: Vec<Task>,
    blocks: Vec<(u32, u32, Exit<Label>)>,
    labels: Vec<u32>,
    pub(super) loops: Vec<Loop>,
    start: u32,
    is_open: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Loop {
    pub(super) next: Label,
    pub(super) after: Label,
}

#[derive(Clone, Copy)]
pub(super) enum Task {
    Visit(NodeIndex),

    Test {
        condition: NodeIndex,
        truthy: Label,
        falsy: Label,
    },

    Step(Step),
    Exit(Exit<Label>),
    Start(Label),
    EndLoop,
}

pub(super) fn perform(node: NodeIndex, operation: Operation, effects: Effects) -> Task {
    Task::Step(Step {
        node,
        operation,
        effects,
    })
}

impl Builder<'_> {
    fn function(&mut self, function: Function) {
        self.flow.functions.push(self.flow.blocks.len() as u32);
        self.labels.clear();
        self.open();

        match self.context.kind(function.node) {
            NodeKind::Root { block, .. } => self.schedule([Task::Visit(block)]),

            NodeKind::Function {
                parameters,
                body: Some(body),
                ..
            } => {
                self.parameters(function.node, parameters);
                self.schedule([Task::Visit(body)]);
            }

            _ => {}
        }

        while let Some(task) = self.pending.pop() {
            self.run(task);
        }

        self.exit(Exit::Return(None));
        self.append_blocks();
    }

    fn parameters(&mut self, function: NodeIndex, parameters: NodeIndex) {
        let parameters = match self.context.kind(parameters) {
            NodeKind::Parameters { parameters, .. } => self.context.list(parameters),
            _ => &[],
        };

        let names = parameters.iter().map(|entry| entry.node);

        for node in iter::once(function).chain(names) {
            if let Some(step) = self.context.write(node, Source::External) {
                self.step(step);
            }
        }
    }

    fn run(&mut self, task: Task) {
        match task {
            Task::Visit(node) => {
                self.locate(node);
                self.visit(node);
            }

            Task::Test {
                condition,
                truthy,
                falsy,
            } => {
                self.locate(condition);
                self.test(condition, truthy, falsy);
            }

            Task::Step(step) => self.step(step),
            Task::Exit(exit) => self.exit(exit),

            Task::Start(label) => {
                self.exit(Exit::Jump(label));
                self.labels[label.get()] = self.blocks.len() as u32;
                self.open();
            }

            Task::EndLoop => {
                self.loops.pop();
            }
        }
    }

    fn open(&mut self) {
        self.start = self.flow.steps.len() as u32;
        self.is_open = true;
    }

    fn exit(&mut self, exit: Exit<Label>) {
        if self.is_open {
            let end = self.flow.steps.len() as u32;
            self.blocks.push((self.start, end, exit));
            self.is_open = false;
        }
    }

    fn locate(&mut self, node: NodeIndex) {
        if !self.is_open {
            self.open();
        }

        let block = self.flow.blocks.len() + self.blocks.len();
        self.flow.locations[node.get()].get_or_insert(BlockIndex::new(block));
    }

    pub(super) fn step(&mut self, step: Step) {
        self.locate(step.node);
        self.flow.effects[step.node.get()] |= step.effects;
        self.flow.steps.push(step);
    }

    pub(super) fn schedule(&mut self, tasks: impl IntoIterator<Item = Task>) {
        let mark = self.pending.len();
        self.pending.extend(tasks);
        self.pending[mark..].reverse();
    }

    pub(super) fn label(&mut self) -> Label {
        self.labels.push(0);

        Label::new(self.labels.len() - 1)
    }

    pub(super) fn leave(&mut self, node: NodeIndex, exit: Exit<Label>) {
        self.flow.effects[node.get()] |= Effects::EXITS;
        self.schedule([Task::Exit(exit)]);
    }

    fn append_blocks(&mut self) {
        let first = self.flow.blocks.len();
        let labels = &self.labels;
        let target = |label: Label| BlockIndex::new(first + labels[label.get()] as usize);

        let blocks = self.blocks.drain(..).map(|(start, end, exit)| Block {
            start,
            end,
            exit: exit.map(target),
            is_reachable: false,
        });

        self.flow.blocks.extend(blocks);
        self.flow.blocks[first].is_reachable = true;

        for index in first..self.flow.blocks.len() {
            let block = self.flow.blocks[index];

            if block.is_reachable {
                for successor in block.exit.successors() {
                    self.flow.blocks[successor.get()].is_reachable = true;
                }
            }
        }
    }

    fn finish(self) -> Flow {
        let mut flow = self.flow;
        flow.functions.push(flow.blocks.len() as u32);

        let edges: Vec<_> = flow
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(index, block)| {
                let successors = block.exit.successors();

                successors.map(move |successor| (successor.get(), BlockIndex::new(index)))
            })
            .collect();

        flow.predecessors
            .fill(flow.blocks.len(), edges.iter().copied());

        flow
    }
}
