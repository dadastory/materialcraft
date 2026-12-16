#[cfg(test)]
mod cook_tests {
    use crate::MaterialCraftApp;
    use crate::cook::{drive, start};
    use crate::state::UiState;
    use materialcraft_engine::{execute, sample_session};
    use serde_json::json;

    fn wait_and_drive(app: &mut MaterialCraftApp, ctx: &egui::Context) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while std::time::Instant::now() < deadline {
            drive(app, ctx);
            if !app.cooker.busy() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("background cook never finished");
    }

    #[test]
    fn cpu_preview_releases_intermediates_and_recovers_selected_pixels_without_history() {
        let mut session = materialcraft_engine::new_session();
        let graph = session.graph_mut().unwrap();
        graph.size = [8, 7];
        let source = graph.add_node("uniform", [0.0; 2]);
        let output = graph.add_node("output", [0.0; 2]);
        graph.connect(source, "output", output, "input").unwrap();
        let mut app = MaterialCraftApp::headless(session, UiState::default());
        let ctx = egui::Context::default();
        execute(&mut app.session, "session.resources", &json!({"gpuFilters":false, "cacheMib":0})).unwrap();

        start(&mut app, &ctx);
        wait_and_drive(&mut app, &ctx);

        let cooked = &app.session.cooked;
        assert!(cooked.nodes[&source].outputs[0].is_thumbnail());
        assert!(cooked.nodes[&source].outputs[0].ready_image().is_none());
        let expected = cooked.image(output, 0).unwrap().clone();

        execute(&mut app.session, "graph.select", &json!({"ids":[source.0]})).unwrap();
        wait_and_drive(&mut app, &ctx);

        let selected = &app.session.cooked.nodes[&source].outputs[0];
        assert!(!selected.is_thumbnail());
        assert_eq!(selected.ready_image(), Some(&expected));
        assert!(app.session.blur_executor.is_none());
    }

    /// A background cook of version A lands after a synchronous cook of version B (as in
    /// `session.inspect`): B's results must survive.
    #[test]
    fn stale_background_cook_does_not_overwrite_newer_sync_cook() {
        let mut session = sample_session();
        session.graph_mut().unwrap().size = [6; 2];
        let mut app = MaterialCraftApp::headless(session, UiState::default());
        let ctx = egui::Context::default();

        start(&mut app, &ctx); // cook of version A runs in the background
        let added = execute(&mut app.session, "graph.node.add", &json!({"def": "uniform", "at": [0, 0]})).unwrap();
        let id = materialcraft_engine::core::NodeId(added["id"].as_u64().unwrap());
        assert!(app.session.dirty);
        app.session.cook_if_dirty(); // version B cooked synchronously, dirty cleared
        assert!(app.session.cooked.nodes.contains_key(&id));

        wait_and_drive(&mut app, &ctx);
        assert!(app.session.cooked.nodes.contains_key(&id), "stale cook replaced the newer results");
    }

    #[test]
    #[ignore = "timed preview replay; GPU preference or automatic 2K execution requires a Vulkan adapter"]
    fn worker_publishes_matching_mixed_previews_after_edit_and_undo() {
        let large = std::env::var("MC_EDITOR_REPLAY_2K").as_deref() == Ok("1");
        let size: u32 = if large { 2048 } else { 512 };
        let mut session = materialcraft_engine::Session::new(materialcraft_engine::atomic_sample().unwrap());
        session.pkg.graphs[0].size = [size.ilog2(); 2];
        for (command, params) in [
            ("graph.node.add", json!({"def":"directional_blur","connectFrom":{"node":6},"params":{"intensity":3.125}})),
            ("graph.connect", json!({"from":9,"to":7,"toPort":"input"})),
            ("graph.node.add", json!({"def":"grayscale_conversion","connectFrom":{"node":6}})),
            ("graph.node.add", json!({"def":"normal","connectFrom":{"node":10}})),
            ("graph.node.add", json!({"def":"output","connectFrom":{"node":11},"params":{"identifier":"normal","usage":1}})),
        ] {
            execute(&mut session, command, &params).unwrap();
        }
        let mut app = MaterialCraftApp::headless(session, UiState::default());
        let ctx = egui::Context::default();
        let route = match std::env::var("MATERIALCRAFT_COMPUTE").as_deref() {
            Ok("cpu") => "cpu",
            Ok("gpu") => "gpu",
            _ if large => "gpu",
            _ => "cpu",
        };

        for stage in ["cold", "warm", "edit", "undo"] {
            if stage == "edit" {
                execute(&mut app.session, "graph.node.param", &json!({"id":9,"param":"intensity","value":5.375})).unwrap();
            } else if stage == "undo" {
                execute(&mut app.session, "edit.undo", &json!({})).unwrap();
            }

            let start_time = std::time::Instant::now();
            start(&mut app, &ctx);
            wait_and_drive(&mut app, &ctx);
            let latency = start_time.elapsed();
            let mut oracle = materialcraft_engine::Session::new(app.session.pkg.clone());
            oracle.cook();

            let result = &app.session.cooked;
            for id in [7, 12].map(materialcraft_engine::core::NodeId) {
                let preview = result.image(id, 0).unwrap();
                assert_eq!((preview.width(), preview.height()), (size, size));
                assert_eq!(preview.data(), oracle.cooked.image(id, 0).unwrap().data());
            }
            let filters = [6, 9].map(|id| result.nodes[&materialcraft_engine::core::NodeId(id)].backend());
            assert_eq!(
                filters,
                match stage {
                    "cold" => [route, route],
                    "edit" => ["cache", route],
                    "undo" if large => ["cache", route],
                    _ => ["cache", "cache"],
                }
            );
            execute(&mut app.session, "graph.select", &json!({"ids":[9]})).unwrap();
            let displayed = match filters[1] {
                "gpu" => "GPU",
                "cache" => "Cache",
                _ => "CPU",
            };
            assert!(crate::toolbar::readout(&app).contains(&format!("Selected node: {displayed}")));
            println!("preview,{stage},{:.3},{filters:?}", latency.as_secs_f64() * 1000.0);
        }

        // Replace the document while a real worker holds the previous package and its cache
        execute(&mut app.session, "graph.node.param", &json!({"id":6,"param":"intensity","value":4.25})).unwrap();
        start(&mut app, &ctx);
        execute(&mut app.session, "file.new", &json!({"newPackage":true,"template":"empty","size":64})).unwrap();
        let added = execute(&mut app.session, "graph.node.add", &json!({"def":"uniform","params":{"color_mode":true,"color":[1,0,0,1]}})).unwrap();
        let id = materialcraft_engine::core::NodeId(added["id"].as_u64().unwrap());
        wait_and_drive(&mut app, &ctx);

        assert_eq!(app.session.cooked.nodes.len(), 1);
        let replacement = app.session.cooked.image(id, 0).unwrap();
        assert_eq!((replacement.width(), replacement.height()), (64, 64));
        assert_eq!(replacement.get(0, 0, false), [1.0, 0.0, 0.0, 1.0]);
    }
}

