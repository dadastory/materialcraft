use super::{WireRef, wire_id};
use craft_ui::graph::{NodeId as GraphNodeId, PortRef, Wire};
use materialcraft_engine::Session;
use materialcraft_engine::core::{Graph, GraphData, GraphIndex, NodeId};
use materialcraft_engine::eval::{Port, ports_with_connections};
use std::collections::HashMap;
use std::sync::{Arc, Weak};

type NodePorts = (Arc<[Port]>, Arc<[Port]>);

/// The authored rows, ports and connections shared by successive frames of the material canvas.
pub(super) struct CanvasTopology {
    document: u64,
    revision: u64,
    library: u64,
    graph: Weak<GraphData>,
    pub ids: Vec<NodeId>,
    pub rows: HashMap<NodeId, usize>,
    pub ports: Vec<NodePorts>,
    pub wires: Vec<Wire>,
    pub refs: Vec<WireRef>,
}

impl CanvasTopology {
    pub fn matches(&self, session: &Session, graph: &Graph) -> bool {
        self.document == session.document_id
            && self.revision == session.revision()
            && self.library == session.library_generation()
            && self.graph.ptr_eq(&graph.weak_snapshot())
    }

    pub fn new(session: &Session, graph: &Graph) -> Self {
        let index = GraphIndex::new(graph);
        let mut topology = Self {
            document: session.document_id,
            revision: session.revision(),
            library: session.library_generation(),
            graph: graph.weak_snapshot(),
            ids: Vec::with_capacity(graph.nodes.len()),
            rows: HashMap::with_capacity(graph.nodes.len()),
            ports: Vec::with_capacity(graph.nodes.len()),
            wires: Vec::with_capacity(graph.connections.len()),
            refs: Vec::with_capacity(graph.connections.len()),
        };
        for node in &graph.nodes {
            let (inputs, outputs) = ports_with_connections(&session.pkg, node, index.incoming(node.id).iter().copied());
            topology.rows.entry(node.id).or_insert(topology.ids.len());
            topology.ids.push(node.id);
            topology.ports.push((inputs.into(), outputs.into()));
        }

        for connection in &graph.connections {
            let (Some(&from), Some(&to)) = (topology.rows.get(&connection.from), topology.rows.get(&connection.to)) else { continue };
            let (inputs, outputs) = &topology.ports[from];
            let Some(out) = outputs.iter().position(|port| port.id == connection.from_port) else { continue };
            let Some(input) = topology.ports[to].0.iter().position(|port| port.id == connection.to_port) else { continue };

            let reference = (connection.to, connection.to_port.clone());
            let source = PortRef::new(GraphNodeId::new(from as u32), inputs.len() + out);
            let target = PortRef::new(GraphNodeId::new(to as u32), input);
            topology.wires.push(Wire::new(wire_id(&reference), source, target));
            topology.refs.push(reference);
        }
        topology
    }
}
