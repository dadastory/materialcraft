use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::{
    Harness,
    kittest::{By, Queryable},
};
use materialcraft_engine::{
    Session,
    core::{FunctionGraph, Graph, Package},
};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(Debug)]
struct Dropped {
    name: PathBuf,
    bytes: Vec<u8>,
}

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.name
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.bytes.clone())
    }

    #[cfg(target_arch = "wasm32")]
    fn bytes_async(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<u8>, String>> + '_>> {
        Box::pin(std::future::ready(Ok(self.bytes.clone())))
    }
}

fn harness(render: bool) -> Harness<'static, MaterialCraftApp> {
    let mut package = Package::new("Source");
    let mut function = Graph::new("Helper");
    function.function = Some(FunctionGraph::default());
    function.attributes.description = "A reusable function.\nAnother line.".into();
    function.attributes.label = "Readable helper".into();
    function.attributes.author_url = "https://example.org".into();
    package.graphs = vec![Graph::new("Material"), function];
    let mut app = MaterialCraftApp::headless(Session::new(package), UiState::default());
    app.run("file.newPackage", json!({"name": "Canvas"})).unwrap();
    app.run("file.new", json!({"template": "empty", "name": "Open_graph"})).unwrap();
    app_harness(app, render)
}

fn app_harness(app: MaterialCraftApp, render: bool) -> Harness<'static, MaterialCraftApp> {
    let builder = Harness::builder().with_size(vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0);
    let builder = if render { builder.wgpu() } else { builder };
    let mut harness = builder.build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app
    });
    harness.run_steps(8);
    harness
}

fn select(harness: &mut Harness<'static, MaterialCraftApp>, name: &str) {
    harness.get(By::new().role(egui::Role::TreeItem).label(name)).click();
    harness.run_steps(5);
}

/// The text field named `label`; Description is the one multi-line attribute.
fn field(label: &str) -> By<'_> {
    let role = if label == "Description" { egui::Role::MultilineTextInput } else { egui::Role::TextInput };
    By::new().role(role).label(label)
}

fn type_field(harness: &mut Harness<'static, MaterialCraftApp>, label: &str, text: &str) {
    harness.get(field(label)).click();
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    harness.event(Event::Text(text.into()));
    harness.run_steps(3);
}

#[test]
fn explorer_inspects_unopened_graphs_and_edits_the_selected_package() {
    let mut harness = harness(false);
    let active = (harness.state().session.document_id, harness.state().session.graph);

    select(&mut harness, "Helper");

    for label in ["Identifier", "Description", "Category", "Label", "Author", "Author URL", "Tags", "Group", "User Data"] {
        assert!(harness.query(field(label)).is_some(), "missing {label}");
    }
    assert_eq!(harness.get(field("Identifier")).value().as_deref(), Some("Helper"));
    assert_eq!(harness.get(field("Label")).value().as_deref(), Some("Readable helper"));
    assert_eq!(harness.get(field("Author URL")).value().as_deref(), Some("https://example.org"));
    assert_eq!((harness.state().session.document_id, harness.state().session.graph), active);

    type_field(&mut harness, "Description", "First edited line\nSecond edited line");
    select(&mut harness, "Material");

    let source = materialcraft_engine::GraphTarget { document: 0, graph: 0 }.package(&harness.state().session).unwrap();
    assert_eq!(source.graphs[1].attributes.description, "First edited line\nSecond edited line");
    assert_eq!(harness.get(field("Identifier")).value().as_deref(), Some("Material"));
    assert!(harness.query(field("Label")).is_some());
    for label in ["Description", "Category", "Author", "Author URL", "Tags", "Group", "User Data"] {
        assert!(harness.query(field(label)).is_none(), "unexpected regular graph attribute {label}");
    }
    assert!(harness.state().session.graph().unwrap().attributes.description.is_empty());

    type_field(&mut harness, "Label", "Surface label");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(materialcraft_engine::GraphTarget { document: 0, graph: 0 }.get(&harness.state().session).unwrap().attributes.label, "Surface label");
    assert_eq!(materialcraft_engine::GraphTarget { document: 0, graph: 0 }.get(&harness.state().session).unwrap().name, "Material");
    assert_eq!((harness.state().session.document_id, harness.state().session.graph), active);
}

