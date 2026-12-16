pub(crate) mod caption;
mod expose_parameter_dialog;
mod folder;
mod function_card;
mod graph;
mod graph_attributes;
mod input;
#[cfg(test)]
mod layout_tests;
mod node;
pub(crate) mod parameter;
mod parameter_control;
#[cfg(test)]
mod pending_edit_tests;
mod section;

pub(crate) use expose_parameter_dialog::ExposeParameterDialog;
pub(crate) use parameter_control::expose;
pub(crate) use section::{section, section_closed};

use crate::{MaterialCraftApp, graph::editor_target::EditorTarget, i18n::tr};
use craft_ui::contract::{LabelScheme, Props as _, Show as _, ShowContainer as _};
use craft_ui::runtime::env::with_env;
use craft_ui::sections::Panel;
use craft_ui::text::NumberLook;
use egui::Ui;

/// The panel title: "<node> - Properties" or "<graph> - Properties"
pub fn title(app: &MaterialCraftApp) -> String {
    if let Some(title) = crate::view3d::properties::title(app) {
        return title;
    }

    if let Some((_, path)) = &app.inspected_folder {
        return format!("{} - {}", path.rsplit('/').next().unwrap_or(path), tr("Properties"));
    }

    if let Some(target) = app.inspected_graph
        && let Ok(graph) = target.get(&app.session)
    {
        return format!("{} - {}", graph.name, tr("Properties"));
    }

    match EditorTarget::resolve(app) {
        EditorTarget::Pattern if !EditorTarget::annotation_active(app) => return crate::pattern::properties::title(app),
        EditorTarget::Function if !EditorTarget::annotation_active(app) => {
            return crate::function::properties::title(app).unwrap_or_else(|| {
                let owner = app
                    .function_editor
                    .as_ref()
                    .and_then(|editor| editor.node)
                    .and_then(|id| app.session.graph().ok()?.node(id).ok())
                    .map(crate::graph::node_label);
                let name = owner
                    .or_else(|| app.session.graph().ok().filter(|graph| graph.function.is_some()).map(|graph| graph.name.clone()))
                    .unwrap_or_else(|| tr("Function Graph").into());
                format!("{name} - {}", tr("Properties"))
            });
        }
        _ => {}
    }

    if let Some(selection) = app.session.annotation_selection {
        let name = match selection {
            materialcraft_engine::AnnotationSelection::Frame(_) => tr("Frame"),
            materialcraft_engine::AnnotationSelection::Comment(_) => tr("Comment"),
            materialcraft_engine::AnnotationSelection::Pin(_) => tr("Navigation Pin"),
        };
        return format!("{name} - {}", tr("Properties"));
    }

    let sel = crate::graph::node_selection::inspected(&app.session.selection, app.graph.inspected_node)
        .and_then(|id| app.session.graph().ok()?.node(id).ok().map(crate::graph::node_label));
    let name = sel.or_else(|| app.session.graph().ok().map(|g| g.name.clone())).unwrap_or_default();
    format!("{name} - {}", tr("Properties"))
}

/// The inspector panel's content for the current target. The panel scrolls and shows no header: the dock tab names it.
/// `salt` tells one target's controls from another's.
pub(crate) fn inspect(app: &mut MaterialCraftApp, ui: &mut Ui, salt: impl egui::AsIdSalt, mut body: impl FnMut(&mut MaterialCraftApp, &mut Ui)) {
    let title = title(app);
    let _ = Panel::new(title).labels(LabelScheme::Inspector).id_salt(salt).show(ui, |ui, _| body(app, ui));
}

/// The Properties panel. Its values read as plain end-aligned text beside their sliders, boxed only while edited, as
/// production's were.
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    with_env(
        ui,
        |scope| {
            scope.values.set(NumberLook::Plain);
        },
        |ui| shown(app, ui),
    );
}

