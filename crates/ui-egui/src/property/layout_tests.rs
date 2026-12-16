//! Guards the Properties panel's one layout across graph types (review on #347): every graph type's rows keep the same
//! inset from the panel's edges, and every slider spans the same width with its number at the same end.

use std::sync::Arc;

use crate::{MaterialCraftApp, UiState};
use craft_host::{PickKind, Picked, ScriptedFiles};
use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};
use materialcraft_engine::core::{FunctionGraph, NodeId, PatternGraph, PatternNodeKind, Value};
use serde_json::json;

/// The panel's width, as narrow as a docked Properties panel usually is.
const WIDTH: f32 = 320.0;

/// The Properties panel showing what `app` inspects. Set `MC_SNAPSHOT_DIR` to also render it to `<dir>/properties-<name>.png`.
fn panel(app: MaterialCraftApp, name: &str) -> Harness<'static, MaterialCraftApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, 1600.0))
        .with_pixels_per_point(1.0)
        .with_context_setup(super::input::install_decimal_point_runtime)
        .build_ui_state(|ui, app: &mut MaterialCraftApp| super::show(app, ui), app);

    harness.run();

    if let Some(dir) = std::env::var_os("MC_SNAPSHOT_DIR") {
        let image = harness.render().expect("render");
        image.save(std::path::Path::new(&dir).join(format!("properties-{name}.png"))).expect("save");
    }

    harness
}

/// A material graph's Transformation 2D node: vector, matrix, choice, integer and colour rows, and the base parameters.
fn material_node() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = app.run("graph.node.add", json!({"def": "transformation"})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [id]})).unwrap();
    panel(app, "material-node")
}

/// A material graph with no node selected: the graph's own properties.
fn material_graph() -> Harness<'static, MaterialCraftApp> {
    let app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    assert!(app.session.selection.is_empty(), "a new session selects no node");
    panel(app, "material-graph")
}

/// An FX-Map's Quadrant node.
fn fx_map() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let owner = NodeId(app.run("graph.node.add", json!({"def": "fx_map"})).unwrap()["id"].as_u64().unwrap());
    let graph = PatternGraph::with_root(PatternNodeKind::Quadrant);
    let root = graph.nodes[0].id;
    app.run("graph.pattern.set", json!({"id": owner.0, "pattern": graph})).unwrap();
    let mut editor = crate::pattern::PatternEditor::new(app.session.graph, owner);
    editor.selection = vec![root];
    app.pattern_editor = Some(editor);
    panel(app, "fx-map")
}

/// A function graph's float constant.
fn function_node() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("file.new", json!({"kind": "function"})).unwrap();
    let mut graph = FunctionGraph::default();
    let id = graph.add_constant(Value::Float(0.5));
    app.run("graph.function.set", json!({"function": graph})).unwrap();
    let mut editor = crate::function::FunctionEditor::standalone(app.session.graph);
    editor.selection = vec![id];
    app.function_editor = Some(editor);
    panel(app, "function-node")
}

/// The rects of the nodes of `role`.
fn rects(harness: &Harness<'static, MaterialCraftApp>, role: Role) -> Vec<Rect> {
    harness.query_all(By::new().role(role)).map(|node| node.rect()).collect()
}

/// Each slider's track with the number on its line after it.
fn sliders(harness: Harness<'static, MaterialCraftApp>) -> Vec<(Rect, Rect)> {
    let numbers = rects(&harness, Role::SpinButton);

    rects(&harness, Role::Slider)
        .into_iter()
        .filter_map(|track| {
            let number = numbers
                .iter()
                .filter(|number| (number.center().y - track.center().y).abs() < 6.0 && number.left() >= track.right() - 0.5)
                .min_by(|a, b| a.left().total_cmp(&b.left()))?;
            Some((track, *number))
        })
        .collect()
}

/// The left of the leftmost and the right of the rightmost editable control: the panel's inner edges.
fn insets(harness: Harness<'static, MaterialCraftApp>) -> (f32, f32) {
    let controls: Vec<Rect> = [Role::Slider, Role::SpinButton, Role::ComboBox, Role::TextInput].into_iter().flat_map(|role| rects(&harness, role)).collect();
    assert!(!controls.is_empty(), "the panel shows controls");

    let left = controls.iter().map(|rect| rect.left()).fold(f32::INFINITY, f32::min);
    let right = controls.iter().map(|rect| rect.right()).fold(f32::NEG_INFINITY, f32::max);
    (left, WIDTH - right)
}

#[test]
fn every_graph_type_keeps_the_same_inset_from_the_panel_edges() {
    let shown = [
        ("material node", insets(material_node())),
        ("material graph", insets(material_graph())),
        ("FX-Map", insets(fx_map())),
        ("function", insets(function_node())),
    ];
    let (_, (left, right)) = shown[0];

    assert!(left >= 6.0 && right >= 6.0, "the rows keep off the panel's edges: {shown:?}");
    for (name, (panel_left, panel_right)) in &shown {
        assert!((panel_left - left).abs() < 1.0 && (panel_right - right).abs() < 1.0, "{name} has the material node's insets: {shown:?}");
    }
}

#[test]
fn every_slider_spans_the_panel_with_its_number_at_the_end() {
    let panels = [("material node", sliders(material_node())), ("material graph", sliders(material_graph())), ("FX-Map", sliders(fx_map()))];
    let mut all = Vec::new();
    for (name, found) in panels {
        assert!(!found.is_empty(), "{name} shows sliders");
        all.extend(found.into_iter().map(|(track, number)| (name, track, number)));
    }

    let (_, first_track, first_number) = all[0];
    for (name, track, number) in &all {
        assert!(
            (track.left() - first_track.left()).abs() < 1.0 && (number.right() - first_number.right()).abs() < 1.0,
            "{name}: every track starts and every number ends at the same place: {all:?}"
        );
        assert!((track.width() - first_track.width()).abs() < 1.0, "{name}: every track is as long: {all:?}");
    }
}

fn verify_resource_picker(node_definition: &str, import_label: &str, other_label: &str, expected_extension: &str, other_extension: &str) {
    let files = Arc::new(ScriptedFiles::held());
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.host = Arc::new(app.host.with_files(files.clone()));
    let id = app.run("graph.node.add", json!({"def": node_definition})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [id]})).unwrap();
    let mut harness = panel(app, node_definition);
    let button = |label| By::new().role(Role::Button).label(crate::i18n::tr(label));

    harness.get(button(import_label)).focus();
    harness.run();
    assert!(harness.get(button(import_label)).is_focused());
    assert!(harness.query(button(other_label)).is_none());

    harness.key_press(egui::Key::Enter);
    harness.run();

    let requests = files.requests();
    let [request] = requests.as_slice() else { panic!("expected one file picker, got {requests:?}") };

    let mut extensions = request.filters.iter().flat_map(|filter| &filter.extensions);
    assert_eq!(request.kind, PickKind::Open);
    assert!(extensions.clone().any(|extension| extension == expected_extension), "{request:?}");
    assert!(!extensions.any(|extension| extension == other_extension), "{request:?}");

    assert!(files.answer(Picked::Cancelled).is_some());
    crate::native_dialogs::poll(harness.state_mut());
    assert!(!crate::native_dialogs::pending(harness.state()));
}

#[test]
fn svg_resource_picker_opens_an_svg_file_dialog() {
    verify_resource_picker("svg", "Import SVG...", "Import bitmap...", "svg", "png");
}

#[test]
fn bitmap_resource_picker_opens_a_bitmap_file_dialog() {
    verify_resource_picker("bitmap", "Import bitmap...", "Import SVG...", "png", "svg");
}
