use serde_json::{Value, json};

use super::*;

/// One 16 px graph, New_graph, with two connected outputs: base_color (base color usage) and height
fn app() -> MaterialCraftApp {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
    app.run("graph.size", json!({"width": 16}));
    for (identifier, usage) in [("base_color", "baseColor"), ("height", "height")] {
        let usage = materialcraft_engine::core::ComponentUsage::index(usage);
        let source = app.run("graph.node.add", json!({"def": "uniform"})).unwrap()["id"].as_u64().unwrap();
        app.run("graph.node.add", json!({"def": "output", "params": {"identifier": identifier, "usage": usage}, "connectFrom": {"node": source}})).unwrap();
    }
    app
}

fn temp(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("mc-export-window-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

fn files(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .map_or_else(|_| Vec::new(), |entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect());
    names.sort();
    names
}

#[test]
fn selection_names_the_checked_outputs_and_their_color_spaces() {
    let app = app();
    let graph = app.session.graph().unwrap();
    let mut settings = ExportSettings::default();

    let (outputs, color_spaces) = settings.selection(graph).unwrap();
    assert_eq!(outputs, Value::Null, "with every output checked, file.export writes them all");
    assert_eq!(color_spaces, json!({}), "unpicked outputs follow the encoder's defaults");

    settings.skipped_outputs.insert(output_key("New_graph", "height"));
    settings.color_spaces.insert(output_key("New_graph", "base_color"), materialcraft_engine::ColorSpace::Linear);
    assert_eq!(settings.selection(graph).unwrap(), (json!(["base_color"]), json!({"base_color": "linear"})));

    settings.include_all(graph, false);
    assert_eq!(settings.selection(graph), None);
    settings.include_all(graph, true);
    assert!(settings.skipped_outputs.is_empty());
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn from_graph_writes_only_the_checked_outputs() {
    let mut app = app();
    let directory = temp("from-graph");
    let mut settings = ExportSettings { destination: directory.display().to_string(), pattern: "$(identifier)".into(), ..ExportSettings::default() };
    settings.skipped_outputs.insert(output_key("New_graph", "height"));
    app.ui.export_tab = ExportTab::FromGraph;

    assert!(export(&mut app, &settings));

    assert_eq!(files(&directory), ["base_color.png"]);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_queued_image_export_finishes_its_submitted_document_after_the_editor_closes_it() {
    use craft_ui::shell::embed::CloseDecision;
    use egui_kittest::{Harness, kittest::Queryable};

    let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
    let directory = tempfile::tempdir().unwrap();
    let settings = ExportSettings { destination: directory.path().display().to_string(), pattern: "$(identifier)".into(), ..Default::default() };
    let mut harness = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        let mut app = app();
        app.material_export = PublishJobs::new(jobs.clone(), craft_host::Wake::new(|| {}));
        app.ui.export = settings.clone();
        app
    });
    harness.run_steps(4);
    open(harness.state_mut(), ExportTab::FromGraph);
    harness.run_steps(4);
    harness.get_by_label("Export outputs").click();
    harness.run_steps(4);

    let app = harness.state_mut();
    assert!(!app.ui.windows.export && app.material_export.busy());
    assert!(files(directory.path()).is_empty());
    assert!(!export(app, &settings), "an overlapping submission cannot replace the accepted job");
    app.run("package.closeAll", json!({"discard": true})).unwrap();
    assert_eq!(crate::unsaved::close_requested(app), CloseDecision::Hold);
    assert!(jobs.run_next());
    poll(app);

    assert_eq!(files(directory.path()), ["base_color.png", "height.png"]);
    assert_eq!(app.toasts.last().unwrap().text, "Exported 2 files");
    assert_eq!(crate::unsaved::close_requested(app), CloseDecision::Close);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn batch_writes_every_material_graph_at_the_output_size() {
    let mut app = app();
    app.run("file.new", json!({"name": "Second", "template": "empty"})).unwrap();
    let source = app.run("graph.node.add", json!({"def": "uniform"})).unwrap()["id"].clone();
    app.run("graph.node.add", json!({"def": "output", "params": {"identifier": "mask"}, "connectFrom": {"node": source}})).unwrap();
    let directory = temp("batch");
    let mut settings = ExportSettings { destination: directory.display().to_string(), ..ExportSettings::default() };
    settings.batch = BatchExportSettings { width: 64, height: 32, linked: false };
    app.ui.export_tab = ExportTab::Batch;

    assert!(export(&mut app, &settings));

    assert_eq!(files(&directory), ["New_graph_base_color.png", "New_graph_height.png", "Second_mask.png"]);

    let image = materialcraft_engine::formats::decode(&std::fs::read(directory.join("Second_mask.png")).unwrap(), true).unwrap();

    assert_eq!((image.width(), image.height()), (64, 32));

    let _ = std::fs::remove_dir_all(directory);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_batch_reports_written_files_if_a_later_graph_cannot_be_exported() {
    let mut app = app();
    app.run("graph.duplicate", json!({})).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let blocked = format!("{}_height.png", app.session.graph().unwrap().name);
    std::fs::write(directory.path().join(&blocked), b"existing").unwrap();
    let settings = ExportSettings { destination: directory.path().display().to_string(), ..Default::default() };
    app.ui.export_tab = ExportTab::Batch;

    assert!(export(&mut app, &settings));
    assert_eq!(crate::unsaved::close_requested(&mut app), craft_ui::shell::embed::CloseDecision::Hold);
    poll(&mut app);
    assert!(!app.material_export.quit_after_export, "the window stays open to show the failed export");
    let report = app.toasts.last().unwrap();
    assert!(report.error && report.text.contains("Exported 2 files") && report.text.contains(&blocked), "{}", report.text);
    assert!(directory.path().join("New_graph_base_color.png").is_file());
    assert_eq!(std::fs::read(directory.path().join(blocked)).unwrap(), b"existing");
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "release replay of the 2K mixed project from docs/optimization/replay.py"]
fn measure_export_window_submission_and_file_delivery() {
    use sha2::{Digest, Sha256};
    use std::time::{Duration, Instant};

    let path = std::env::var("MC_EXPORT_REPLAY_PROJECT").expect("path to the generated mixed.mcraft");
    let mut app = app();
    app.run("file.open", json!({"path": path})).unwrap();
    app.material_export = PublishJobs::new(std::sync::Arc::new(craft_host::ThreadJobs), craft_host::Wake::new(|| {}));
    let temporary = tempfile::tempdir().unwrap();
    let directory = temporary.path();
    let mut settings = ExportSettings { destination: directory.display().to_string(), depth: 16, ..Default::default() };
    let graph = app.session.graph().unwrap().sbs_path();
    for id in ["height", "normal"] {
        settings.color_spaces.insert(output_key(&graph, id), materialcraft_engine::ColorSpace::Raw);
    }
    app.ui.export_tab = ExportTab::FromGraph;

    let start = Instant::now();
    assert!(export(&mut app, &settings));
    let submitted = start.elapsed();
    let pending = app.material_export.busy();
    while app.material_export.busy() {
        assert!(start.elapsed() < Duration::from_secs(90));
        poll(&mut app);
        std::thread::sleep(Duration::from_millis(2));
    }
    let completed = start.elapsed();
    let names = files(directory);
    assert_eq!(names, ["Atomic_sample_height.png", "Atomic_sample_normal.png"]);
    let digests = names.iter().map(|name| format!("{:x}", Sha256::digest(std::fs::read(directory.join(name)).unwrap()))).collect::<Vec<_>>();
    println!("export-window,{:.3},{:.3},{pending},{}", submitted.as_secs_f64() * 1000.0, completed.as_secs_f64() * 1000.0, digests.join(","));
}

#[test]
fn unwired_options_say_they_are_not_available_yet() {
    let mut app = app();
    let directory = temp("unwired");
    let planned = ExportSettings { destination: directory.display().to_string(), format: "dds".into(), ..ExportSettings::default() };

    app.ui.export_tab = ExportTab::FromGraph;
    assert!(!export(&mut app, &planned));
    assert!(app.toasts.last().unwrap().text.contains("isn't available yet"));
    assert!(!directory.exists(), "nothing is written");
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn material_dialog_rejects_another_package_with_the_same_graph_path() {
    for tab in [ExportTab::Mcmat, ExportTab::MaterialX] {
        let mut app = app();
        open(&mut app, tab);
        let draft = app.ui.export_draft.clone().unwrap();
        let original = app.session.document_id;
        app.run("file.newPackage", json!({})).unwrap();
        app.run("file.new", json!({"name": draft.material.root, "template": "empty"})).unwrap();
        assert!(app.session.pkg.graph_by_name(&draft.material.root).is_some());
        assert!(!publish(&mut app, &draft));
        assert!(app.toasts.last().unwrap().text.contains("export package changed"));
        assert!(!app.material_export.busy());

        // Switching back preserves the original dialog and reaches destination validation
        app.run("package.activate", json!({"document": original})).unwrap();
        assert!(!publish(&mut app, &draft));
        assert!(app.toasts.last().unwrap().text.contains("export destination"));
    }
}

#[test]
fn material_dialog_does_not_restore_a_closed_package_identity() {
    let mut app = app();
    open(&mut app, ExportTab::Mcmat);
    let draft = app.ui.export_draft.clone().unwrap();
    app.run("package.closeAll", json!({"discard": true})).unwrap();
    assert!(!publish(&mut app, &draft));
    assert!(app.toasts.last().unwrap().text.contains("export package changed"));
    app.run("file.new", json!({"name": draft.material.root, "template": "empty"})).unwrap();
    app.toasts.clear();
    assert!(!publish(&mut app, &draft));
    assert!(app.toasts.last().unwrap().text.contains("export package changed"));
    open(&mut app, ExportTab::Mcmat);
    let reopened = app.ui.export_draft.as_ref().unwrap();
    assert_eq!(reopened.material.document, Some(app.session.document_id));
    assert_ne!(reopened.material.document, draft.material.document);
}

#[test]
fn material_dialog_identity_is_not_saved_in_preferences() {
    let mut app = app();
    open(&mut app, ExportTab::Mcmat);
    let draft = app.ui.export_draft.as_ref().unwrap();
    let stored = serde_json::to_value(draft).unwrap();
    assert!(stored["material"].get("document").is_none());
    let restored: ExportSettings = serde_json::from_value(stored).unwrap();
    assert_eq!(restored.material.document, None);
}

#[test]
fn folder_graphs_keep_independent_output_selection_and_color_spaces() {
    let app = app();
    let mut indoor = app.session.graph().unwrap().clone();
    indoor.name = "Oak".into();
    indoor.folder = "Indoor".into();
    let mut outdoor = indoor.clone();
    outdoor.folder = "Outdoor".into();
    let mut settings = ExportSettings::default();

    settings.include_all(&indoor, false);
    assert!(settings.selection(&indoor).is_none());
    assert_eq!(settings.selection(&outdoor).unwrap(), (Value::Null, json!({})));

    settings.include_all(&indoor, true);
    settings.color_spaces.insert(output_key(&indoor.sbs_path(), "base_color"), materialcraft_engine::ColorSpace::Linear);

    assert_eq!(settings.selection(&indoor).unwrap(), (Value::Null, json!({"base_color":"linear"})));
    assert_eq!(settings.selection(&outdoor).unwrap(), (Value::Null, json!({})));
}

#[test]
fn material_export_reports_missing_shader_connections_on_every_platform() {
    assert_eq!(material_export_message(&Value::Null), tr("Material exported"));
    let message = material_export_message(&json!({"unmapped":["custom_output"]}));
    assert!(message.contains(tr("Exported without shader connections")));
    assert!(message.contains("custom_output"));
}

/// Each tab of the Export window, clicked by its label in the whole window, becomes the shown tab.
#[test]
fn each_tab_shows_when_clicked() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let mut harness = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app()
    });
    harness.run_steps(4);
    open(harness.state_mut(), ExportTab::FromGraph);
    harness.run_steps(4);
    for tab in [ExportTab::Batch, ExportTab::MaterialX, ExportTab::Mcmat, ExportTab::FromGraph] {
        harness.get_all_by_label(tab.label()).last().expect("the tab").click();
        harness.run_steps(4);
        assert_eq!(harness.state().ui.export_tab, tab, "clicking {} shows it", tab.label());
    }
}

/// Refuses its first spawn (a thread the OS would not start), then runs each job inline
#[cfg(not(target_arch = "wasm32"))]
struct RefuseFirstSpawn(std::sync::atomic::AtomicBool);

#[cfg(not(target_arch = "wasm32"))]
impl craft_host::Jobs for RefuseFirstSpawn {
    fn spawn(&self, _name: &str, job: Box<dyn FnOnce() + Send>) {
        if self.0.swap(true, std::sync::atomic::Ordering::SeqCst) {
            job();
        }
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn material_export_recovers_when_its_worker_cannot_start() {
    let mut app = app();
    let jobs = std::sync::Arc::new(RefuseFirstSpawn(std::sync::atomic::AtomicBool::new(false)));
    app.material_export = PublishJobs::new(jobs, craft_host::Wake::new(|| {}));
    app.material_export.submit(&app.session, |session| {
        materialcraft_engine::execute(session, "file.exportMaterial", &json!({})).map(|report| material_export_message(&report)).map_err(|e| e.to_string())
    });
    assert!(app.material_export.busy(), "the refused export is still queued");

    poll(&mut app);
    assert!(!app.material_export.busy(), "the next pass starts the queued export, so a later export is not refused forever");
    assert!(app.toasts.last().is_some_and(|toast| toast.error), "the export's outcome is reported");
}

/// A panic in a material export is reported as the export's error, which the next poll toasts.
#[test]
fn a_panicking_material_export_is_an_error() {
    let error = reported(|| panic!("the export broke")).expect_err("a panic is an error");
    assert!(!error.is_empty());
    assert_eq!(reported(|| Ok("Exported".to_string())), Ok("Exported".to_string()));
}
