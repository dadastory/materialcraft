use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use craft_keymap::{CommandRef, Keymap, Platform, Scopes};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use serde_json::json;

use super::*;
use crate::UiState;

fn sample_app() -> MaterialCraftApp {
    MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default())
}

/// The whole window around `app`, with the runtime installed, as the eframe driver runs it (sh.A31).
fn harness_of(app: MaterialCraftApp) -> Harness<'static, MaterialCraftApp> {
    let mut harness = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app
    });
    harness.run_steps(4);
    harness
}

/// The unsaved-changes prompt as a user opens it: an edit, then Quit.
fn prompt(app: &mut MaterialCraftApp) {
    app.run("graph.node.add", json!({"def": "uniform", "at": [0, 0]}));
    crate::unsaved::guard(app, crate::unsaved::Guarded::Quit);
    assert!(app.unsaved.is_some(), "an edited package asks before quitting");
}

/// A native file dialog asked for and waiting: the host's file service holds the pick unanswered.
fn file_dialog(app: &mut MaterialCraftApp) {
    app.host = Arc::new(app.host.with_files(Arc::new(craft_host::ScriptedFiles::held())));
    crate::native_dialogs::ask(app, crate::windows::package_dialog(true, false), crate::native_dialogs::Then::OpenPackage);
}

fn press(harness: &mut Harness<'static, MaterialCraftApp>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(2);
}

/// A key held down: its press, one repeat, then its release.
fn hold(harness: &mut Harness<'static, MaterialCraftApp>, modifiers: Modifiers, key: Key) {
    for repeat in [false, true] {
        harness.event(Event::Key { key, physical_key: None, pressed: true, repeat, modifiers });
        harness.step();
    }
    harness.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    harness.run_steps(2);
}

fn nodes(harness: &Harness<'static, MaterialCraftApp>) -> usize {
    harness.state().session.graph().unwrap().nodes.len()
}

/// Whether the command board holds `id` (no parameters) as enabled this frame.
fn board_enabled(harness: &Harness<'static, MaterialCraftApp>, id: &str) -> bool {
    harness.state().command_states.get(&CommandRef::new(id)).is_some_and(|state| state.is_enabled())
}

/// The menu row whose name starts with `label`; the name may go on with the row's shortcut text.
fn row<'h>(harness: &'h Harness<'static, MaterialCraftApp>, label: &'h str) -> Node<'h> {
    harness
        .query_all_by_label_contains(label)
        .find(|node| node.accesskit_node().label().is_some_and(|name| name.starts_with(label)))
        .unwrap_or_else(|| panic!("no row named {label}"))
}

fn open_file_menu(harness: &mut Harness<'static, MaterialCraftApp>) {
    harness.get_by_label("File").click();
    harness.run_steps(3);
}

#[test]
fn menu_command_ids_are_unique() {
    let mut seen = BTreeSet::new();
    for i in CATALOG.iter().filter(|i| i.label != "-") {
        assert!(seen.insert(i.id), "duplicate menu id {}", i.id);
    }
}

#[test]
fn every_shortcut_is_a_chord_and_the_catalog_wins_a_shared_chord() {
    let library = materialcraft_engine::NodeLibrary::default();
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let catalog = crate::commands::catalog(platform, &library.entries(&library.packages), 0);
        let map = Keymap::new(catalog.defs().to_vec(), Scopes::new(), platform);
        let mut owners = BTreeMap::new();
        for (id, text) in shortcut_table() {
            let chord = parse_shortcut(text).unwrap_or_else(|| panic!("{id}: {text}"));
            owners.entry(chord.effective(platform)).or_insert((id, chord));
        }
        for (id, chord) in owners.into_values() {
            assert_eq!(map.holder(&chord), Some(CommandRef::new(id)), "{chord} on {platform:?}");
        }
    }
}

