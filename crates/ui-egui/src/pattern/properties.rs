use crate::properties::caption::{caption, saved_node};
use crate::{MaterialCraftApp, function::FunctionTarget, i18n::tr};
use craft_behavior::IconId;
use craft_ui::buttons::IconButton;
use craft_ui::contract::{Props as _, Show as _};
use craft_ui::primitives::IconSpec;
use egui::Ui;
use materialcraft_engine::core::{FunctionGraph, NodeId, Value};
use std::collections::BTreeMap;

/// The parameters pattern node `id` of the FX-Map node `owner` had as the package was last saved or opened.
fn saved_parameters(app: &MaterialCraftApp, owner: NodeId, id: u32) -> Option<BTreeMap<String, Value>> {
    let Some(Value::PatternGraph(graph)) = saved_node(app, owner)?.params.get("pattern") else { return None };
    graph.nodes.iter().find(|node| node.id == id).map(|node| node.parameters.clone())
}

pub(crate) fn title(app: &MaterialCraftApp) -> String {
    let kind = app.pattern_editor.as_ref().and_then(|editor| {
        let graph = editor.current(app)?;
        let inspected = crate::graph::node_selection::inspected(&editor.selection, editor.inspected_node);
        graph.nodes.iter().find(|node| Some(node.id) == inspected).map(|node| node.kind)
    });
    format!("{} - {}", kind.map_or("FX-Map", |kind| kind.label()), tr("Properties"))
}

pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let Some(mut editor) = app.pattern_editor.take() else { return };
    let Some(graph) = editor.current(app) else {
        app.pattern_editor = Some(editor);
        return;
    };
    let inspected = crate::graph::node_selection::inspected(&editor.selection, editor.inspected_node);
    let node_data = graph.nodes.iter().find(|node| Some(node.id) == inspected).cloned();
    let root = graph.root;
    let mut edits = Vec::new();
    let mut function_target = None;
    let saved = node_data.as_ref().and_then(|node| saved_parameters(app, editor.node, node.id));
    // The material panel's container and rows, so every graph type's Properties keep one inset and one row layout.
    let salt = (editor.node, node_data.as_ref().map(|node| node.id));
    crate::properties::inspect(app, ui, salt, |app, ui| {
        let Some(node) = &node_data else {
            let _ = craft_ui::display::Text::new(tr("Select a node to edit its parameters")).show(ui);
            return;
        };
        if root == Some(node.id) {
            let _ = craft_ui::display::Text::new(tr("Root node")).show(ui);
        }
        let Some(definition) = materialcraft_engine::nodes::pattern::definition(node.kind) else { return };
        for parameter in &definition.params {
            let value = node.parameters.get(parameter.id).unwrap_or(&parameter.default);
            let unsaved = saved.as_ref().is_some_and(|saved| saved.get(parameter.id).unwrap_or(&parameter.default) != value);
            let function = matches!(value, Value::Function(_));
            let (mut to_function, mut open, mut reset) = (false, false, false);
            // Switching the value to a function, editing that function and resetting it end the caption line, as the
            // material panel's parameter actions do.
            let mut actions = |ui: &mut Ui| {
                if function {
                    open |= IconButton::new(IconSpec::svg(IconId::new("fx"))).label(tr("Edit function")).show(ui).clicked();
                    reset |= IconButton::new(IconSpec::svg(IconId::new("undo"))).label(tr("Reset")).show(ui).clicked();
                } else {
                    to_function |= IconButton::new(IconSpec::svg(IconId::new("fx"))).label(tr("Function")).show(ui).clicked();
                }
            };
            ui.push_id(parameter.id, |ui| {
                if function {
                    crate::properties::caption::line(ui, |ui| caption(ui, tr(parameter.label), unsaved), &mut actions);
                    let _ = craft_ui::display::Text::new(tr("Function")).tone(craft_theme::variant::Tone::Accent).show(ui);
                } else {
                    super::parameter_value::show(app, ui, editor.node, node.id, parameter, value, unsaved, &mut actions);
                }
            });
            let target = || FunctionTarget::Pattern { node: node.id, parameter: parameter.id.to_string() };
            if open {
                function_target = Some(target());
            }
            if reset {
                edits.push((materialcraft_engine::PatternEdit::Value { id: node.id, parameter: parameter.id.into(), value: None }, false));
            }
            if to_function {
                edits.push((
                    materialcraft_engine::PatternEdit::Value {
                        id: node.id,
                        parameter: parameter.id.into(),
                        value: Some(Value::Function(Box::new(FunctionGraph::constant(value.clone())))),
                    },
                    false,
                ));
                function_target = Some(target());
            }
        }
    });
    for (edit, merge) in edits {
        editor.edit(app, edit, merge);
    }
    if let Some(target) = function_target {
        crate::graph::subgraph_navigation::open_function(app, editor.node, target);
    }
    app.pattern_editor = Some(editor);
}

