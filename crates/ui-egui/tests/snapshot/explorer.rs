use super::{By, MaterialCraftApp, NodeT, Queryable, UiState, harness, json, save, settle};
use egui::accesskit::Role;

#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn explorer_can_close_the_last_package_and_all_packages() {
    use materialcraft_engine::{Session, core::Package};
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut app = MaterialCraftApp::headless(Session::new(Package::new("Untitled package")), UiState::default());
    app.ui.dock.close(materialcraft_ui_egui::docking::Panel::Library);
    let mut harness = harness(app, 1600.0, 960.0);
    settle(&mut harness, 4);
    harness.get(By::new().role(Role::TreeItem).label("Untitled package")).click_secondary();
    settle(&mut harness, 3);
    harness.get(By::new().role(Role::MenuItem).label("Close package(s)")).click();
    settle(&mut harness, 4);

    assert!(harness.state().session.open_packages().is_empty());
    assert_eq!(harness.query_all(By::new().role(Role::TreeItem)).count(), 0);
    assert!(harness.get_all(By::new().role(Role::Button).label("Save")).all(|button| button.accesskit_node().is_disabled()));

    save(&mut harness, &directory, "explorer-no-open-projects");

    harness.get(By::new().role(Role::Button).label("Graph...")).click();
    settle(&mut harness, 3);
    harness.get_by_label("Create").click();
    settle(&mut harness, 5);

    assert_eq!(harness.state().session.open_packages().len(), 1);
    assert!(harness.state().session.graph().is_ok());

    harness.state_mut().run("file.newPackage", json!({"name": "Second"})).unwrap();
    let context = harness.ctx.clone();
    materialcraft_ui_egui::menus::invoke(harness.state_mut(), &context, "ui.closeAll");
    settle(&mut harness, 3);

    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_some());

    harness.get_by_label("Cancel").click();
    settle(&mut harness, 3);

    assert_eq!(harness.state().session.open_packages().len(), 2);

    materialcraft_ui_egui::menus::invoke(harness.state_mut(), &context, "ui.closeAll");
    settle(&mut harness, 3);
    harness.get_by_label("Don't Save").click();
    settle(&mut harness, 5);

    assert!(harness.state().session.open_packages().is_empty());
    assert_eq!(harness.query_all(By::new().role(Role::TreeItem)).count(), 0);
    assert!(materialcraft_ui_egui::unsaved::held(harness.state()).is_none());

    save(&mut harness, &directory, "explorer-after-close-all");
}

