//! Agent requests in the open window (the ArtCraft Launcher's switch): files are opened and saved
//! only in the agent folders, also by the clicks and shortcuts an agent's input makes, and the
//! person's own control channel stays as it was.

use craft_control::agents::AgentFolders;
use materialcraft_ui_egui::agents::AgentScope;
use materialcraft_ui_egui::control::{handle, handle_agent};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::{Value, json};

fn app() -> MaterialCraftApp {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    app.ui.windows.home = false;
    app
}

fn scope(folder: &std::path::Path) -> AgentScope {
    let mut folders = AgentFolders::default();
    folders.write = Some(folder.to_path_buf());
    AgentScope::new(folders, None).unwrap()
}

fn path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn an_agent_opens_and_saves_only_in_its_folders() {
    let (folder, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let scope = scope(folder.path());
    let ctx = egui::Context::default();
    let mut app = app();
    let agent = |app: &mut MaterialCraftApp, method: &str, params: Value| handle_agent(app, &ctx, method, &params, &scope);

    // Host paths are refused, through the file tools and through engine commands alike.
    let elsewhere = path_text(&outside.path().join("x.sbs"));
    assert_eq!(agent(&mut app, "package.save", json!({"path": elsewhere}))["ok"], false);
    assert_eq!(agent(&mut app, "command.run", json!({"id": "file.saveAs", "params": {"path": path_text(&outside.path().join("y.sbs"))}}))["ok"], false);
    // Menu items that write the package's own file, and UI state that names files, are the person's.
    assert_eq!(agent(&mut app, "ui.menu.invoke", json!({"id": "file.save"}))["ok"], false);
    assert_eq!(agent(&mut app, "ui.set", json!({"recent": [path_text(&outside.path().join("z.sbs"))]}))["ok"], false);
    assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none(), "something was written outside the agent folder");

    // Inside the folder: saved there, and the window keeps the file's real path for Save and the title.
    let saved = agent(&mut app, "package.save", json!({"path": "made.sbs"}));
    assert_eq!(saved["ok"], true, "{saved}");
    let made = folder.path().join("made.sbs");
    assert!(made.is_file());
    assert_eq!(app.session.path.as_deref(), Some(path_text(&made).as_str()));
    // Without a path: the package's own file, which is in the folder now.
    assert_eq!(agent(&mut app, "package.save", json!({}))["ok"], true);
    let opened = agent(&mut app, "package.open", json!({"path": "made.sbs"}));
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(app.session.path.as_deref(), Some(path_text(&made).as_str()));

    let folders = agent(&mut app, "agent.folders", json!({}));
    assert_eq!(folders["result"]["write_folder"], json!(path_text(folder.path())), "{folders}");
    assert_eq!(folders["result"]["confined"], true);
    assert!(!app.agent_driven(), "nothing an agent sent is still running");

    // The person's own `--control` channel is not held to the agent folders.
    let mine = outside.path().join("mine.sbs");
    let r = handle(&mut app, &ctx, "command.run", &json!({"id": "file.saveAs", "params": {"path": path_text(&mine)}}));
    assert_eq!(r["ok"], true, "{r}");
    assert!(mine.is_file());
}

/// File > Save writes the package's own file, wherever it is: while an agent's input drives the window (it was
/// queued through the agent link and has not all run) its shortcut and menu click save nothing; once it has run the
/// person's File > Save works again.
#[test]
fn an_agents_shortcuts_and_clicks_dont_save_outside_its_folders() {
    let outside = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = app();
    let own = outside.path().join("own.sbs");
    assert_eq!(handle(&mut app, &ctx, "command.run", &json!({"id": "file.saveAs", "params": {"path": path_text(&own)}}))["ok"], true);
    std::fs::remove_file(&own).unwrap();
    app.session.modified = true;

    // The agent link's channel marks the window agent-driven while the input an agent queued runs.
    app.agent_input = true;
    assert!(app.agent_driven());
    materialcraft_ui_egui::menus::invoke(&mut app, &ctx, "file.save");
    assert!(!own.exists(), "the agent's shortcut saved outside its folders");
    app.agent_input = false;
    materialcraft_ui_egui::menus::invoke(&mut app, &ctx, "file.save");
    assert!(own.is_file(), "the person's own File > Save stopped working");
}

/// A package the person has open outside the agent folders isn't brought forward for an agent that
/// names its host path: only paths inside the read folder reuse an open package.
#[test]
fn an_agent_cant_reach_an_open_package_outside_its_folders() {
    let (folder, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let scope = scope(folder.path());
    let ctx = egui::Context::default();
    let mut app = app();
    let private = outside.path().join("private.sbs");
    assert_eq!(handle(&mut app, &ctx, "command.run", &json!({"id": "file.saveAs", "params": {"path": path_text(&private)}}))["ok"], true);
    assert_eq!(handle(&mut app, &ctx, "command.run", &json!({"id": "file.newPackage"}))["ok"], true);
    let active = app.session.document_id;

    let r = handle_agent(&mut app, &ctx, "package.open", &json!({"path": path_text(&private)}), &scope);
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(app.session.document_id, active, "the person's package outside the agent folders came forward");
}

/// An agent saving the active package doesn't write over the file of another open package, as
/// File > Save As refuses it too; a new name is fine.
#[test]
fn an_agent_doesnt_save_over_another_open_package() {
    let folder = tempfile::tempdir().unwrap();
    let scope = scope(folder.path());
    let ctx = egui::Context::default();
    let mut app = app();
    assert_eq!(handle_agent(&mut app, &ctx, "package.save", &json!({"path": "a.sbs"}), &scope)["ok"], true);
    let first = app.session.document_id;
    assert_eq!(handle(&mut app, &ctx, "command.run", &json!({"id": "file.newPackage"}))["ok"], true);
    assert_ne!(app.session.document_id, first);

    let r = handle_agent(&mut app, &ctx, "package.save", &json!({"path": "a"}), &scope);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"].as_str().unwrap_or_default().contains("another open package"), "{r}");
    assert_eq!(handle_agent(&mut app, &ctx, "package.save", &json!({"path": "b.sbs"}), &scope)["ok"], true);
}
