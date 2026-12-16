use super::EditableGraph;
use materialcraft_core::{PatternGraph, PatternNode};

impl EditableGraph for PatternGraph {
    type Node = PatternNode;

    const LINKS_ARE_INPUTS: bool = false;
    const RELINK: bool = false;

    fn nodes(&self) -> &[PatternNode] {
        &self.nodes
    }
    fn nodes_mut(&mut self) -> &mut Vec<PatternNode> {
        &mut self.nodes
    }
    fn id(node: &PatternNode) -> u32 {
        node.id
    }
    fn position(node: &mut PatternNode) -> &mut [f32; 2] {
        &mut node.position
    }
    fn links(node: &PatternNode) -> &[Option<u32>] {
        &node.children
    }
    fn links_mut(node: &mut PatternNode) -> &mut [Option<u32>] {
        &mut node.children
    }
    fn result(&mut self) -> &mut Option<u32> {
        &mut self.root
    }

    fn first_insert_id(&self) -> u32 {
        1
    }

    fn insert_with_id(&mut self, mut node: PatternNode, id: u32) {
        node.id = id;
        self.nodes.push(node);
        self.root.get_or_insert(id);
    }
}
