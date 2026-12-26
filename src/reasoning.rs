mod rules;
mod traversal;

use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::graph::{GraphNode, NodeKey, NodeKind, ShapeKey};
use crate::lang::ast::SetOperation;
use crate::nuc::Nuc;
use crate::number;
use crate::runtime::Runtime;
use crate::transaction::{Origin, Start};
use crate::value::Value;
use rules::held;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Why,
    Affects,
    Stated,
    Derived,
    Diff,
    Nodes,
    Holds,
    Edges,
    Origins,
    Outcomes,
    Indegrees,
    Distances,
    Isolated,
    Entries,
    Intermediates,
    Junctions,
    Frontier,
    Nearest,
    Farthest,
}

impl Stage {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Stage> {
        match name {
            "why" => Some(Stage::Why),
            "affects" => Some(Stage::Affects),
            "stated" => Some(Stage::Stated),
            "derived" => Some(Stage::Derived),
            _ => None,
        }
    }

    pub(crate) fn direction(self) -> Option<Direction> {
        match self {
            Stage::Why => Some(Direction::Dependencies),
            Stage::Affects => Some(Direction::Dependents),
            Stage::Stated
            | Stage::Derived
            | Stage::Diff
            | Stage::Nodes
            | Stage::Holds
            | Stage::Edges
            | Stage::Origins
            | Stage::Outcomes
            | Stage::Indegrees
            | Stage::Distances
            | Stage::Isolated
            | Stage::Entries
            | Stage::Intermediates
            | Stage::Junctions
            | Stage::Frontier
            | Stage::Nearest
            | Stage::Farthest => None,
        }
    }