#[cfg(test)]
mod worker_failure_tests {
    use crate::MaterialCraftApp;
    use crate::cook::{drive, guard};
    use crate::state::UiState;
    use materialcraft_engine::PreviewCook;
    use materialcraft_engine::sample_session;

    fn app() -> MaterialCraftApp {
        let mut session = sample_session();
        session.graph_mut().unwrap().size = [6; 2];
        session.cook();
        MaterialCraftApp::headless(session, UiState::default())
    }

    #[test]
    fn guard_turns_a_panic_into_an_error() {
        let r: Result<u32, String> = guard("test", || -> Result<u32, String> { panic!("boom") });
        let e = r.unwrap_err();
        assert!(e.contains("boom"), "{e}");
        assert_eq!(guard("test", || Ok::<_, String>(7)).unwrap(), 7);
    }

    #[test]
    fn guard_reports_unknown_panic_payload_instead_of_empty() {
        let r: Result<u32, String> = guard("test", || -> Result<u32, String> { std::panic::panic_any(42) });
        let e = r.unwrap_err();
        assert!(e.contains("unknown"), "{e}");
        assert!(!e.trim_end().ends_with(':'), "{e}");
    }

    #[test]
    fn a_panicked_cook_worker_reports_errors_on_every_node() {
        let mut app = app();
        assert!(app.session.cook_failures().0.is_empty());
        let (tx, rx) = std::sync::mpsc::channel::<Result<PreviewCook, String>>();
        app.cooker.rx = Some(rx);
        app.cooker.epoch = app.session.cook_epoch;
        tx.send(Err("boom".into())).unwrap();
        app.session.dirty = false;
        drive(&mut app, &egui::Context::default());
        assert!(!app.cooker.busy());
        let (failed, _) = app.session.cook_failures();
        assert!(!failed.is_empty());
        assert!(failed.iter().all(|(_, e)| e.contains("boom")));
        assert!(app.toasts.iter().any(|t| t.error && t.text.contains("boom")));
    }

    #[test]
    fn a_dead_cook_worker_is_reported_not_silent() {
        let mut app = app();
        let (tx, rx) = std::sync::mpsc::channel::<Result<PreviewCook, String>>();
        app.cooker.rx = Some(rx);
        app.cooker.epoch = app.session.cook_epoch;
        drop(tx);
        app.session.dirty = false;
        drive(&mut app, &egui::Context::default());
        assert!(!app.cooker.busy());
        assert!(app.toasts.iter().any(|t| t.error));
        assert!(!app.session.cook_failures().0.is_empty());
    }
}

#[test]
fn stale_worker_failure_does_not_replace_a_newer_sync_cook() {
    let mut session = materialcraft_engine::sample_session();
    session.graph_mut().unwrap().size = [6; 2];
    session.cook();
    let mut app = crate::MaterialCraftApp::headless(session, crate::UiState::default());
    let (tx, rx) = std::sync::mpsc::channel();
    app.cooker.rx = Some(rx);
    app.cooker.epoch = app.session.cook_epoch.wrapping_sub(1);
    tx.send(Err("stale failure".into())).unwrap();
    let count = app.session.cooked.nodes.len();
    crate::cook::drive(&mut app, &egui::Context::default());
    assert_eq!(app.session.cooked.nodes.len(), count);
    assert!(app.session.cook_failures().0.is_empty());
    assert!(app.toasts.is_empty());
}
