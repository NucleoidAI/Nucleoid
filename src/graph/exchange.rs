use super::{Graph, GraphNode, NodeKey, ShapeKey};
use crate::positioned::{self, Placement, Removal, Restore};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShapePlace {
    dependents: Placement,
    dependencies: Option<Placement>,
}

impl Graph {
    #[must_use]
    pub(crate) fn exchange_node(
        &mut self,
        key: &NodeKey,
        image: Restore<GraphNode>,
    ) -> Option<Restore<GraphNode>> {
        self.forget_assigner(key);
        let displaced = positioned::exchange(&mut self.nodes, key, image);
        if let (Some(assigners), Some(node)) = (&mut self.assigners, self.nodes.get(key)) {
            assigners.note(node);
        }
        displaced
    }

    #[must_use]
    pub(crate) fn take_dependent(
        &mut self,
        source: &NodeKey,
        dependent: &NodeKey,
    ) -> Option<usize> {
        let (index, _) = self
            .nodes
            .get_mut(source)?
            .dependents
            .shift_remove_full(dependent)?;
        Some(index)
    }

    #[must_use]
    pub(crate) fn place_dependent(
        &mut self,
        source: &NodeKey,
        dependent: NodeKey,
        index: usize,
    ) -> bool {
        self.nodes
            .get_mut(source)
            .is_some_and(|node| positioned::place(&mut node.dependents, dependent, index))
    }

    #[must_use]
    pub(crate) fn add_dependent(&mut self, source: &NodeKey, dependent: NodeKey) -> bool {
        self.nodes
            .get_mut(source)
            .is_some_and(|node| node.dependents.insert(dependent))
    }

    #[must_use]
    pub(crate) fn take_shape_dependency(
        &mut self,
        source: &ShapeKey,
        target: &NodeKey,
    ) -> Option<ShapePlace> {
        let removal = source.removal();
        let dependents =
            positioned::take_member(&mut self.shape_dependents, source, target, removal)?;
        let dependencies =
            positioned::take_member(&mut self.shape_dependencies, target, source, Removal::Shift);
        if !self.shape_dependents.contains_key(source) {
            self.forget_place(source);
        }
        Some(ShapePlace {
            dependents,
            dependencies,
        })
    }

    #[must_use]
    pub(crate) fn place_shape_dependency(
        &mut self,
        source: &ShapeKey,
        target: &NodeKey,
        place: ShapePlace,
    ) -> bool {
        let placed = positioned::place_member(
            &mut self.shape_dependents,
            source.clone(),
            target.clone(),
            place.dependents,
        );
        self.note_place(source);
        if let (true, Some(dependencies)) = (placed, place.dependencies) {
            let mirrored = positioned::place_member(
                &mut self.shape_dependencies,
                target.clone(),
                source.clone(),
                dependencies,
            );
            debug_assert!(mirrored);
        }
        placed
    }
}
