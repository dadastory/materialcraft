use crate::{
    cmd,
    commands::{CommandSpec, always, bad},
    graph_grid::{MAX_GRID_SIZE, MIN_GRID_SIZE},
};
use serde_json::json;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "graph.grid.size",
        "Grid snap size",
        [],
        None,
        "{size?: 1..1024} sets the graph units snapping rounds node positions to in every graph; {} reads it; does not modify packages",
        always,
        |session, parameters| {
            if let Some(value) = parameters.get("size") {
                let size = value
                    .as_u64()
                    .and_then(|size| u32::try_from(size).ok())
                    .filter(|size| (MIN_GRID_SIZE..=MAX_GRID_SIZE).contains(size))
                    .ok_or_else(|| bad("graph.grid.size", format!("size must be an integer from {MIN_GRID_SIZE} to {MAX_GRID_SIZE}")))?;
                session.grid_size = size;
            }
            Ok(json!({"size": session.grid_size}))
        }
    )]
}
