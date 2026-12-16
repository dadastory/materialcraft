/// The data access needed by shared function and pattern editing operations
pub trait EditableGraph {
    type Node: Clone;

    const LINKS_ARE_INPUTS: bool;
    const RELINK: bool;

    fn nodes(&self) -> &[Self::Node];
    fn nodes_mut(&mut self) -> &mut Vec<Self::Node>;
    fn id(node: &Self::Node) -> u32;
    fn position(node: &mut Self::Node) -> &mut [f32; 2];
    fn links(node: &Self::Node) -> &[Option<u32>];
    fn links_mut(node: &mut Self::Node) -> &mut [Option<u32>];
    fn result(&mut self) -> &mut Option<u32>;
    /// Pattern nodes fill the lowest free slot. Function nodes append after the greatest ID.
    fn first_insert_id(&self) -> u32;
    fn insert_with_id(&mut self, node: Self::Node, id: u32);
}