#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn explorer_resources_drag_into_the_graph() {
    use materialcraft_engine::{core::Value, file_cmds, formats};
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("file.newPackage", json!({"name": "Drag resources"})).unwrap();
    app.run("file.new", json!({"template": "empty"})).unwrap();
    app.session.graph_mut().unwrap().size = [4; 2];
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2" fill="red"/></svg>"#;
    file_cmds::add_resource(&mut app.session, "Mask.svg", svg.to_vec(), None).unwrap();
    let bitmap = formats::encode(&formats::decode(svg, false).unwrap(), "png", formats::Depth::U8, true).unwrap();
    file_cmds::add_resource(&mut app.session, "Paint.png", bitmap, None).unwrap();
    app.ui.dock.close(materialcraft_ui_egui::docking::Panel::Library);
    let document = app.session.document_id;
    let mut harness = harness(app, 1600.0, 960.0);
    settle(&mut harness, 6);

    for (index, (name, definition)) in [("Mask", "svg"), ("Paint", "bitmap")].into_iter().enumerate() {
        let start = harness.get(By::new().role(Role::TreeItem).label(name)).rect().center();
        let end = harness.state().graph.view.center() + egui::vec2(index as f32 * 200.0 - 100.0, 0.0);
        harness.event(egui::Event::PointerMoved(start));
        harness.step();
        harness.event(egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        harness.step();
        for position in [start + egui::vec2(12.0, 0.0), end] {
            harness.event(egui::Event::PointerMoved(position));
            harness.step();
        }
        harness.event(egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        settle(&mut harness, 8);

        // A drop starts an asynchronous cook; other GPU tests may still be using the worker pool
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while (harness.state().cooker.busy() || harness.state().session.dirty) && std::time::Instant::now() < deadline {
            settle(&mut harness, 1);
        }
        assert!(!harness.state().cooker.busy() && !harness.state().session.dirty, "the resource preview cook must complete");

        let session = &harness.state().session;
        assert_eq!(session.document_id, document);
        let graph = session.graph().unwrap();
        assert_eq!(graph.nodes.len(), index + 1, "dragging {name} must add exactly one node");
        let node = graph.nodes.last().unwrap();
        assert_eq!(node.def, definition);
        assert_eq!(node.params["resource"], Value::Text(name.into()));
        assert!(session.cooked.nodes[&node.id].error.is_none());
        let bounds = harness.state().graph.rects.iter().find(|(id, _)| *id == node.id).unwrap().1;
        assert!((bounds.center().x - end.x).abs() < 2.0, "the node must land at the pointer");

        harness.state_mut().run("edit.undo", json!({})).unwrap();

        assert_eq!(harness.state().session.graph().unwrap().nodes.len(), index);
        assert_eq!(harness.state().session.pkg.resources.len(), 2);

        harness.state_mut().run("edit.redo", json!({})).unwrap();
        settle(&mut harness, 5);
    }
    save(&mut harness, &directory, "explorer-resource-drops");
}

#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn explorer_resources_folder_is_hidden_until_an_asset_is_imported() {
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut harness = harness(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()), 1600.0, 960.0);
    settle(&mut harness, 4);
    let resources = || By::new().role(Role::TreeItem).label("Resources");

    assert!(harness.query(resources()).is_none());

    save(&mut harness, &directory, "explorer-empty-resources-hidden");
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2"/></svg>"#;
    materialcraft_engine::file_cmds::add_resource(&mut harness.state_mut().session, "Mask.svg", svg.to_vec(), None).unwrap();
    settle(&mut harness, 4);

    assert!(harness.query(resources()).is_some());

    harness.state_mut().run("edit.undo", json!({})).unwrap();
    settle(&mut harness, 4);

    assert!(harness.query(resources()).is_none());
}

#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn explorer_folder_properties_and_saved_package_names() {
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.session.pkg.name = "Untitled".into();
    app.run("folder.create", json!({"name": "Tools"})).unwrap();
    app.run("folder.create", json!({"parent": "Resources", "name": "Masks"})).unwrap();
    let mut harness = harness(app, 1600.0, 960.0);
    settle(&mut harness, 5);
    let tree = |name| By::new().role(Role::TreeItem).label(name);
    let input = |name| By::new().role(Role::TextInput).label(name);

    assert!(harness.query(tree("Untitled*")).is_some());

    let position = harness.get(tree("Resources")).rect().center();
    super::click_canvas(&mut harness, position);

    assert_eq!(harness.get(input("Identifier")).value().as_deref(), Some("Resources"));

    let position = harness.get(input("Description")).rect().center();
    super::click_canvas(&mut harness, position);
    harness.get(input("Description")).type_text("Original texture assets");
    settle(&mut harness, 2);
    let position = harness.get(tree("Tools")).rect().center();
    super::click_canvas(&mut harness, position);

    assert_eq!(harness.state().session.pkg.folder_descriptions["Resources"], "Original texture assets");

    let position = harness.get(input("Description")).rect().center();
    super::click_canvas(&mut harness, position);
    harness.get(input("Description")).type_text("Reusable graph helpers");
    settle(&mut harness, 2);

    // Saving while a field still has focus must commit its draft
    // The harness cannot answer the save dialog, so the chord commits the draft at the command board and
    // `file.saveAs` stands in for the dialog's answer.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    settle(&mut harness, 4);
    harness.state_mut().run("file.saveAs", json!({"path": directory.join("Folder attributes.sbs")})).unwrap();
    settle(&mut harness, 4);

    assert_eq!(harness.state().session.pkg.folder_descriptions["Tools"], "Reusable graph helpers");
    assert!(harness.query(tree("Folder attributes.sbs")).is_some());

    save(&mut harness, &directory, "explorer-folder-properties");
    harness.state_mut().run("file.saveAs", json!({"path": directory.join("Folder attributes.mcraft")})).unwrap();
    settle(&mut harness, 4);

    assert!(harness.query(tree("Folder attributes.mcraft")).is_some());

    let position = harness.get(tree("Resources")).rect().center();
    super::click_canvas(&mut harness, position);
    save(&mut harness, &directory, "explorer-resources-properties");
    harness.get(tree("Resources")).click_secondary();
    settle(&mut harness, 2);
    harness.get(By::new().role(Role::MenuItem).label("New")).click();
    settle(&mut harness, 2);
    for name in ["Graph", "Function Graph"] {
        assert!(harness.query(By::new().role(Role::MenuItem).label(name)).is_none());
    }
    save(&mut harness, &directory, "explorer-resources-new-folder");
    harness.get(By::new().role(Role::MenuItem).label("Folder")).click();
    settle(&mut harness, 4);

    assert!(harness.state().session.pkg.folder_paths().contains("Resources/Untitled_Folder_1"));
    assert_eq!(harness.get(input("Identifier")).value().as_deref(), Some("Untitled_Folder_1"));

    let position = harness.get(input("Identifier")).rect().center();
    super::click_canvas(&mut harness, position);
    harness.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::COMMAND, egui::Key::A);
    harness.get(input("Identifier")).type_text("Textures");
    settle(&mut harness, 2);
    let position = harness.get(tree("Tools")).rect().center();
    super::click_canvas(&mut harness, position);

    assert!(harness.state().session.pkg.folder_paths().contains("Resources/Textures"));
}