#[cfg(test)]
mod tests {
    use crate::{MaterialCraftApp, UiState};
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, NodeT as _, Queryable};
    use materialcraft_engine::core::{NodeId, PatternGraph, PatternNodeKind};
    use serde_json::json;

    /// The Properties panel of an FX-Map's Quadrant, in a panel 320 points wide.
    fn quadrant_harness() -> Harness<'static, MaterialCraftApp> {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        let owner = NodeId(app.run("graph.node.add", json!({"def": "fx_map"})).unwrap()["id"].as_u64().unwrap());
        let graph = PatternGraph::with_root(PatternNodeKind::Quadrant);
        let root = graph.nodes[0].id;
        app.run("graph.pattern.set", json!({"id": owner.0, "pattern": graph})).unwrap();
        let mut editor = crate::pattern::PatternEditor::new(app.session.graph, owner);
        editor.selection = vec![root];
        app.pattern_editor = Some(editor);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(320.0, 1400.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
            })
            .build_ui_state(|ui, app: &mut MaterialCraftApp| super::show(app, ui), app);
        harness.run();
        harness
    }

    /// Guards the FX-Map panel's look (review on #347): a parameter's caption sits above its control, a number is the
    /// material panel's slider with the track left of the value, a vector's components share one line inside the panel,
    /// and the switch to a function sits on the parameter's row, not on a row of its own under the value.
    #[test]
    fn an_fx_map_parameter_reads_as_the_material_panel_with_its_function_switch_on_its_row() {
        let harness = quadrant_harness();
        let caption = harness.get_all(By::new().label("Pattern rotation")).find(|node| node.accesskit_node().role() == Role::Label).expect("caption").rect();
        let track = harness.get_all(By::new().role(Role::Slider).label("Pattern rotation")).next().expect("a slider").rect();
        let number = harness.get_all(By::new().role(Role::SpinButton).label("Pattern rotation")).next().expect("its number").rect();
        assert!(caption.bottom() <= track.top() + 0.5, "the caption {caption:?} sits above the slider {track:?}");
        assert!(track.right() <= number.left() + 0.5 && (track.center().y - number.center().y).abs() < 4.0, "the track {track:?} lies left of {number:?}");

        let switches: Vec<_> = harness.get_all(By::new().role(Role::Button).label("Function")).map(|node| node.rect()).collect();
        assert!(!switches.is_empty(), "each parameter offers its function switch");
        let switch = switches.iter().min_by(|a, b| (a.center().y - caption.center().y).abs().total_cmp(&(b.center().y - caption.center().y).abs())).unwrap();
        assert!(switch.top() < track.bottom(), "the switch {switch:?} sits on the parameter's row, not under its control {track:?}");

        let components: Vec<_> = ["X", "Y", "Z", "W"]
            .iter()
            .filter_map(|axis| harness.get_all(By::new().role(Role::SpinButton).label(axis)).next().map(|node| node.rect()))
            .collect();
        assert_eq!(components.len(), 4, "Color / luminosity shows its four components");
        let tops: Vec<f32> = components.iter().map(|rect| rect.top()).collect();
        assert!(tops.iter().all(|top| (top - tops[0]).abs() < 2.0), "the components share one line: {components:?}");
        assert!(components.iter().all(|rect| rect.right() <= 320.0), "the components fit the panel: {components:?}");
    }
}
