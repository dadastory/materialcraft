use super::{HashMap, NodeId, NodeResult};

#[derive(Default)]
pub(crate) struct HeldPictures {
    pub epoch: u64,
    pub scope: (u64, usize, [u32; 2]),
    pub nodes: HashMap<NodeId, NodeResult>,
}