/// Shortcut dispatch through the runtime: the app's own gating of each chord.
#[test]
fn cleared_shortcuts_do_not_fall_back_to_framework_defaults() {
    let mut harness = harness_of(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()));
    let map = craft_ui::runtime::commands::keymap(&harness.ctx).unwrap();
    for old in ["Ctrl+Shift+Z", "Ctrl+X", "Ctrl+Q"] {
        assert_eq!(map.holder(&parse_shortcut(old).unwrap()), None, "{old} should be free");
    }

    for id in ["edit.selectAll", "edit.copy", "edit.paste"] {
        harness.state_mut().ui.shortcut_overrides.insert(id, Vec::new());
    }
    harness.state_mut().apply_prefs();
    harness.run_steps(3);

    let map = craft_ui::runtime::commands::keymap(&harness.ctx).unwrap();
    for key in ["Ctrl+A", "Ctrl+C", "Ctrl+V"] {
        assert_eq!(map.holder(&parse_shortcut(key).unwrap()), None, "cleared {key} should stay free");
    }
}

#[test]
fn command_e_follows_a_selected_linked_graph_by_default() {
    let mut app = sample_app();
    let (document, graph) = (app.session.document_id, app.session.graph().unwrap().sbs_path());
    app.run("file.new", json!({"template": "empty", "name": "Second"})).unwrap();
    assert_ne!(app.session.graph().unwrap().sbs_path(), graph);
    let instance = app.run("graph.instance.add", json!({"document": document, "graph": graph})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [instance]})).unwrap();
    let mut harness = harness_of(app);
    press(&mut harness, Modifiers::COMMAND, Key::E);
    assert_eq!(harness.state().session.document_id, document, "the shortcut follows the source package");
    assert_eq!(harness.state().session.graph().unwrap().sbs_path(), graph);
}

#[test]
fn a_shortcut_needs_exactly_its_modifiers() {
    // Holding Undo should undo both edits.
    let mut harness = harness_of(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()));
    let before = nodes(&harness);
    for at in [0, 200] {
        harness.state_mut().run("graph.node.add", json!({"def": "uniform", "at": [at, 0]}));
    }
    harness.run_steps(2);
    hold(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(nodes(&harness), before, "a held key runs the shortcut again");

    let mut ui = UiState::default();
    ui.shortcut_overrides.insert("node.add.node:blur", vec!["B".into()]);
    let app = MaterialCraftApp::headless(materialcraft_engine::new_session(), ui);
    let mut harness = harness_of(app);
    let canvas = harness.state().graph.view;
    let at = canvas.left_top() + egui::vec2(24.0, canvas.height() * 0.5);
    harness.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.step();
    }
    let before = nodes(&harness);
    hold(&mut harness, Modifiers::NONE, Key::B);
    assert_eq!(nodes(&harness), before + 1, "B adds its node once, and its repeat adds no second one");
    press(&mut harness, Modifiers::ALT, Key::B);
    assert_eq!(nodes(&harness), before + 1, "Alt+B is not the B entry's chord");

    // A focused text field keeps the plain key
    harness.get_by_label("Node label").click();
    harness.run_steps(2);
    press(&mut harness, Modifiers::NONE, Key::B);
    assert_eq!(nodes(&harness), before + 1, "B types into the focused field");

    // With the linked-graph shortcut disabled the menu still opens the source
    let mut app = sample_app();
    app.ui.prefs.edit_linked_graphs = false;
    let (document, graph) = (app.session.document_id, app.session.graph().unwrap().sbs_path());
    app.run("file.new", json!({"template": "empty", "name": "Second"})).unwrap();
    let instance = app.run("graph.instance.add", json!({"document": document, "graph": graph})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.select", json!({"ids": [instance]})).unwrap();
    let mut harness = harness_of(app);
    let active = harness.state().session.graph;
    press(&mut harness, Modifiers::COMMAND, Key::E);
    assert_eq!(harness.state().session.graph, active, "Ctrl+E does not follow a linked instance");
    let ctx = harness.ctx.clone();
    invoke(harness.state_mut(), &ctx, "graph.node.edit");
    assert_ne!(harness.state().session.graph, active, "Edit node graph from the menu opens the instanced graph");

    // Escape cancels a cook only while one runs. Use an empty graph; this verifies
    // command availability, not the cost of cooking the sample material.
    let mut harness = harness_of(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()));
    // The board is filled in during the pass, before a cook that ends in it reports idle: wait for a pass that starts idle.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let idle = loop {
        let was_idle = !harness.state().cooker.busy();
        harness.step();
        if was_idle && !harness.state().cooker.busy() {
            break true;
        }
        if std::time::Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert!(idle, "the opening cook ends");
    assert!(!board_enabled(&harness, "ui.cook.cancel"), "with no cook, Escape is left to the focused component");
    // A small cook ends within the frame that starts it, so a worker channel with no worker keeps one running. A
    // capture's `hold` alone is not a cook to cancel.
    let _worker = harness.state_mut().cooker.hold_worker();
    harness.run_steps(2);
    assert!(board_enabled(&harness, "ui.cook.cancel"), "Escape cancels the running cook");
}

