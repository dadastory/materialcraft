pub(crate) mod actions;
pub(crate) mod add_node_menu;
// The Function and FX-Map hosts build and apply their annotations through it too.
pub(crate) mod annotations;
pub(crate) mod canvas;
mod canvas_events;
mod canvas_topology;
mod context_menu;
mod find;
#[cfg(test)]
mod frames;
#[cfg(test)]
mod function_search_tests;
pub(crate) mod graph_parent;
mod graph_view;
mod instance_context_menu;
#[cfg(test)]
mod interaction_tests;
mod library_drag;
pub(crate) mod node_colors;
mod node_kind;
pub(crate) mod node_search;
pub(crate) mod node_selection;
pub(crate) mod port_hit;
pub(crate) mod subgraph_navigation;

pub use canvas::show;
pub use graph_view::{GraphView, wire_id};
pub use library_drag::LibraryDrag;
pub use navigation::{add_entry_in_view, add_node_near_selection};
use node_search::NodeSearch;
// The card metrics are `pub(crate)`, and every reader is in this crate.
pub(crate) use node_kind::{NODE_W, node_header, port_y};
pub use node_style::{node_label, shows_preview};
pub use port_hit::PortHit;
/// The shared widget numbers cards by row. Navigation can resolve its key without searching every card.
pub(crate) struct CanvasNodes(pub usize);

impl craft_behavior::DisplayOrder<craft_ui::graph::NodeId> for CanvasNodes {
    fn len(&self) -> usize {
        self.0
    }
    fn key(&self, at: usize) -> craft_ui::graph::NodeId {
        craft_ui::graph::NodeId::new(at as u32)
    }
    fn index_of(&self, key: &craft_ui::graph::NodeId) -> Option<usize> {
        let at = key.0 as usize;
        (at < self.0).then_some(at)
    }
}

impl craft_behavior::ItemSource<craft_ui::graph::NodeId> for CanvasNodes {}

pub type WireRef = (materialcraft_engine::core::NodeId, String);

#[cfg(test)]
mod canvas_tests;
mod navigation;
#[cfg(test)]
mod node_look_tests;
mod node_style;
pub(crate) mod search;
pub(crate) mod selection_commands;
pub(crate) mod toolbar;
pub(crate) mod value_text;
pub(crate) mod wire_actions;

#[cfg(test)]
mod review_tests;

pub(crate) mod edit_menu;
pub(crate) mod editor_actions;
pub(crate) mod editor_target;

/// What the graph editors show, as the key of each editor canvas's `focus_on_show`: the document, its open graph and
/// the canvas that owns the selection. An opened or newly active graph takes the keyboard, as in production.
pub(crate) fn shown_key(app: &mut crate::MaterialCraftApp, ctx: &egui::Context) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    if app.ui.prefs.tab_opens_node_search
        && pointer_over_canvas(app, ctx)
        && ctx.memory(|memory| memory.focused().is_none())
        && !ctx.input(|input| input.pointer.any_down())
        && !crate::shell::modality::Modality::capture(app, ctx).is_blocked()
    {
        app.graph.hover_focus = app.graph.hover_focus.wrapping_add(1);
    }
    let mut hasher = std::hash::DefaultHasher::new();
    (app.session.document_id, app.session.graph, &app.graph.annotation_target, app.graph.hover_focus).hash(&mut hasher);
    hasher.finish()
}

/// Whether the pointer rests over the open graph editor's canvas (its rect of the last pass): Tab opens the node
/// search only there, and elsewhere moves the focus on, as main's canvas did.
pub(crate) fn pointer_over_canvas(app: &crate::MaterialCraftApp, ctx: &egui::Context) -> bool {
    ctx.input(|input| input.pointer.hover_pos()).is_some_and(|pointer| app.graph.view.contains(pointer))
}

pub use navigation::import_bitmap_bytes;
#[cfg(not(target_arch = "wasm32"))]
pub use navigation::import_bitmap_file;
