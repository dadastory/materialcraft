#[cfg(test)]
mod lib_tests {
    use crate::MaterialCraftApp;
    use crate::state::UiState;
    use materialcraft_engine::sample_session;
    use serde_json::json;

    /// Guards the grid snap size (review on #347): Preferences ▸ Graph's size reaches the engine, a node added with
    /// snapping on rounds to it, and `graph.grid.size` from an agent writes the preference back.
    #[test]
    fn the_grid_size_preference_sets_what_nodes_snap_to() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.ui.prefs.grid_size = 10;
        app.apply_prefs();
        assert_eq!(app.session.grid_size, 10);
        let id = app.run("graph.node.add", json!({"def": "uniform", "at": [19, -14]})).unwrap()["id"].as_u64().unwrap();
        let node = app.session.graph().unwrap().node(materialcraft_engine::core::NodeId(id)).unwrap();
        assert_eq!(node.pos, [20.0, -10.0]);
        app.run("graph.grid.size", json!({"size": 48})).unwrap();
        assert_eq!(app.ui.prefs.grid_size, 48);
    }

    /// Guards the Help menu's, Home's and About's links (review on #347): eframe is built without its `links` feature,
    /// so the desktop install hands URLs to the system's handler; the headless install leaves them in the output, so a
    /// test opens no browser.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_runtime_opens_links_and_the_headless_one_does_not() {
        let system = || std::sync::Arc::new(craft_window::system::NoWindows);
        assert!(MaterialCraftApp::install_spec(None, system(), true).links.is_some(), "the desktop install opens links");
        assert!(MaterialCraftApp::install_spec(None, system(), false).links.is_none(), "a headless install opens none");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn autosave_leaves_one_snapshot_worker_in_flight() {
        let mut app = MaterialCraftApp::headless(sample_session(), UiState::default());

        // The revision follows edits and undo, not selection.
        let start = app.session.revision();
        app.run("graph.node.add", json!({"def": "levels"})).unwrap();
        let edited = app.session.revision();
        assert_ne!(edited, start, "an edit advances the revision");
        app.run("edit.selectNone", json!({})).unwrap();
        assert_eq!(app.session.revision(), edited, "a selection is no edit");
        app.run("edit.undo", json!({})).unwrap();
        assert_ne!(app.session.revision(), edited, "an undo advances the revision");

        // Jobs that wait for the test: the first backup stays in flight.
        let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
        app.host = std::sync::Arc::new(MaterialCraftApp::host_builder().jobs(jobs.clone()).build());
        app.ui.prefs.autosave_minutes = 1;
        app.session.modified = true;
        let interval = std::time::Duration::from_secs(60);
        let now = std::time::Instant::now();
        crate::autosave::tick(&mut app, now);
        assert_eq!(jobs.waiting(), 0, "the first tick starts the clock");

        for passed in 1..=3 {
            // A new revision each interval, so only the job in flight holds the next write back.
            app.run("graph.node.add", json!({"def": "levels"})).unwrap();
            crate::autosave::tick(&mut app, now + interval * passed + std::time::Duration::from_secs(1));
            assert_eq!(jobs.waiting(), 1, "one backup write in flight after interval {passed}");
        }

        // Guards the idle window (review on #347): with the backup in flight the timer has no deadline, yet the
        // window keeps waking to take the job's answer.
        let later = now + interval * 3 + std::time::Duration::from_secs(2);
        assert!(app.autosave.deadline(later).is_some_and(|due| due <= later + std::time::Duration::from_secs(1)), "nothing wakes the window");
    }

    /// Guards a stopped agent link (review on #347): once the input an agent queued has run, the window is the
    /// person's again, also when the link that queued it is gone.
    #[test]
    fn agent_input_ends_when_nothing_it_queued_is_left_without_the_link() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        let ctx = egui::Context::default();
        MaterialCraftApp::install_headless_runtime(&ctx, None).unwrap();
        app.agent_input = true;
        app.step(&ctx);
        assert!(!app.agent_driven(), "the agent's restriction outlived its input");
    }

    #[test]
    fn copy_and_cut_fill_the_system_clipboard_in_material_and_function_canvases() {
        use crate::function::{FunctionEditor, FunctionTarget};
        use materialcraft_engine::core::{FunctionGraph, NodeId, Value};

        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        let owner = NodeId(app.run("graph.node.add", json!({"def": "pixel_processor"})).unwrap()["id"].as_u64().unwrap());
        let target = materialcraft_engine::FunctionGraphTarget::Parameter { node: owner, parameter: "function".into() };
        app.run("graph.function.set", json!({"target": target, "function": FunctionGraph::constant(Value::Float(0.5))})).unwrap();
        let context = egui::Context::default();
        // `invoke` asks the modality, which reads the window's dialog host.
        MaterialCraftApp::install_headless_runtime(&context, None).unwrap();

        crate::menus::invoke(&mut app, &context, "edit.selectAll");
        crate::menus::invoke(&mut app, &context, "edit.copy");
        let material = app.system_clipboard.take().unwrap();
        app.function_editor = Some(FunctionEditor::new(app.session.graph, owner, FunctionTarget::Parameter("function".into())));
        crate::menus::invoke(&mut app, &context, "edit.selectAll");
        crate::menus::invoke(&mut app, &context, "edit.cut");
        let function = app.system_clipboard.take().unwrap();

        assert_eq!(serde_json::from_str::<serde_json::Value>(&material).unwrap()["nodes"].as_array().unwrap().len(), 1);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&function).unwrap(), serde_json::to_value(&app.session.embedded_clipboard).unwrap());
        assert!(app.session.embedded_clipboard.is_some());
    }

    #[test]
    fn run_reports_errors_as_toasts_and_keeps_the_session() {
        let mut app = MaterialCraftApp::headless(sample_session(), UiState::default());
        assert!(app.run("no.such.command", json!({})).is_none());
        assert!(app.toasts.iter().any(|t| t.error));
        assert!(app.run("graph.node.add", json!({"def": "levels"})).is_some());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod title_bar_tests {
    use crate::MaterialCraftApp;
    use crate::state::UiState;
    use craft_window::policy::{Backend, Decision, Desktop, Frame, Os, Runtime, TitleBarPref, WindowKind, decide};

    /// The frame Windows gets for `pref`: the system's, or the app's bar with Windows captions.
    fn decision(pref: TitleBarPref) -> Decision {
        decide(Os::Windows, Runtime::Native, Backend::X11, &Desktop::detect(Backend::X11), WindowKind::Main, pref, None)
    }

    /// The accessible labels of the window after two frames of the in-crate frame loop over an app whose runtime was
    /// installed with `frame`.
    fn labels(frame: Decision) -> Vec<String> {
        nodes(frame).into_iter().map(|(_, label, _)| label).collect()
    }

    /// Each labelled accessible node of the window as `labels` draws it: its role, label and bounds.
    fn nodes(frame: Decision) -> Vec<(egui::accesskit::Role, String, egui::Rect)> {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        let ctx = egui::Context::default();
        MaterialCraftApp::install_headless_runtime(&ctx, Some(frame.clone())).unwrap();
        app.frame = Some(frame);
        ctx.enable_accesskit();
        let mut labels = Vec::new();
        for _ in 0..2 {
            // A desktop-sized window: egui's default screen is 10000 points square, where every library tile is in
            // view and the headless app's inline jobs cook every library graph in one pass
            let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 960.0))), ..Default::default() };
            eframe::App::raw_input_hook(&mut app, &ctx, &mut raw);
            let mut output = ctx.run_ui(raw, |ui| app.draw(ui));
            output.textures_delta.clear();
            app.step(&ctx);
            labels = output
                .platform_output
                .accesskit_update
                .map(|update| {
                    update
                        .nodes
                        .iter()
                        .filter_map(|(_, node)| {
                            let bounds = node.bounds().map_or(egui::Rect::NOTHING, |b| {
                                egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32))
                            });
                            node.label().map(|label| (node.role(), label.to_string(), bounds))
                        })
                        .collect()
                })
                .unwrap_or_default();
        }
        labels
    }

    #[test]
    fn the_title_bar_shows_window_buttons_only_when_the_app_draws_the_frame() {
        let native = decision(TitleBarPref::System);
        assert_eq!(native.frame, Frame::Native);
        let shown = labels(native);
        assert!(!shown.iter().any(|label| label.starts_with("Close")), "the system draws the window buttons: {shown:?}");

        let integrated = decision(TitleBarPref::Integrated);
        assert!(matches!(integrated.frame, Frame::Integrated(_)));
        let shown = labels(integrated);
        for button in ["Minimize", "Maximize", "Close"] {
            assert!(shown.iter().any(|label| label.starts_with(button)), "the app's bar shows {button}: {shown:?}");
        }
    }

    /// Guards the title bar's look (review on #347): where the app draws the frame, the app icon sits at the bar's
    /// start before the menus and the app's name in the middle, as in the suite's other apps; the toolbar no longer
    /// repeats the name. Under the system's frame the OS shows both, so the bar shows neither.
    #[test]
    fn the_app_drawn_title_bar_starts_with_the_icon_and_centres_the_name() {
        use egui::accesskit::Role;
        let shown = nodes(decision(TitleBarPref::Integrated));
        let icon = shown.iter().find(|(role, label, _)| *role == Role::Image && label == "MaterialCraft").map(|(_, _, rect)| *rect);
        let icon = icon.unwrap_or_else(|| panic!("the bar shows the app icon: {shown:?}"));
        let file = shown.iter().find(|(_, label, _)| label == "File").map(|(_, _, rect)| *rect).expect("the File menu shows");
        assert!(icon.right() <= file.left() && icon.top() < file.bottom(), "the icon {icon:?} sits before the menus {file:?}");
        let names: Vec<_> = shown.iter().filter(|(role, label, _)| *role == Role::Label && label == "MaterialCraft").map(|(_, _, rect)| *rect).collect();
        assert_eq!(names.len(), 1, "the name shows once, in the title bar, not again in the toolbar: {shown:?}");
        assert!((names[0].center().x - 800.0).abs() < 40.0 && names[0].top() < file.bottom(), "the name {:?} is centred in the bar", names[0]);

        let native = nodes(decision(TitleBarPref::System));
        assert!(
            !native.iter().any(|(role, label, _)| matches!(role, Role::Image | Role::Label) && label == "MaterialCraft"),
            "the OS shows the icon and the name: {native:?}"
        );
    }

    #[test]
    fn the_title_bar_icon_decodes_to_the_128_px_app_icon() {
        assert_eq!(super::super::icon_image().size, [128, 128]);
    }
}