/// Blocked commands: a blocker and a command give runs or waits, by key and through `invoke`.
#[test]
fn delete_waits_behind_the_unsaved_prompt() {
    // The unsaved prompt: Delete, wire Delete and Export wait
    let mut app = sample_app();
    // The prompt's edit selects the node it adds, so the selections are made after it; the first frame's fit to the
    // graph drops a wire selection, so the wire is selected once the window is up
    prompt(&mut app);
    app.run("edit.selectAll", json!({}));
    let wire = app.session.graph().unwrap().connections.first().map(|wire| (wire.to, wire.to_port.clone())).unwrap();
    let mut harness = harness_of(app);
    harness.state_mut().graph.selected_wires = craft_behavior::Selection::single(crate::graph::wire_id(&wire));
    harness.run_steps(2);
    let (count, wires) = (nodes(&harness), harness.state().session.graph().unwrap().connections.len());
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert_eq!(nodes(&harness), count, "Delete does not edit the package behind the prompt");
    assert_eq!(harness.state().session.graph().unwrap().connections.len(), wires, "nor does it delete the selected wire");
    press(&mut harness, Modifiers::COMMAND, Key::B);
    assert!(!harness.state().ui.windows.export, "Export waits");
    let ctx = harness.ctx.clone();
    invoke(harness.state_mut(), &ctx, "ui.export");
    assert!(!harness.state().ui.windows.export, "invoke waits too");

    harness.state_mut().unsaved = None;
    harness.run_steps(2);
    // A selected wire takes Delete before the nodes do
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert!(harness.state().session.graph().unwrap().connections.len() < wires, "Delete works once the prompt is answered");
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert!(nodes(&harness) < count, "and then deletes the selected nodes");
    invoke(harness.state_mut(), &ctx, "ui.export");
    assert!(harness.state().ui.windows.export);

    // A file dialog: the commands that show one run, the rest wait
    let mut app = sample_app();
    file_dialog(&mut app);
    let mut harness = harness_of(app);
    assert!(board_enabled(&harness, "file.open"), "Ctrl+O brings the open dialog forward");
    assert!(!board_enabled(&harness, "ui.newGraph"));
    press(&mut harness, Modifiers::COMMAND, Key::N);
    assert!(!harness.state().ui.windows.new_graph, "Ctrl+N waits");
    let ctx = harness.ctx.clone();
    invoke(harness.state_mut(), &ctx, "ui.export");
    assert!(!harness.state().ui.windows.export, "ui.export waits");
    invoke(harness.state_mut(), &ctx, "file.open");
    assert!(crate::native_dialogs::pending(harness.state()), "file.open runs and the dialog stays the one asked for");
}