    pub(crate) fn projection(self) -> Option<Projection> {
        match self {
            Stage::Nodes => Some(Projection::Field(StepField::Node)),
            Stage::Holds => Some(Projection::Field(StepField::Holds)),
            Stage::Edges => Some(Projection::Edges),
            Stage::Indegrees => Some(Projection::Field(StepField::Indegree)),
            Stage::Distances => Some(Projection::Distances),
            Stage::Entries => Some(Projection::Entries),
            Stage::Why
            | Stage::Affects
            | Stage::Stated
            | Stage::Derived
            | Stage::Diff
            | Stage::Origins
            | Stage::Outcomes
            | Stage::Isolated
            | Stage::Intermediates
            | Stage::Junctions
            | Stage::Frontier
            | Stage::Nearest
            | Stage::Farthest => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Why => "why",
            Stage::Affects => "affects",
            Stage::Stated => "stated",
            Stage::Derived => "derived",
            Stage::Diff => "diff",
            Stage::Nodes => "nodes",
            Stage::Holds => "holds",
            Stage::Edges => "edges",
            Stage::Origins => "origins",
            Stage::Outcomes => "outcomes",
            Stage::Indegrees => "indegrees",
            Stage::Distances => "distances",
            Stage::Isolated => "isolated",
            Stage::Entries => "entries",
            Stage::Intermediates => "intermediates",
            Stage::Junctions => "junctions",
            Stage::Frontier => "frontier",
            Stage::Nearest => "nearest",
            Stage::Farthest => "farthest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Stated,
    Derived,
}

impl StepState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            StepState::Stated => "stated",
            StepState::Derived => "derived",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Step {
    pub node: NodeKey,
    pub value: Value,
    pub rule: String,
    pub state: StepState,
    pub from: Vec<NodeKey>,
}

impl Step {
    fn is_junction(&self) -> bool {
        self.from.len() >= 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Origins,
    Outcomes,
    Isolated,
    Intermediates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepField {
    Node,
    Holds,
    Indegree,
}

impl StepField {
    pub(crate) fn of(self, step: &Step) -> Value {
        match self {
            StepField::Node => Value::string(step.node.to_string()),
            StepField::Holds => step.value.clone(),
            StepField::Indegree => Value::Number(number::from_usize(step.from.len())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Projection {
    Field(StepField),
    Edges,
    Distances,
    Entries,
}

impl Projection {
    pub(crate) fn width(self, step: &Step) -> usize {
        match self {
            Projection::Field(_) | Projection::Distances | Projection::Entries => 1,
            Projection::Edges => step.from.len(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Dependencies,
    Dependents,
}

impl Selection {
    #[must_use]
    pub fn keys(&self) -> Vec<NodeKey> {
        self.steps.iter().map(|step| step.node.clone()).collect()
    }

    pub(crate) fn combined(mut self, operation: SetOperation, other: &Selection) -> Selection {
        let members = other.members();
        self.steps
            .retain(|step| operation.keeps(members.contains(&step.node)));
        self
    }

    pub(crate) fn union(mut self, other: Selection) -> Selection {
        let added = other.combined(SetOperation::Except, &self);
        self.steps.extend(added.steps);
        self
    }

    pub(crate) fn xor(self, other: Selection) -> Selection {
        let kept = self.clone().combined(SetOperation::Except, &other);
        kept.union(other.combined(SetOperation::Except, &self))
    }

    fn filtered(mut self, state: StepState) -> Self {
        // The source already observed every step, including excluded ones.
        self.steps.retain(|step| step.state == state);
        self
    }

    fn members(&self) -> HashSet<&NodeKey> {
        self.steps.iter().map(|step| &step.node).collect()
    }

    fn frontier_mask(&self) -> Vec<bool> {
        let selected = self.members();
        self.steps
            .iter()
            .map(|step| step.from.iter().any(|input| !selected.contains(input)))
            .collect()
    }
}

fn retain_marked<T>(items: &mut Vec<T>, mask: &[bool]) {
    debug_assert_eq!(items.len(), mask.len());
    let mut keep = mask.iter().copied();
    items.retain(|_| keep.next() == Some(true));
}

#[derive(Debug, Clone)]
pub(crate) struct Ranked {
    selection: Selection,
    distances: Vec<usize>,
    direction: Direction,
}

impl Ranked {
    pub(crate) fn unwalked(selection: Selection) -> Self {
        let distances = vec![0; selection.steps.len()];
        Ranked {
            selection,
            distances,
            direction: Direction::Dependencies,
        }
    }

    pub(crate) fn within(self, limit: usize) -> Self {
        self.retained(|_, distance| distance <= limit)
    }

    fn extreme(self, choose: impl Fn(usize, usize) -> usize) -> Self {
        let Some(bound) = self.distances.iter().copied().reduce(choose) else {
            return self;
        };
        self.retained(|_, distance| distance == bound)
    }

    pub(crate) fn into_selection(self) -> Selection {
        self.selection
    }

    pub(crate) fn combined(self, operation: SetOperation, other: &Selection) -> Self {
        let members = other.members();
        self.retained(|step, _| operation.keeps(members.contains(&step.node)))
    }

    pub(crate) fn union(mut self, other: Ranked) -> Self {
        debug_assert_eq!(self.selection.steps.len(), self.distances.len());
        let added = other.combined(SetOperation::Except, &self.selection);
        self.selection.steps.extend(added.selection.steps);
        self.distances.extend(added.distances);
        self
    }

    pub(crate) fn xor(self, other: Ranked) -> Self {
        let kept = self
            .clone()
            .combined(SetOperation::Except, &other.selection);
        kept.union(other.combined(SetOperation::Except, &self.selection))
    }

    fn filtered(self, state: StepState) -> Self {
        self.retained(|step, _| step.state == state)
    }

    fn frontier(mut self) -> Self {
        let mask = self.selection.frontier_mask();
        retain_marked(&mut self.selection.steps, &mask);
        retain_marked(&mut self.distances, &mask);
        self
    }

    fn retained(self, keep: impl Fn(&Step, usize) -> bool) -> Self {
        debug_assert_eq!(self.selection.steps.len(), self.distances.len());
        let (steps, distances) = self
            .selection
            .steps
            .into_iter()
            .zip(self.distances)
            .filter(|(step, distance)| keep(step, *distance))
            .unzip();
        Ranked {
            selection: Selection { steps },
            distances,
            direction: self.direction,
        }
    }
}

impl Runtime {
    pub(crate) fn selection_of(&mut self, keys: Vec<NodeKey>) -> Selection {
        let mut steps = Vec::new();

        for key in keys {
            self.track_shape(&ShapeKey::Node(key.clone()));

            if let Some(step) = self.step(&key) {
                steps.push(step);
            }
        }

        Selection { steps }
    }

    pub(crate) fn model_keys(&self) -> Vec<NodeKey> {
        self.graph
            .nodes()
            .filter(|node| self.selectable(node))
            .map(|node| node.key.clone())
            .collect()
    }

    fn selectable(&self, node: &GraphNode) -> bool {
        node.kind != NodeKind::Pending && !self.graph.is_observer(&node.key)
    }

    pub(crate) fn apply_stage(
        &mut self,
        stage: Stage,
        mut selection: Selection,
    ) -> Result<Selection> {
        Ok(match stage {
            Stage::Stated => selection.filtered(StepState::Stated),
            Stage::Derived => selection.filtered(StepState::Derived),
            Stage::Diff => {
                let origin = self.origin()?;
                selection.steps.retain(|step| self.changed(&origin, step));
                selection
            }
            Stage::Why => self.traverse(&selection, Direction::Dependencies),
            Stage::Affects => self.traverse(&selection, Direction::Dependents),
            Stage::Origins => self.ended(selection, End::Origins),
            Stage::Outcomes => self.ended(selection, End::Outcomes),
            Stage::Isolated => self.ended(selection, End::Isolated),
            Stage::Intermediates => self.ended(selection, End::Intermediates),
            Stage::Junctions => {
                selection.steps.retain(Step::is_junction);
                selection
            }
            Stage::Frontier => {
                let mask = selection.frontier_mask();
                retain_marked(&mut selection.steps, &mask);
                selection
            }
            Stage::Nearest
            | Stage::Farthest
            | Stage::Nodes
            | Stage::Holds
            | Stage::Edges
            | Stage::Indegrees
            | Stage::Distances
            | Stage::Entries => selection,
        })
    }

    pub(crate) fn apply_ranked(&mut self, stage: Stage, ranked: Ranked) -> Result<Ranked> {
        Ok(match stage {
            Stage::Stated => ranked.filtered(StepState::Stated),
            Stage::Derived => ranked.filtered(StepState::Derived),
            Stage::Diff => {
                let origin = self.origin()?;
                ranked.retained(|step, _| self.changed(&origin, step))
            }
            Stage::Why => self.walk(&ranked.selection, Direction::Dependencies)?,
            Stage::Affects => self.walk(&ranked.selection, Direction::Dependents)?,
            Stage::Origins => self.ranked_ends(ranked, End::Origins),
            Stage::Outcomes => self.ranked_ends(ranked, End::Outcomes),
            Stage::Isolated => self.ranked_ends(ranked, End::Isolated),
            Stage::Intermediates => self.ranked_ends(ranked, End::Intermediates),
            Stage::Junctions => ranked.retained(|step, _| step.is_junction()),
            Stage::Frontier => ranked.frontier(),
            Stage::Nearest => ranked.extreme(usize::min),
            Stage::Farthest => ranked.extreme(usize::max),
            Stage::Nodes
            | Stage::Holds
            | Stage::Edges
            | Stage::Indegrees
            | Stage::Distances
            | Stage::Entries => ranked,
        })
    }

    fn ended(&mut self, mut selection: Selection, end: End) -> Selection {
        let kept = self.ends(&selection.steps, end);
        selection.steps.retain(|step| kept.contains(&step.node));
        selection
    }

    fn ranked_ends(&mut self, ranked: Ranked, end: End) -> Ranked {
        let kept = self.ends(&ranked.selection.steps, end);
        ranked.retained(|step, _| kept.contains(&step.node))
    }

    fn origin(&self) -> Result<Origin<'_>> {
        self.transaction
            .origin()
            .ok_or_else(|| Error::type_error("Cannot use 'diff' outside suppose"))
    }

    fn changed(&self, origin: &Origin<'_>, step: &Step) -> bool {
        let Some(kind) = self.start_kind(origin, &step.node) else {
            return true;
        };
        match held(origin, &step.node, kind) {
            Start::Unchanged => false,
            Start::Absent => !step.value.is_null(),
            Start::Held(value) => !value.same_value(&step.value),
        }
    }

    fn start_kind(&self, origin: &Origin<'_>, key: &NodeKey) -> Option<NodeKind> {
        let kind = match origin.node(key) {
            Start::Held(node) if !node.node.as_ref().is_some_and(is_reasoning) => node.kind,
            Start::Held(_) | Start::Absent => return None,
            Start::Unchanged => self.graph.retrieve(key)?.kind,
        };
        (kind != NodeKind::Pending && !origin.observed(key)).then_some(kind)
    }

    pub(crate) fn apply_path(
        &mut self,
        mut selection: Selection,
        target: &NodeKey,
        direction: Direction,
    ) -> Selection {
        let kept = self.reaching(&selection.steps, target, direction);
        selection.steps.retain(|step| kept.contains(&step.node));
        selection
    }

    pub(crate) fn ranked_path(&mut self, ranked: Ranked, target: &NodeKey) -> Ranked {
        let kept = self.reaching(&ranked.selection.steps, target, ranked.direction);
        ranked.retained(|step, _| kept.contains(&step.node))
    }
}

#[must_use]
pub fn is_reasoning(node: &Nuc) -> bool {
    let value = match node {
        Nuc::Variable(variable) => &variable.value,
        Nuc::Let(binding) => &binding.value,
        Nuc::Property(property) => &property.value,
        Nuc::Expression(expression) => &expression.tokens,
        _ => return false,
    };

    value.contains_reasoning()
}