fn shown(app: &mut MaterialCraftApp, ui: &mut Ui) {
    if crate::view3d::properties::show(app, ui) {
        return;
    }

    if let Some((document, path)) = app.inspected_folder.clone() {
        inspect(app, ui, (document, path.clone()), |app, ui| folder::show(app, ui, document, &path));
        return;
    }

    if let Some(target) = app.inspected_graph {
        if target.get(&app.session).is_ok() {
            inspect(app, ui, target, |app, ui| graph::show(app, ui, target));
            return;
        }

        app.inspected_graph = None;
    }

    match EditorTarget::resolve(app) {
        EditorTarget::Pattern if !EditorTarget::annotation_active(app) => {
            crate::pattern::properties::show(app, ui);
            return;
        }
        EditorTarget::Function if !EditorTarget::annotation_active(app) => {
            if !crate::function::properties::show(app, ui) {
                let on_graph = app.function_editor.as_ref().is_some_and(|editor| matches!(editor.target, crate::function::FunctionTarget::Graph));
                let owner = app.function_editor.as_ref().and_then(|editor| editor.node).and_then(|id| app.session.graph().ok()?.node(id).ok()).cloned();
                let salt = (app.session.graph, "function-fallback");
                inspect(app, ui, salt, |app, ui| {
                    if on_graph {
                        let target = materialcraft_engine::GraphTarget::active(&app.session);
                        graph::show(app, ui, target);
                    } else if let Some(owner) = &owner {
                        node::show(app, ui, owner);
                    } else {
                        let _ = craft_ui::display::Text::new(tr("Select a node")).show(ui);
                    }
                });
            }
            return;
        }
        _ => {}
    }

    if let Some(selection) = app.session.annotation_selection {
        let salt = (app.session.graph, format!("{selection:?}"));
        inspect(app, ui, salt, |app, ui| crate::annotation::show(app, ui, selection));
        return;
    }

    if let Some(id) = crate::graph::node_selection::inspected(&app.session.selection, app.graph.inspected_node)
        && app.session.graph().is_ok_and(|graph| graph.node(id).is_ok())
    {
        let result = app.session.cooked.nodes.get(&id);
        let view = NodeInspector {
            document: app.session.document_id,
            graph: app.session.graph,
            node: id.0,
            edit: app.session.revision(),
            library: app.session.library_generation(),
            modified: app.session.modified,
            ready: crate::cook::preview_ready(app),
            cooked: result.map(|result| (result.key, result.error.clone())),
            linked_size: app.size_links.get(&(app.session.graph, id)).copied(),
            language: app.ui.prefs.language.clone(),
            live_edit: (app.hooks.parameter_menu.is_some() || app.pending_text.is_some()).then(|| ui.ctx().cumulative_pass_nr()),
            app,
        };
        craft_ui::contract::MemoView::new("node-properties", view, draw_node).show(ui);
    } else {
        let target = materialcraft_engine::GraphTarget::active(&app.session);
        inspect(app, ui, (app.session.graph, None::<materialcraft_engine::core::NodeId>), |app, ui| graph::show(app, ui, target));
    }
}

/// The material node inspector reads the edited package, its saved state and the node's published cook.
/// The shared view also tracks input, focus, overlays, command state, style and accessibility.
#[derive(craft_ui::contract::MemoProps)]
struct NodeInspector<'a> {
    document: u64,
    graph: usize,
    node: u64,
    edit: u64,
    library: u64,
    modified: bool,
    ready: bool,
    cooked: Option<(u64, Option<String>)>,
    linked_size: Option<bool>,
    language: String,
    /// Scripted menu requests and pending text must visit their owning control on each pass.
    live_edit: Option<u64>,
    #[memo_props(covered_by = "edit", reason = "package edits, the displayed cook and inspector state are keyed above")]
    app: &'a mut MaterialCraftApp,
}

fn draw_node(view: &mut NodeInspector<'_>, ui: &mut Ui) {
    let id = materialcraft_engine::core::NodeId(view.node);
    if let Some(node) = view.app.session.graph().ok().and_then(|graph| graph.node(id).ok()).cloned() {
        inspect(view.app, ui, (view.graph, Some(id)), |app, ui| node::show(app, ui, &node));
    }
}