#[test]
fn backspace_reconnects_the_selected_filters_input_and_output() {
    use materialcraft_engine::core::NodeId;
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let mut add = |name, source: Option<u64>| {
        let mut params = json!({"def": name});
        if let Some(source) = source {
            params["connectFrom"] = json!({"node": source});
        }
        app.run("graph.node.add", params).unwrap()["id"].as_u64().unwrap()
    };
    let source = add("uniform", None);
    let filter = add("blur", Some(source));
    let output = add("output", Some(filter));
    let mut harness = harness_of(app);
    harness.state_mut().run("graph.select", json!({"ids":[filter]})).unwrap();
    harness.run_steps(2);
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    let graph = harness.state().session.graph().unwrap();
    assert!(graph.node(NodeId(filter)).is_err());
    assert_eq!(graph.input_of(NodeId(output), "input").map(|wire| wire.from), Some(NodeId(source)));
}

/// Whether the menu bar holds File ▸ Recent packages as a submenu that opens.
fn recent_enabled(harness: &Harness<'static, MaterialCraftApp>) -> bool {
    harness
        .state()
        .menu
        .menus
        .iter()
        .flat_map(|menu| &menu.children)
        .any(|node| matches!(node, craft_menu::Node::Submenu { english: Some(english), enabled: true, .. } if english == "Recent packages"))
}

#[test]
fn menu_bar_items_gray_out_behind_a_prompt() {
    let mut app = sample_app();
    app.ui.recent.push("recent.sbs".into());
    let mut harness = harness_of(app);
    assert!(board_enabled(&harness, "ui.closeAll"));
    assert!(recent_enabled(&harness));

    prompt(harness.state_mut());
    harness.run_steps(3);
    assert!(!board_enabled(&harness, "ui.closeAll"), "Close all is off behind the prompt");
    assert!(!recent_enabled(&harness), "Recent packages is off behind the prompt");
}

#[test]
fn open_stays_enabled_behind_a_file_dialog() {
    let mut app = sample_app();
    file_dialog(&mut app);
    let mut harness = harness_of(app);
    open_file_menu(&mut harness);
    assert!(!row(&harness, "Open...").accesskit_node().is_disabled());
    assert!(row(&harness, "Close all").accesskit_node().is_disabled());
}

#[test]
fn clipboard_events_with_nothing_to_copy_or_paste_stay_with_egui() {
    let mut app = sample_app();
    app.run("edit.selectNone", json!({}));
    app.session.clipboard = None;
    let mut harness = harness_of(app);
    let count = nodes(&harness);
    for id in ["edit.copy", "edit.cut", "edit.paste"] {
        assert!(!board_enabled(&harness, id), "{id} runs nothing, so it is off and its chord stays with egui");
    }

    for event in [Event::Copy, Event::Cut, Event::Paste("text from another app".into())] {
        harness.event(event);
        harness.step();
        assert!(harness.state().toasts.is_empty(), "no error toast for a chord that runs nothing");
    }
    harness.step();
    assert!(harness.state().session.clipboard.is_none());
    assert_eq!(nodes(&harness), count, "no command ran");
}

#[test]
fn a_web_copy_press_runs_edit_copy() {
    // `install_runtime` picks the clipboard setting of `InstallSpec` by build target, so a native test sends the web's
    // press and its Copy event through the native install; the runtime's one-fire rule has its own trial.
    let mut app = sample_app();
    app.run("edit.selectAll", json!({}));
    let mut harness = harness_of(app);
    harness.input_mut().events.extend([
        Event::ModifiersChanged(Modifiers::COMMAND),
        Event::Key { key: Key::C, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND },
        Event::Copy,
    ]);
    // The runtime hands the frame's fires to the app at the next frame's start
    harness.run_steps(2);
    let offers = harness.output().platform_output.commands.iter().filter(|command| matches!(command, egui::OutputCommand::CopyText(_))).count();
    assert!(harness.state().session.clipboard.is_some(), "the press runs edit.copy");
    assert_eq!(offers, 1, "the press and its Copy event copy once");
}

/// A hidden Explorer must not delete its selection.
#[test]
fn review_hidden_explorer_ignores_delete() {
    let mut app = sample_app();
    let graphs = app.session.pkg.graphs.len();
    app.ui.explorer.selected = Some(crate::explorer::ExplorerTarget::Graph { document: app.session.document_id, index: 0 });
    app.ui.dock.close(crate::docking::Panel::Explorer);
    let mut harness = harness_of(app);

    press(&mut harness, Modifiers::NONE, Key::Delete);

    assert_eq!(harness.state().session.pkg.graphs.len(), graphs);
}