#[cfg(test)]
mod unsaved_state_tests {
    use crate::unsaved::{Guarded, guard};
    use crate::{MaterialCraftApp, state::UiState};

    fn app(modified: bool) -> MaterialCraftApp {
        let mut s = materialcraft_engine::sample_session();
        s.modified = modified;
        MaterialCraftApp::headless(s, UiState::default())
    }

    #[test]
    fn closing_all_over_unsaved_work_waits_for_an_answer() {
        let mut a = app(false);
        a.run("graph.node.add", serde_json::json!({"def": "levels"})).unwrap();
        assert!(a.session.modified, "the edit modified the package");
        let before = a.session.pkg.name.clone();
        let graphs = a.session.pkg.graphs.len();

        guard(&mut a, Guarded::Menu { id: "ui.closeAll".into() });
        assert!(a.unsaved.is_some(), "the prompt holds the close");
        assert_eq!((a.session.pkg.name.clone(), a.session.pkg.graphs.len()), (before.clone(), graphs), "nothing was replaced yet");

        a.unsaved = None;
        assert!(a.session.modified);
        assert_eq!(a.session.pkg.name, before);
    }

    #[test]
    fn closing_all_over_a_clean_package_just_happens() {
        let mut a = app(false);
        guard(&mut a, Guarded::Menu { id: "ui.closeAll".into() });

        assert!(a.unsaved.is_none());
        assert!(a.session.pkg.graphs.is_empty());
        assert!(a.session.open_packages().is_empty());
    }
}

#[cfg(test)]
mod quit_fallback_tests {
    use super::super::menu_or_quit_fallback;

    /// Guards ⌘Q's unsaved-changes check (review on #347): when AppKit refuses the menu bar, the minimal app menu
    /// whose Quit asks first is installed instead; an installed menu bar needs none, and a failed fallback is no crash.
    #[test]
    fn a_refused_menu_bar_installs_the_asking_quit() {
        let mut calls = 0;
        assert_eq!(
            menu_or_quit_fallback(None::<u8>, || -> Result<(), String> {
                calls += 1;
                Ok(())
            }),
            None
        );
        assert_eq!(calls, 1, "the fallback app menu is installed");
        assert_eq!(menu_or_quit_fallback(Some(7u8), || -> Result<(), String> { panic!("the menu bar has its own Quit") }), Some(7));
        assert_eq!(menu_or_quit_fallback(None::<u8>, || Err("AppKit refused")), None);
    }
}
