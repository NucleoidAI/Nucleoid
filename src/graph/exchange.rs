use super::{Graph, GraphNode, NodeKey, ShapeKey};
use crate::positioned::{self, Placement, Restore};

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
        positioned::exchange(&mut self.nodes, key, image)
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
        let dependents = positioned::take_member(&mut self.shape_dependents, source, target)?;
        let dependencies = positioned::take_member(&mut self.shape_dependencies, target, source);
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