/// Guards the Help menu's and Home's links (review on #347): each link row asks the platform to open its page.
#[test]
fn every_help_link_row_asks_to_open_its_page() {
    let mut harness = harness_of(sample_app());
    for (id, url) in crate::help_links::HELP_LINKS {
        assert!(board_enabled(&harness, id), "{id} is enabled");
        let ctx = harness.ctx.clone();
        invoke(harness.state_mut(), &ctx, id);
        harness.step();
        let opened: Vec<_> = harness
            .output()
            .platform_output
            .commands
            .iter()
            .filter_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(opened, vec![url.to_string()], "{id}");
    }
}

#[test]
fn graph_alignment_keys_move_only_the_selection_and_undo_as_one_edit() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let mut ids = Vec::new();
    for at in [[13, 25], [247, 221], [490, 379]] {
        ids.push(app.run("graph.node.add", json!({"def": "uniform", "at": at})).unwrap()["id"].as_u64().unwrap());
    }
    app.run("graph.select", json!({"ids": &ids[..2]})).unwrap();
    let mut harness = harness_of(app);
    let positions = |h: &Harness<'_, MaterialCraftApp>| h.state().session.graph().unwrap().nodes.iter().map(|node| node.pos).collect::<Vec<_>>();
    let before = positions(&harness);

    press(&mut harness, Modifiers::NONE, Key::H);
    let horizontal = positions(&harness);
    assert_eq!(horizontal[0][1], horizontal[1][1]);
    assert_eq!(horizontal[0][0], before[0][0]);
    assert_eq!(horizontal[2], before[2]);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(positions(&harness), before);

    press(&mut harness, Modifiers::NONE, Key::S);
    let snapped = positions(&harness);
    let grid = harness.state().session.grid_size;
    for i in 0..2 {
        assert_eq!(snapped[i], materialcraft_engine::graph_grid::snap_position(before[i], Some(grid)));
    }
    assert_eq!(snapped[2], before[2]);
}

#[test]
fn maximizing_the_panel_under_the_pointer_preserves_the_layout() {
    let mut harness = harness_of(sample_app());
    let before = harness.state().graph.view;
    let saved = serde_json::to_value(&harness.state().ui.dock).unwrap();
    harness.event(Event::PointerMoved(before.center()));
    harness.run_steps(2);

    hold(&mut harness, Modifiers::SHIFT, Key::Space);
    harness.run_steps(2);

    assert!(harness.state().graph.view.height() > before.height());
    assert_eq!(serde_json::to_value(&harness.state().ui.dock).unwrap(), saved);
    press(&mut harness, Modifiers::SHIFT, Key::Space);
    harness.run_steps(2);
    assert_eq!(harness.state().graph.view, before);
}

#[test]
fn graph_find_takes_text_focus_and_selects_existing_nodes() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = app.run("graph.node.add", json!({"def": "uniform"})).unwrap()["id"].as_u64().unwrap();
    app.run("graph.node.rename", json!({"id": id, "label": "Violet"})).unwrap();
    app.run("graph.node.add", json!({"def": "blur"})).unwrap();
    let mut harness = harness_of(app);
    let before = nodes(&harness);

    press(&mut harness, Modifiers::COMMAND, Key::F);
    assert!(harness.get_by_label("Find nodes").accesskit_node().is_focused());
    harness.event(Event::Text("violet".into()));
    harness.run_steps(2);
    press(&mut harness, Modifiers::NONE, Key::Enter);

    assert_eq!(harness.state().session.selection, [materialcraft_engine::core::NodeId(id)]);
    assert_eq!(nodes(&harness), before);
}

