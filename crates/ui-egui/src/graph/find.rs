//! Find existing nodes in the active canvas. Search only on submission, never on each draw.

use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::DocKey;
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft_ui::layout_components::Row;
use craft_ui::runtime::focus::{self, FocusTarget};
use craft_ui::text::TextField;
use serde_json::json;

const FIELD: DocKey = DocKey::new("materialcraft.find-nodes");

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
    let Some(query) = &mut app.graph.find else { return };
    let mut search = false;
    let mut close = false;
    Row::new().show(ui, |ui, _| {
        let field = TextField::search(tr("Find nodes"), Bind::bound(query)).doc_key(FIELD).placeholder(tr("Find nodes")).submits().show(ui);
        search = Button::new(tr("Find next")).show(ui).clicked() || field.submitted;
        close = Button::new(tr("Close")).show(ui).clicked() || field.escaped;
    });
    if app.graph.focus_find && focus::request(ui.ctx(), FocusTarget::Doc(FIELD)) {
        app.graph.focus_find = false;
    }

    if close {
        app.graph.find = None;
        app.graph.hover_focus = app.graph.hover_focus.wrapping_add(1);
    } else if search && !query.trim().is_empty() {
        let needle = query.trim().to_lowercase();
        if select_next(app, &needle) {
            super::actions::invoke(app, ui.ctx(), "ui.graph.frame", &json!({}));
        } else {
            app.toast(tr("No matching nodes"), false);
        }
        app.graph.focus_find = true;
    }
}

/// Start after the selection and wrap, stopping at the first match.
fn next<T, Id: Copy + Eq>(nodes: &[T], current: Option<&Id>, id: impl Fn(&T) -> Id, matches: impl Fn(&T) -> bool) -> Option<Id> {
    let start = current.and_then(|key| nodes.iter().position(|node| id(node) == *key)).map_or(0, |index| index + 1);
    nodes[start..].iter().chain(&nodes[..start]).find(|node| matches(node)).map(id)
}

fn select_next(app: &mut MaterialCraftApp, needle: &str) -> bool {
    let matches = |name: &str| name.to_lowercase().contains(needle);
    if let Some(editor) = &app.function_editor {
        let Some(graph) = editor.current(app) else { return false };
        let Some(id) =
            next(&graph.nodes, editor.selection.last(), |n| n.id, |n| matches(materialcraft_engine::nodes::function::node_label(n)) || matches(&n.op))
        else {
            return false;
        };
        // The standalone canvas restores its selection from the session on each frame
        if editor.target == crate::function::FunctionTarget::Graph && app.run("graph.select", json!({"ids": [id]})).is_none() {
            return false;
        }
        if let Some(editor) = &mut app.function_editor {
            editor.selection = vec![id];
            editor.inspected_node = Some(id);
            editor.selected_wires = Default::default();
        }
    } else if let Some(editor) = &app.pattern_editor {
        let Some(graph) = editor.current(app) else { return false };
        let Some(id) = next(&graph.nodes, editor.selection.last(), |n| n.id, |n| matches(tr(n.kind.label()))) else {
            return false;
        };
        if let Some(editor) = &mut app.pattern_editor {
            editor.selection = vec![id];
            editor.inspected_node = Some(id);
            editor.selected_wires = Default::default();
        }
    } else {
        let Ok(graph) = app.session.graph() else { return false };
        let Some(id) = next(&graph.nodes, app.session.selection.last(), |n| n.id, |n| matches(&n.def) || matches(&super::node_label(n))) else {
            return false;
        };
        if app.run("graph.select", json!({"ids": [id.0]})).is_none() {
            return false;
        }
        app.graph.inspected_node = Some(id);
        app.graph.selected_wires = Default::default();
    }
    app.run("graph.annotation.select", json!({}));
    app.inspected_graph = None;
    app.inspected_folder = None;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::function::{
        FunctionEditor,
        library::{self, FunctionLibraryDrag},
    };

    #[test]
    fn find_updates_the_standalone_function_selection() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::state::UiState::default());
        app.run("file.new", json!({"kind": "function"})).unwrap();
        app.function_editor = Some(FunctionEditor::standalone(app.session.graph));
        library::add(&mut app, &FunctionLibraryDrag::Operation("add".into()));
        let id = app.function_editor.as_ref().unwrap().selection[0];
        library::add(&mut app, &FunctionLibraryDrag::Operation("const_float1".into()));
        assert!(select_next(&mut app, "add"));
        assert_eq!(app.session.selection, [materialcraft_engine::core::NodeId(u64::from(id))]);
    }
}