#[test]
fn identifier_edit_commits_before_switching_the_inspector() {
    let mut harness = harness(false);
    select(&mut harness, "Helper");
    type_field(&mut harness, "Identifier", "Renamed_helper");
    select(&mut harness, "Material");

    let source = materialcraft_engine::GraphTarget { document: 0, graph: 0 }.package(&harness.state().session).unwrap();
    assert_eq!(source.graphs[1].name, "Renamed_helper");
    assert_eq!(source.graphs[1].attributes.label, "Readable helper");
    assert_eq!(harness.state().session.graph().unwrap().name, "Open_graph");
}

#[test]
fn inspector_undo_and_redo_leave_the_canvas_package_unchanged() {
    let mut harness = harness(false);
    harness.state_mut().session.reset_history();
    let active = harness.state().session.document_id;
    let canvas = harness.state().session.pkg.clone();
    select(&mut harness, "Helper");
    type_field(&mut harness, "Label", "Edited label");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    let target = materialcraft_engine::GraphTarget { document: 0, graph: 1 };
    assert_eq!(target.get(&harness.state().session).unwrap().attributes.label, "Edited label");

    assert!(materialcraft_ui_egui::menus::enabled(harness.state(), "edit.undo"));
    materialcraft_ui_egui::menus::invoke(harness.state_mut(), &egui::Context::default(), "edit.undo");

    assert_eq!(target.get(&harness.state().session).unwrap().attributes.label, "Readable helper");
    assert!(!materialcraft_ui_egui::menus::enabled(harness.state(), "edit.undo"));
    assert!(materialcraft_ui_egui::menus::enabled(harness.state(), "edit.redo"));
    materialcraft_ui_egui::menus::invoke(harness.state_mut(), &egui::Context::default(), "edit.redo");
    assert_eq!(target.get(&harness.state().session).unwrap().attributes.label, "Edited label");
    assert_eq!(harness.state().session.document_id, active);
    assert_eq!(harness.state().session.pkg, canvas);
}

#[test]
fn closing_with_focused_graph_text_prompts_to_save() {
    close_with_focused_graph_text(false);
}

#[test]
fn native_close_with_focused_graph_text_prompts_to_save() {
    close_with_focused_graph_text(true);
}

fn close_with_focused_graph_text(native_close: bool) {
    let mut package = Package::new("Saved");
    let mut function = Graph::new("Helper");
    function.function = Some(FunctionGraph::default());
    package.graphs.push(function);
    let app = MaterialCraftApp::headless(Session::new(package), UiState::default());
    let mut harness = app_harness(app, false);
    if !native_close {
        harness.state_mut().ui.shortcut_overrides.insert("window.quit", vec!["Cmd+Q".into()]);
        harness.state_mut().apply_prefs();
    }
    select(&mut harness, "Helper");
    type_field(&mut harness, "Label", "Pending label");
    assert!(!harness.state().session.modified);

    if !native_close {
        // Quit asks the root window to close; the windowing layer (egui-winit) hands that back as the window's close
        // request, which the harness does not model. The press and release go in one frame, so each step below is one
        // frame whose output is read.
        let events = &mut harness.input_mut().events;
        events.push(Event::ModifiersChanged(Modifiers::COMMAND));
        for pressed in [true, false] {
            events.push(Event::Key { key: Key::Q, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND });
        }
        let asked = (0..3).any(|step| {
            harness.step();
            if step == 0 {
                harness.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
            }
            harness.output().viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|root| root.commands.contains(&egui::ViewportCommand::Close))
        });
        assert!(asked, "Quit asks the root window to close");
    }
    harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
    harness.run_steps(3);

    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_some());
    assert_eq!(harness.state().session.graph().unwrap().attributes.label, "Pending label");
    assert!(harness.state().session.modified);

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);

    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_none());
    assert!(harness.state().session.modified);
    assert_eq!(harness.state().session.graph().unwrap().attributes.label, "Pending label");
}

#[test]
fn opening_package_bytes_preserves_focused_graph_text() {
    let mut harness = harness(false);
    select(&mut harness, "Helper");
    type_field(&mut harness, "Label", "Pending label");
    let bytes = materialcraft_engine::formats::sbs::write_sbs(&Package::new("Dropped")).unwrap();

    harness.input_mut().dropped_files.push(std::sync::Arc::new(Dropped { name: PathBuf::from("dropped.sbs"), bytes }));
    harness.run_steps(3);

    let target = materialcraft_engine::GraphTarget { document: 0, graph: 1 };
    assert_eq!(target.get(&harness.state().session).unwrap().attributes.label, "Pending label");
    assert_eq!(harness.state().session.pkg.name, "Dropped");
}

