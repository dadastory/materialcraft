use crate::NodeResult;
use materialcraft_core::NodeId;
use std::collections::BTreeMap;

/// What the editor is viewing and the measured costs from its previous cook.
pub struct CookObserver<'a> {
    pub focus: Option<NodeId>,
    pub previous_ms: BTreeMap<NodeId, f32>,
    pub finished: &'a (dyn Fn(NodeId, &NodeResult) + Sync),
}