#[test]
fn modified_right_drags_zoom_and_pan_without_opening_the_menu() {
    let mut harness = harness_of(sample_app());
    let at = harness.state().graph.view.center();
    let drag = |harness: &mut Harness<'static, MaterialCraftApp>, modifiers| {
        harness.event(Event::PointerMoved(at));
        harness.run_steps(2);
        let to = at - egui::vec2(30.0, 45.0);
        harness.event(Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers });
        harness.step();
        for step in 1..=6 {
            harness.event(Event::PointerMoved(at.lerp(to, step as f32 / 6.0)));
            harness.step();
        }
        harness.event(Event::PointerButton { pos: to, button: egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
        harness.run_steps(3);
    };
    let before = harness.state().ui.graph_camera;
    drag(&mut harness, Modifiers::ALT);
    let zoomed = harness.state().ui.graph_camera;
    assert!(zoomed.zoom > before.zoom);
    drag(&mut harness, Modifiers::COMMAND);
    let panned = harness.state().ui.graph_camera;
    assert_ne!(zoomed.pan, panned.pan);
    assert_eq!(zoomed.zoom, panned.zoom);

    // The gesture follows its saved modifier, including a combination previously used by Zoom
    let prefs = &mut harness.state_mut().ui.prefs;
    use crate::gesture::{Button, Pointer};
    let right = Pointer { mods: craft_keymap::Mods::ALT, ..Pointer::plain(Button::Right) };
    let left = Pointer { mods: craft_keymap::Mods::SHIFT, ..Pointer::plain(Button::Left) };
    prefs.pointer_shortcuts.insert("ui.newGraph".into(), vec![left, right]);
    prefs.pointer_shortcuts.insert("ui.explorer.openRow".into(), vec![right]);
    crate::gesture::Gesture::Pan.assign(prefs, Platform::current(), 0, Some(right));
    assert_eq!(prefs.pointer_shortcuts["ui.newGraph"], [left]);
    assert_eq!(prefs.pointer_shortcuts["ui.explorer.openRow"], [right]);
    drag(&mut harness, Modifiers::ALT);
    let rebound = harness.state().ui.graph_camera;
    assert_ne!(rebound.pan, panned.pan);
    assert_eq!(rebound.zoom, panned.zoom);

    let prefs = &mut harness.state_mut().ui.prefs;
    prefs.pointer_shortcuts.insert("ui.newFunctionGraph".into(), vec![right]);
    crate::gesture::Gesture::Zoom.reset(prefs, Platform::current());
    assert!(!prefs.pointer_shortcuts.contains_key("ui.newFunctionGraph"));
    drag(&mut harness, Modifiers::ALT);
    assert!(harness.state().ui.graph_camera.zoom > rebound.zoom, "reset restores zoom and releases Pan's conflicting alternative");
}

#[test]
fn a_saved_node_key_precedes_alignment_with_two_nodes_selected() {
    let mut ui = UiState::default();
    ui.shortcut_overrides.insert("node.add.node:blur", vec!["H".into()]);
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), ui);
    let ids: Vec<_> =
        [[0, 0], [250, 150]].into_iter().map(|at| app.run("graph.node.add", json!({"def": "uniform", "at": at})).unwrap()["id"].as_u64().unwrap()).collect();
    let mut harness = harness_of(app);
    let pos = harness.state().graph.view.left_bottom() + egui::vec2(28.0, -28.0);
    harness.hover_at(pos);
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.step();
    }
    harness.state_mut().run("graph.select", json!({"ids": ids})).unwrap();
    harness.run_steps(2);
    assert_eq!(harness.state().session.selection.len(), 2);
    press(&mut harness, Modifiers::NONE, Key::H);
    assert_eq!(harness.state().session.graph().unwrap().nodes.last().unwrap().def, "blur");
}