#[test]
fn undo_limit_is_editable_in_preferences_and_through_commands() {
    let mut harness = harness(false);
    let initial_limit = harness.state().session.history_prefs.undo_limit;
    harness.state_mut().ui.windows.preferences = true;
    harness.run_steps(5);

    // The row is a slider and its number field, which is a spin button
    harness.get(By::new().role(egui::Role::SpinButton).label("Undo history (steps)")).click();
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    harness.event(Event::Text("500".into()));
    harness.run_steps(3);
    // Tab commits the field; Enter would also press the window's default button
    harness.key_press(Key::Tab);
    harness.run_steps(4);

    assert_eq!(harness.state().ui.prefs.history.undo_limit, initial_limit);
    assert_eq!(harness.state().session.history_prefs.undo_limit, initial_limit);

    harness.get(By::new().role(egui::Role::Button).label("Apply")).click();
    harness.run_steps(4);

    assert_eq!(harness.state().session.history_prefs.undo_limit, 500);
    let saved = serde_json::to_value(&harness.state().ui).unwrap();
    let restored: UiState = serde_json::from_value(saved).unwrap();
    let app = MaterialCraftApp::headless(Session::new(Package::new("Restored")), restored);
    assert_eq!(app.session.history_prefs.undo_limit, 500);

    let result = materialcraft_ui_egui::control::handle(
        harness.state_mut(),
        &egui::Context::default(),
        "command.run",
        &json!({
            "id": "session.history", "params": {"undoLimit": 25}
        }),
    );
    assert_eq!(result["ok"], true);
    harness.run_steps(3);
    assert_eq!(harness.state().ui.prefs.history.undo_limit, 25);
    assert_eq!(harness.state().session.history_prefs.undo_limit, 25);
}

#[test]
#[ignore = "requires an offscreen GPU"]
fn graph_properties_screenshot() {
    let mut harness = harness(true);
    select(&mut harness, "Helper");
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    harness.render().unwrap().save(directory.join("function-graph-properties.png")).unwrap();

    select(&mut harness, "Material");
    harness.render().unwrap().save(directory.join("material-graph-properties.png")).unwrap();

    harness.state_mut().ui.windows.preferences = true;
    harness.run_steps(5);
    harness.render().unwrap().save(directory.join("history-preferences.png")).unwrap();
}

#[test]
fn explorer_save_writes_the_selected_graphs_package_while_a_bundled_one_is_active() {
    use egui_kittest::kittest::NodeT;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Local.mcraft");
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("file.saveAs", json!({"path": path})).unwrap();
    app.run("graph.rename", json!({"name": "Paint"})).unwrap();
    app.run("file.newPackage", json!({"name": "Bundled"})).unwrap();
    app.session.path = Some("sbs://functions.sbs".into());
    let bundled = app.session.document_id;
    let mut harness = app_harness(app, false);
    let explorer = By::new().role(egui::Role::TabPanel).label("Explorer");
    let save = By::new().role(egui::Role::Button).label("Save");

    assert!(harness.get(explorer.clone()).get(save.clone()).accesskit_node().is_disabled());
    select(&mut harness, "Paint");
    assert_eq!(harness.state().session.document_id, bundled);

    let button = harness.get(explorer).get(save);
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    harness.run_steps(4);

    let mut reopened = materialcraft_engine::new_session();
    materialcraft_engine::execute(&mut reopened, "file.open", &json!({"path": path})).unwrap();
    assert_eq!(reopened.graph().unwrap().name, "Paint");
}

#[test]
fn bundled_package_import_menu_explains_why_both_actions_are_disabled() {
    use egui_kittest::kittest::NodeT;

    let mut session = materialcraft_engine::new_session();
    session.path = Some("sbs://functions.sbs".into());
    let mut harness = app_harness(MaterialCraftApp::headless(session, UiState::default()), false);

    harness.get(By::new().role(egui::Role::TreeItem).label("functions.sbs")).click_secondary();
    harness.run_steps(3);
    let import = harness.get(By::new().role(egui::Role::MenuItem).label("Import"));
    assert!(!import.accesskit_node().is_disabled());
    import.click();
    harness.run_steps(3);

    for label in ["Bitmap", "Vector graphics"] {
        let action = harness.get(By::new().role(egui::Role::MenuItem).label(label));
        assert!(action.accesskit_node().is_disabled());
        assert!(action.accesskit_node().description().is_some_and(|reason| reason.contains("Read-only")));
    }
}