#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn explorer_selection_does_not_open_documents_or_graphs() {
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.session.pkg.name = "Source".into();
    app.run("graph.rename", json!({"name": "Material"})).unwrap();
    let output = app.run("graph.node.add", json!({"def": "output", "params": {"identifier": "result"}})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.node.add", json!({"def": "input_color", "params": {"identifier": "input"}})).unwrap();
    app.run("folder.create", json!({"name": "Tools"})).unwrap();
    app.run("file.new", json!({"folder": "Tools", "kind": "function", "name": "Helper"})).unwrap();
    let source = app.session.document_id;
    app.run("file.newPackage", json!({"name": "Active"})).unwrap();
    let active = (app.session.document_id, app.session.graph);
    let selection = app.session.selection.clone();
    let view = app.session.view2d.node;
    let mut harness = harness(app, 1600.0, 960.0);
    settle(&mut harness, 5);

    for label in ["Source*", "Tools", "Material", "Helper", "Result", "Input"] {
        let position = harness.get(By::new().role(Role::TreeItem).label(label)).rect().center();
        super::click_canvas(&mut harness, position);

        assert_eq!((harness.state().session.document_id, harness.state().session.graph), active, "single click on {label}");
        assert_eq!(harness.state().session.selection, selection, "single click on {label}");
        assert_eq!(harness.state().session.view2d.node, view, "single click on {label}");
    }
    save(&mut harness, &directory, "explorer-select-without-opening");

    let position = harness.get(By::new().role(Role::TreeItem).label("Helper")).rect().center();
    super::double_click(&mut harness, position);
    assert_eq!(harness.state().session.document_id, source);
    assert_eq!(harness.state().session.graph().unwrap().name, "Helper");

    let position = harness.get(By::new().role(Role::TreeItem).label("Material")).rect().center();
    super::click_canvas(&mut harness, position);
    assert_eq!(harness.state().session.graph().unwrap().name, "Helper");
    super::double_click(&mut harness, position);
    assert_eq!(harness.state().session.graph().unwrap().name, "Material");

    let position = harness.get(By::new().role(Role::TreeItem).label("Result")).rect().center();
    super::double_click(&mut harness, position);
    assert_eq!(harness.state().session.selection, vec![materialcraft_engine::core::NodeId(output)]);
    assert_eq!(harness.state().session.view2d.node, Some(materialcraft_engine::core::NodeId(output)));
    save(&mut harness, &directory, "explorer-double-click-open");
}