#[test]
fn graph_toggle_uses_the_configured_chord_for_the_whole_click() {
    use crate::gesture::{Button, Gesture, Pointer};

    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = app.run("graph.node.add", json!({"def": "uniform", "at": [0, 0]})).unwrap()["id"].as_u64().unwrap();
    Gesture::Toggle.assign(&mut app.ui.prefs, Platform::current(), 0, Some(Pointer { mods: craft_keymap::Mods::SHIFT, ..Pointer::plain(Button::Left) }));
    let mut h = harness_of(app);
    let pos = h.state().graph.rects.iter().find(|(key, _)| key.0 == id).unwrap().1.center();
    h.hover_at(pos);
    let click = |h: &mut Harness<'static, MaterialCraftApp>, modifiers| {
        h.event(Event::ModifiersChanged(modifiers));
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers });
            h.run_steps(2);
        }
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(2);
    };
    click(&mut h, Modifiers::NONE);
    assert_eq!(h.state().session.selection.len(), 1);
    click(&mut h, Modifiers::COMMAND);
    assert_eq!(h.state().session.selection.len(), 1, "the old binding no longer toggles");
    click(&mut h, Modifiers::SHIFT);
    assert!(h.state().session.selection.is_empty());
}

#[test]
fn a_function_dot_uses_the_press_position_and_stays_selected() {
    use crate::gesture::{Button, Pointer};

    let mut ui = UiState::default();
    ui.prefs.pointer_shortcuts.insert("node.function.node:dot".into(), vec![Pointer::plain(Button::Middle)]);
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), ui);
    app.run("file.new", json!({"kind":"function"})).unwrap();
    let mut h = harness_of(app);
    let pos = crate::annotation::camera(h.state()).rect.center();
    h.hover_at(egui::pos2(20.0, 20.0));
    h.run_steps(2);
    let count = h.state().session.graph().unwrap().function.as_ref().unwrap().nodes.len();
    h.input_mut().events.push(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    let app = h.state();
    let graph = app.session.graph().unwrap().function.as_ref().unwrap();
    assert_eq!(graph.nodes.len(), count + 1);
    let added = graph.nodes.last().unwrap().id;
    assert_eq!(app.function_editor.as_ref().unwrap().selection, [added]);
    assert_eq!(app.session.selection, [materialcraft_engine::core::NodeId(u64::from(added))]);
}

#[test]
fn the_same_node_key_follows_the_focused_graph() {
    use materialcraft_engine::core::NodeId;
    for kind in ["material", "function", "pixel_processor", "value_processor", "fx_map"] {
        let mut ui = UiState::default();
        for id in ["node.add.node:blur", "node.function.function:add", "node.pattern.pattern:markov2"] {
            ui.shortcut_overrides.insert(id, vec!["B".into()]);
        }
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), ui);
        if kind == "function" {
            app.run("file.new", json!({"kind":"function"})).unwrap();
            app.function_editor = Some(crate::function::FunctionEditor::standalone(app.session.graph));
        } else if kind != "material" {
            let owner = NodeId(app.run("graph.node.add", json!({"def": kind})).unwrap()["id"].as_u64().unwrap());
            if kind == "fx_map" {
                app.pattern_editor = Some(crate::pattern::PatternEditor::new(app.session.graph, owner));
            } else {
                app.function_editor =
                    Some(crate::function::FunctionEditor::new(app.session.graph, owner, crate::function::FunctionTarget::Parameter("function".into())));
            }
        }
        let mut harness = harness_of(app);
        let counts = |app: &MaterialCraftApp| {
            [
                app.session.graph().unwrap().nodes.len(),
                app.function_editor.as_ref().and_then(|editor| editor.current(app)).map_or(0, |graph| graph.nodes.len()),
                app.pattern_editor.as_ref().and_then(|editor| editor.current(app)).map_or(0, |graph| graph.nodes.len()),
            ]
        };
        let mut expected = counts(harness.state());
        expected[match kind {
            "material" => 0,
            "fx_map" => 2,
            _ => 1,
        }] += 1;
        let pos = crate::annotation::camera(harness.state()).rect.left_bottom() + egui::vec2(28.0, -28.0);
        harness.hover_at(pos);
        for pressed in [true, false] {
            harness.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            harness.step();
        }
        hold(&mut harness, Modifiers::NONE, Key::B);

        assert_eq!(counts(harness.state()), expected, "one node in {kind} only");
    }
}