#[test]
fn bundled_package_link_menu_explains_why_both_actions_are_disabled() {
    use egui_kittest::kittest::NodeT;

    let mut session = materialcraft_engine::new_session();
    session.path = Some("sbs://functions.sbs".into());
    let mut harness = app_harness(MaterialCraftApp::headless(session, UiState::default()), false);

    harness.get(By::new().role(egui::Role::TreeItem).label("functions.sbs")).click_secondary();
    harness.run_steps(3);
    let link = harness.get(By::new().role(egui::Role::MenuItem).label("Link"));
    assert!(!link.accesskit_node().is_disabled(), "the Link submenu is reachable");
    link.focus();
    harness.step();
    assert!(harness.get(By::new().role(egui::Role::MenuItem).label("Link")).is_focused());
    harness.key_press(Key::ArrowRight);
    harness.run_steps(3);

    for label in ["Bitmap", "Vector graphics"] {
        let action = harness.get(By::new().role(egui::Role::MenuItem).label(label));
        assert!(action.accesskit_node().is_disabled());
        assert_eq!(action.accesskit_node().description().as_deref(), Some("Not available yet"));
    }
}

#[test]
fn explorer_marks_the_bundled_package_read_only_until_save_as() {
    use egui_kittest::kittest::NodeT;

    let name = "clouds_3.mcraft";
    let mut session = materialcraft_engine::new_session();
    session.path = Some(materialcraft_engine::formats::sbs::library::root().join(name).to_string_lossy().into_owned());
    let mut harness = app_harness(MaterialCraftApp::headless(session, UiState::default()), false);
    let read_only = |h: &Harness<'_, MaterialCraftApp>| {
        let package = h.get(By::new().role(egui::Role::TreeItem).label(name));
        package.accesskit_node().description().is_some_and(|description| description.contains("Read-only"))
    };
    assert!(read_only(&harness));

    let directory = tempfile::tempdir().unwrap();
    harness.state_mut().run("file.saveAs", json!({"path": directory.path().join(name)})).unwrap();
    harness.run_steps(4);

    assert!(!read_only(&harness));
}

#[test]
fn activating_an_explorer_output_centers_it_without_changing_zoom() {
    let mut package = Package::new("Source");
    let mut graph = Graph::new("Outputs");
    let mask = graph.add_node("output", [0.0, 0.0]);
    graph.node_mut(mask).unwrap().label = "Mask".into();
    let output = graph.add_node("output", [4000.0, 3000.0]);
    graph.node_mut(output).unwrap().label = "Finish".into();
    package.graphs = vec![Graph::new("Start"), graph];
    let mut harness = app_harness(MaterialCraftApp::headless(Session::new(package), UiState::default()), false);
    harness.state_mut().ui.graph_camera.zoom = 0.45;
    harness.run_steps(3);
    let camera = harness.state().ui.graph_camera;

    select(&mut harness, "Finish");
    assert_eq!(harness.state().ui.graph_camera, camera);
    select(&mut harness, "Finish");

    let centered = |app: &MaterialCraftApp, node| {
        assert_eq!(app.session.selection, [node]);
        assert_eq!(app.session.view2d.node, Some(node));
        let card = app.graph.rects.iter().find(|(id, _)| *id == node).unwrap().1;
        assert!(card.center().distance(app.graph.view.center()) < 1.0, "{card:?} in {:?}", app.graph.view);
        assert_eq!(app.ui.graph_camera.zoom, camera.zoom);
    };
    centered(harness.state(), output);

    // Keyboard activation pans within the open graph
    select(&mut harness, "Mask");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    centered(harness.state(), mask);
}

#[test]
fn quitting_with_unsaved_edits_keeps_the_graph_camera() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("graph.node.add", json!({"def": "uniform", "at": [0, 0]})).unwrap();
    app.run("graph.node.add", json!({"def": "output", "at": [4000, 0]})).unwrap();
    let mut harness = app_harness(app, false);
    harness.state_mut().ui.graph_camera.zoom = 1.25;
    harness.run_steps(3);
    let camera = harness.state().ui.graph_camera;

    harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
    harness.run_steps(4);

    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_some());
    assert_eq!(harness.state().ui.graph_camera, camera);
    harness.get(By::new().role(egui::Role::Button).label("Cancel")).click();
    harness.run_steps(4);
    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_none());
    assert_eq!(harness.state().ui.graph_camera, camera);
}
