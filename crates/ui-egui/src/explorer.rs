//! The package tree, its graphs, inputs, outputs and resources

use craft_behavior::IconId;
use craft_ui::{
    bars::{Bar, BarKind},
    buttons::{IconButton, PopupMark},
    contract::{PopupKind, Props as _, Show as _, ShowContainer as _, Trigger},
    layout_components::Stack,
    menu::{Menu, MenuItem},
    primitives::IconSpec,
};
use egui::Ui;

mod actions;
mod context_menu;
mod explorer_state;
mod explorer_target;
mod explorer_tree;
mod read_only_package;
pub(crate) use actions::is_package_file;
pub(crate) use context_menu::target as row_target;
pub use explorer_state::ExplorerState;
pub use explorer_target::ExplorerTarget;
pub(crate) use explorer_tree::package_row_name;
use serde_json::json;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// True when the package `document` is one of MaterialCraft's bundled library packages, which cannot be saved over.
pub(crate) fn bundled(app: &MaterialCraftApp, ctx: &egui::Context, document: u64) -> bool {
    if document == app.session.document_id {
        return app.session.has_package() && app.session.path.as_deref().is_some_and(|path| read_only_package::ReadOnlyPackage::for_path(ctx, path));
    }

    app.session
        .open_packages()
        .into_iter()
        .any(|(id, _, path, _)| id == document && path.is_some_and(|path| read_only_package::ReadOnlyPackage::for_path(ctx, path)))
}

fn requires_writable_package(command: &str) -> bool {
    matches!(command, "file.save" | "file.importBitmap" | "file.importVector")
}

/// Shared availability for Explorer commands added to both the menu and its automation path.
pub(crate) fn unavailable_reason(app: &MaterialCraftApp, ctx: &egui::Context, target: &ExplorerTarget, command: &str) -> Option<&'static str> {
    if requires_writable_package(command) && bundled(app, ctx, target.document()) {
        return Some(read_only_package::READ_ONLY_HINT);
    }

    if command == crate::menus::EXPLORER_EXPORT_MATERIALX {
        let has_material_graph = match target {
            ExplorerTarget::Graph { document, index } => {
                app.session.package(*document).ok().and_then(|package| package.graphs.get(*index)).is_some_and(|graph| graph.function.is_none())
            }
            _ => false,
        };

        if !has_material_graph {
            return Some("MaterialX export requires a material graph");
        }
    }

    None
}

/// Inspects the graph in the Properties panel.
fn inspect_graph(app: &mut MaterialCraftApp, target: materialcraft_engine::GraphTarget) {
    app.inspected_graph = Some(target);
    app.inspected_folder = None;
    app.ui.dock.reveal(crate::docking::Panel::Properties);
}

/// Inspects the folder in the Properties panel.
fn inspect_folder(app: &mut MaterialCraftApp, target: (u64, String)) {
    app.inspected_folder = Some(target);
    app.inspected_graph = None;
    app.ui.dock.reveal(crate::docking::Panel::Properties);
}

/// Selects the row as a click does.
pub(crate) fn select(app: &mut MaterialCraftApp, target: ExplorerTarget) {
    match &target {
        ExplorerTarget::Graph { document, index } => inspect_graph(app, materialcraft_engine::GraphTarget { document: *document, graph: *index }),
        ExplorerTarget::Folder { document, path } => inspect_folder(app, (*document, path.clone())),
        _ => {}
    }
    app.ui.explorer.selected = Some(target);
}

/// True when the target is in the open package.
pub(crate) fn exists(app: &MaterialCraftApp, target: &ExplorerTarget) -> bool {
    app.session.package(target.document()).is_ok_and(|package| match target {
        ExplorerTarget::Folder { path, .. } => package.folder_paths().contains(path),
        _ => target.name(package).is_some(),
    })
}

/// Runs a row-menu command on the target, refusing one the row does not offer. It refuses
/// `graph.rename` and `folder.rename` with a message that points to `ui.explorer.rename`.
pub(crate) fn invoke(app: &mut MaterialCraftApp, ctx: &egui::Context, target: ExplorerTarget, command: &str) -> Result<(), String> {
    if matches!(command, "graph.rename" | "folder.rename") {
        return Err("rename is typed in place: use ui.explorer.rename".to_string());
    }

    if !context_menu::offers(&target, command) {
        return Err(format!("the row does not offer {command}"));
    }

    if let Some(reason) = unavailable_reason(app, ctx, &target, command) {
        return Err(reason.to_string());
    }

    actions::invoke(app, target, command);
    Ok(())
}

/// The path of the graph a Graph row shows, which the row menu's commands carry.
pub(crate) fn graph_path(app: &MaterialCraftApp, target: &ExplorerTarget) -> Option<String> {
    let ExplorerTarget::Graph { document, index } = target else { return None };
    app.session.package(*document).ok()?.graphs.get(*index).map(materialcraft_engine::core::Graph::sbs_path)
}

/// The commands of `target`'s row menu, for the command states.
pub(crate) fn row_commands(app: &MaterialCraftApp, target: &ExplorerTarget) -> Vec<craft_keymap::CommandRef> {
    context_menu::commands(target, graph_path(app, target).as_deref())
}

/// `target` where its graph is now, found by the graph `path` the row's command carried: `None` once no graph has it.
fn current(app: &MaterialCraftApp, target: ExplorerTarget, path: Option<&str>) -> Option<ExplorerTarget> {
    let (ExplorerTarget::Graph { document, .. }, Some(path)) = (&target, path) else { return Some(target) };
    let index = app.session.package(*document).ok()?.graphs.iter().position(|graph| graph.sbs_path() == path)?;
    Some(ExplorerTarget::Graph { document: *document, index })
}

/// Runs the Explorer row command `command` its menu fired with `params` on `target`: Rename opens the row's in-place
/// editor, every other row runs through [`invoke`]. A graph row's command acts on the graph whose path it carries, and
/// on none once that graph is gone.
pub(crate) fn fired(app: &mut MaterialCraftApp, ctx: &egui::Context, target: ExplorerTarget, command: &str, params: &serde_json::Value) {
    let Some(target) = current(app, target, context_menu::graph_path(params)) else {
        log::warn!("the graph the row menu named is gone: {command} not run");
        return;
    };

    if matches!(command, "graph.rename" | "folder.rename") && context_menu::offers(&target, command) {
        craft_ui::contract::request_rename(ctx, explorer_tree::list_id(), &target);
        return;
    }

    if let Err(error) = invoke(app, ctx, target, command) {
        log::warn!("{error}");
    }
}

/// A button of a bar whose function MaterialCraft does not have yet: shown as the reference lays it out, never enabled,
/// and its tooltip says so.
fn unavailable(ui: &mut Ui, icon: &'static str, name: &'static str, menu: bool) {
    let name = tr(name);
    let tip = format!("{name}\n{}", tr("Not available yet"));
    let button = IconButton::new(IconSpec::svg(IconId::new(icon))).label(name).tooltip(tip).enabled(false);

    if menu {
        button.popup(PopupKind::Menu).popup_mark(PopupMark::Menu).show(ui)
    } else {
        button.show(ui)
    };
}

/// Only an inactive selection needs a package target to activate before saving.
pub(crate) fn inactive_package_save(app: &MaterialCraftApp) -> Option<(u64, craft_keymap::CommandRef)> {
    let document = app.ui.explorer.selected.as_ref()?.document();
    if document == app.session.document_id || app.session.package(document).is_err() {
        return None;
    }

    Some((document, context_menu::package_save(document)?))
}

/// The shared List lends Enter, F2 and Delete to a hovered tree. Give replacements the
/// same reach, even when opening a graph has moved keyboard focus back to the canvas.
pub(crate) fn route_row_keys(app: &mut MaterialCraftApp, ctx: &egui::Context, raw: &mut egui::RawInput) {
    use craft_ui::runtime::focus;

    const ROWS: [&str; 3] = ["ui.explorer.openRow", "ui.explorer.renameRow", "ui.explorer.removeRow"];
    if app.ui.explorer.selected.is_none()
        || !raw.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
        || !ROWS.iter().any(|id| app.ui.shortcut_overrides.get(id).is_some())
        || !app.ui.dock.is_open(crate::docking::Panel::Explorer)
    {
        return;
    }

    let stop = focus::focused_rec(ctx).map(|rec| rec.stop);
    if stop.as_ref().is_some_and(|stop| stop.text)
        || (app.ui.dock.hovered != Some(crate::docking::Panel::Explorer) && !stop.is_some_and(|stop| stop.id == explorer_tree::list_id()))
        || focus::keyboard_in_menu(ctx)
        || crate::shell::modality::Modality::capture(app, ctx).is_blocked()
    {
        return;
    }

    let platform = craft_ui::runtime::windows::os_of(ctx);

    // Scoped bindings handle keys after a click on the newly selected row
    let mut after_press = false;
    raw.events.retain(|event| {
        after_press |= matches!(event, egui::Event::PointerButton { pressed: true, .. });
        if after_press {
            return true;
        }

        let egui::Event::Key { key, modifiers, pressed: true, repeat, .. } = event else { return true };
        for id in ROWS {
            let Some(keys) = app.ui.shortcut_overrides.get(id) else { continue };
            if row_shortcut(app, id).is_some()
                && keys
                    .iter()
                    .filter_map(|key| craft_keymap::Binding::parse(key).ok())
                    .any(|binding| craft_keymap::egui::matches(&binding.trigger.chord, *key, modifiers, platform))
            {
                if !repeat {
                    crate::commands::run(app, ctx, &craft_keymap::CommandRef::new(id));
                }
                return false;
            }
        }
        true
    });
}

/// A row shortcut always needs an explicit selection. A highlighted open graph alone is insufficient.
pub(crate) fn row_shortcut(app: &MaterialCraftApp, id: &str) -> Option<(ExplorerTarget, &'static str)> {
    let target = app.ui.explorer.selected.as_ref()?;
    let action = match (id, target) {
        ("ui.explorer.openRow", ExplorerTarget::Graph { .. }) => "graph.open",
        ("ui.explorer.renameRow", ExplorerTarget::Graph { .. }) => "graph.rename",
        ("ui.explorer.renameRow", ExplorerTarget::Folder { .. }) if !target.is_resources_root() => "folder.rename",
        ("ui.explorer.removeRow", ExplorerTarget::Graph { .. }) => "graph.delete",
        ("ui.explorer.removeRow", ExplorerTarget::Folder { .. }) if !target.is_resources_root() => "folder.remove",
        _ => return None,
    };
    Some((target.clone(), action))
}

pub(crate) fn package_shortcut(id: &str) -> Option<&'static str> {
    match id {
        "ui.explorer.close" => Some("package.close"),
        "ui.explorer.reload" => Some("file.reload"),
        _ => None,
    }
}

/// Target the highlighted row's package, including an inactive one. Close and reload keep the unsaved guard.
pub(crate) fn run_package_shortcut(app: &mut MaterialCraftApp, action: &str) {
    let document = app.ui.explorer.selected.as_ref().map_or(app.session.document_id, ExplorerTarget::document);
    if app.session.package(document).is_err() {
        return;
    }

    if action == "file.reload" && !app.session.open_packages().iter().any(|(id, _, path, _)| *id == document && path.is_some()) {
        app.toast(tr("Save the package before reloading it"), true);
        return;
    }

    actions::invoke(app, ExplorerTarget::Package { document }, action);
}

/// The toolbar under the header, left to right: Save, the Export menu, Republish and Remove unused nodes. Save and the
/// export rows fire the registered commands the menus run.
fn toolbar(app: &MaterialCraftApp, ui: &mut Ui) {
    let has_package = app.session.has_package();

    Bar::new(tr("Explorer tools"), BarKind::Tool).compact().show(ui, |ui, _| {
        let (document, save) = inactive_package_save(app).unwrap_or_else(|| (app.session.document_id, craft_keymap::CommandRef::new("file.save")));
        let saveable = has_package && !bundled(app, ui.ctx(), document);

        IconButton::command(IconSpec::svg(IconId::new("save")), save).tooltip(tr("Save selected element")).enabled(saveable).show(ui);
        export_menu(ui, has_package);
        unavailable(ui, "refresh", "Republish .sbsar file", false);
        unavailable(ui, "brush_cleaning", "Remove unused nodes", true);
    });
}

/// The strip under the tree: Dependencies and Information.
fn strip(ui: &mut Ui) {
    Bar::new(tr("Explorer information"), BarKind::Options).compact().show(ui, |ui, _| {
        unavailable(ui, "network", "Dependencies", false);
        unavailable(ui, "info", "Information", false);
    });
}

/// The Export button and its menu of the ways to export the open package's material.
fn export_menu(ui: &mut Ui, has_package: bool) {
    let name = tr("Export menu");
    let opener = IconButton::new(IconSpec::svg(IconId::new("export")))
        .label(name)
        .tooltip(name)
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .enabled(has_package)
        .show(ui);

    // Measurement must preserve the open menu and its shortcuts
    if !craft_ui::runtime::measure::effect(ui.ctx(), "Explorer export menu") {
        return;
    }

    Menu::new(name).opened_by(&opener.response, Trigger::Press).show(ui, |ui, _| {
        for command in EXPORT_COMMANDS {
            MenuItem::command(command).show(ui);
        }
    });
}

/// What the Export menu lists: the commands of the File menu's export rows.
const EXPORT_COMMANDS: [&str; 3] = ["ui.export", "file.exportMaterial", "file.sendToTextureCraft"];

/// Draw open packages and dispatch selection, resource and context-menu actions.
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let mut output = None;
    Stack::new().fill().show(ui, |ui, _| {
        toolbar(app, ui);
        output = Stack::new().fill().command_scope(crate::commands::EXPLORER_SCOPE).show(ui, |ui, _| explorer_tree::show(app, ui)).inner;
        strip(ui);
    });

    let Some(output) = output else { return };

    if let Some(target) = output.inspected_graph {
        inspect_graph(app, target);
    }
    if let Some(target) = output.inspected_folder {
        inspect_folder(app, target);
    }

    if let Some((document, index, node)) = output.opened_node {
        if !actions::activate(app, document) {
            return;
        }

        if index != app.session.graph && app.run("graph.open", json!({"graph": index})).is_none() {
            return;
        }

        app.pattern_editor = None;
        app.inspected_graph = None;
        app.inspected_folder = None;
        app.function_editor = None;
        app.run("graph.annotation.select", json!({}));
        app.run("graph.select", json!({"ids": [node.0]}));
        app.graph.inspected_node = Some(node);
        app.ui.dock.focus(crate::docking::Panel::Properties);
        app.run("view.2d", json!({"node": node.0}));
        app.ui.dock.focus(crate::docking::Panel::View2d);

        if app.session.graph().is_ok_and(|graph| graph.node(node).is_ok_and(|graph_node| graph_node.def == "output")) {
            app.graph.center_output = Some((materialcraft_engine::GraphTarget::active(&app.session), node));
            app.ui.dock.focus(crate::docking::Panel::Graph);
            ui.ctx().request_repaint();
        }
    }

    if let Some((target, parent)) = output.movement
        && actions::activate(app, target.document())
    {
        let mut parameters = target.parameters();
        parameters["parent"] = json!(parent);
        app.run("explorer.move", parameters);
    }
    if let Some((target, name)) = output.renamed {
        actions::rename(app, &target, &name);
    }

    if let Some((target, command)) = output.action {
        if command == "activate" {
            actions::activate(app, target.document());
        } else {
            actions::invoke(app, target, command);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{MaterialCraftApp, UiState};
    use egui::accesskit::Role;
    use egui_kittest::kittest::{By, NodeT as _, Queryable as _};
    use serde_json::json;

    /// The Explorer's row of the graph named `name`.
    fn row(name: &str) -> By<'_> {
        By::new().role(Role::TreeItem).label(name)
    }

    /// The menu row whose name starts with `label`; the name may go on with the row's shortcut text.
    fn menu_row<'h>(harness: &'h egui_kittest::Harness<'static, MaterialCraftApp>, label: &'h str) -> egui_kittest::Node<'h> {
        harness
            .query_all_by_label_contains(label)
            .find(|node| node.accesskit_node().role() == Role::MenuItem && node.accesskit_node().label().is_some_and(|name| name.starts_with(label)))
            .unwrap_or_else(|| panic!("no menu row named {label}"))
    }

    /// A row of a graph's menu fires its command through the board with the right-clicked graph, not the open one, and
    /// its enabled state comes from the command states for that graph.
    #[test]
    fn an_explorer_menu_row_acts_on_the_right_clicked_row() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        app.run("file.new", json!({"folder": "", "kind": "material", "name": "Second", "template": "empty"})).unwrap();
        let first = app.session.pkg.graphs[0].name.clone();
        let open = app.session.graph().unwrap().name.clone();
        assert_ne!(first, open, "the new graph is the open one");
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        harness.run();

        harness.get(row(&first)).click_secondary();
        harness.run_steps(3);
        assert!(menu_row(&harness, "Paste").accesskit_node().is_disabled(), "Paste waits for something copied");
        menu_row(&harness, "Remove").click();
        harness.run_steps(3);
        let names: Vec<String> = harness.state().session.pkg.graphs.iter().map(|graph| graph.name.clone()).collect();
        assert!(!names.contains(&first), "the right-clicked graph is removed");
        assert!(names.contains(&open), "the open graph stays");
    }

    #[test]
    fn closing_from_the_explorer_asks_before_discarding_edits() {
        use craft_host::target::Os;
        use egui::{Key, Modifiers};
        for (os, key, modifiers) in [
            (Os::Mac, Key::W, Modifiers::MAC_CMD | Modifiers::COMMAND),
            (Os::Windows, Key::F4, Modifiers::CTRL | Modifiers::COMMAND),
            (Os::Linux, Key::F4, Modifiers::CTRL | Modifiers::COMMAND),
        ] {
            let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
                MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
                craft_ui::testing::windows::set_os(&cc.egui_ctx, os);
                let mut app = MaterialCraftApp::for_platform(materialcraft_engine::new_session(), UiState::default(), os);
                app.run("graph.node.add", json!({"def": "uniform"})).unwrap();
                app
            });
            harness.run_steps(6);
            let graph = harness.state().session.pkg.graphs[0].name.clone();
            harness.get(row(&graph)).click();
            harness.run_steps(4);
            if os == Os::Mac {
                harness.key_press_modifiers(Modifiers::CTRL, key);
                harness.run_steps(3);
                assert!(harness.state().unsaved.is_none(), "Physical Control must not close a package");
            }
            harness.key_press_modifiers(modifiers, key);
            harness.run_steps(3);
            assert!(harness.state().unsaved.is_some(), "Close should prompt on {os:?}");
            assert!(harness.state().session.has_package());
        }
    }

    /// Enter, F2 and Delete act on the selected graph once the Explorer's list has focus, through the whole app's key routing.
    #[test]
    fn explorer_keys_act_on_its_selection_while_the_list_has_focus() {
        // Deliver queued input first: it can start a cook. Drive a bounded number of layout
        // passes without requiring all background repaint requests to stop in four frames.
        fn settle(harness: &mut egui_kittest::Harness<'_, MaterialCraftApp>) {
            harness.run_steps(8);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while harness.state().cooker.busy() {
                assert!(std::time::Instant::now() < deadline, "Explorer cook never finished");
                harness.step();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            harness.run_steps(8);
        }
        // Graph selection and shortcuts do not depend on the expensive sample material.
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.run("file.new", json!({"folder": "", "kind": "material", "name": "Second", "template": "empty"})).unwrap();
        let first = app.session.pkg.graphs[0].name.clone();
        let count = app.session.pkg.graphs.len();
        assert_ne!(app.session.graph, 0, "the new graph is the open one");
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        settle(&mut harness);
        let fields = |harness: &egui_kittest::Harness<'_, MaterialCraftApp>| harness.query_all(By::new().role(Role::TextInput)).count();

        harness.get(row(&first)).click();
        settle(&mut harness);
        harness.key_press(egui::Key::Enter);
        settle(&mut harness);
        assert_eq!(harness.state().session.graph, 0, "Enter opens the selected graph");

        let before = fields(&harness);
        harness.key_press(egui::Key::F2);
        settle(&mut harness);
        assert!(fields(&harness) > before, "F2 opens the in-place rename editor");
        harness.key_press(egui::Key::Escape);
        settle(&mut harness);
        assert_eq!(fields(&harness), before, "Escape cancels it");
        assert_eq!(harness.state().session.pkg.graphs[0].name, first);

        harness.key_press(egui::Key::Delete);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count - 1, "Delete removes the selected graph");
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "Ctrl+Z restores it");

        // A press away from the Explorer takes the list's focus; the keys then belong to the rest of the app.
        let pos = egui::pos2(1150.0, 700.0);
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        settle(&mut harness);
        let before = fields(&harness);
        harness.key_press(egui::Key::F2);
        settle(&mut harness);
        assert_eq!(fields(&harness), before, "F2 away from the Explorer does not rename its row");
        harness.key_press(egui::Key::Delete);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "Delete away from the Explorer keeps its graph");

        harness.get(row(&first)).hover();
        settle(&mut harness);
        harness.key_press(egui::Key::Delete);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count - 1, "Delete over the Explorer removes the selection without focus");
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "Ctrl+Z restores it again");

        harness.state_mut().ui.dock.close(crate::docking::Panel::Explorer);
        settle(&mut harness);
        harness.key_press(egui::Key::Delete);
        settle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "a closed Explorer deletes nothing");
    }

    /// The Explorer in a whole window over `app`, settled.
    fn window(app: MaterialCraftApp) -> egui_kittest::Harness<'static, MaterialCraftApp> {
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });

        idle(&mut harness);
        harness
    }

    /// The toolbar and the strip carry the buttons in the reference's order; the ones MaterialCraft lacks stay
    /// disabled, and Export lists the export commands the File menu has.
    #[test]
    fn the_toolbar_shows_the_reference_buttons_and_exports_from_its_menu() {
        let disabled = |harness: &egui_kittest::Harness<'static, MaterialCraftApp>, name: &str| {
            harness.get(By::new().role(Role::Button).label(name)).accesskit_node().is_disabled()
        };
        let mut harness = window(MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()));

        for name in ["Republish .sbsar file", "Remove unused nodes", "Dependencies", "Information"] {
            assert!(disabled(&harness, name), "{name} waits until MaterialCraft has it");
        }
        assert!(!disabled(&harness, "Export menu"), "Export works with a package open");

        harness.get(By::new().role(Role::Button).label("Export menu")).click();
        harness.run_steps(3);

        for row in ["Export outputs...", "Export material...", "Send to TextureCraft"] {
            let listed = harness.query_all_by_label_contains(row).any(|node| node.accesskit_node().role() == Role::MenuItem);
            assert!(listed, "the Export menu lists {row}");
        }
    }

    /// Steps until the cook is idle; on a loaded machine a run can end before the cook does.
    fn idle(harness: &mut egui_kittest::Harness<'_, MaterialCraftApp>) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);

        while harness.state().cooker.busy() && std::time::Instant::now() < deadline {
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        harness.run();
    }

    /// The sample package with a second graph, which is the open one, shown in a whole window; and the first graph's name.
    fn two_graphs() -> (egui_kittest::Harness<'static, MaterialCraftApp>, String) {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        app.run("file.new", json!({"folder": "", "kind": "material", "name": "Second", "template": "empty"})).unwrap();
        let first = app.session.pkg.graphs[0].name.clone();
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        idle(&mut harness);
        (harness, first)
    }

    #[test]
    fn explorer_row_override_leaves_enter_on_a_port() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        let id = app.run("graph.node.add", json!({"def": "output", "at": [0, 0]})).unwrap()["id"].as_u64().unwrap();
        app.run("graph.node.rename", json!({"id": id, "label": "Port to preview"})).unwrap();
        app.run("graph.select", json!({"ids": []})).unwrap();
        app.ui.shortcut_overrides.insert("ui.explorer.openRow", vec!["F7".into()]);
        app.apply_prefs();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        h.run_steps(4);
        h.get(row("Port to preview")).click();
        h.run_steps(4);
        assert!(h.state().session.selection.is_empty());
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        assert_eq!(h.state().session.selection, [materialcraft_engine::core::NodeId(id)]);
    }

    #[test]
    fn a_row_shortcut_after_a_click_in_one_batch_acts_on_the_clicked_graph() {
        use egui::{Event, Key, Modifiers, PointerButton};

        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.run("file.new", json!({"kind": "material", "name": "Second", "template": "empty"})).unwrap();
        let first = app.session.pkg.graphs[0].name.clone();
        let second = app.session.pkg.graphs[1].name.clone();
        app.ui.shortcut_overrides.insert("ui.explorer.removeRow", vec!["F10".into()]);
        app.apply_prefs();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        h.run_steps(4);
        h.get(row(&first)).click();
        h.run_steps(8);
        let pos = h.get(row(&second)).rect().center();
        h.hover_at(pos);
        h.run_steps(2);
        let modifiers = Modifiers::NONE;
        h.input_mut().events.extend([
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers },
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers },
            Event::Key { key: Key::F10, physical_key: None, pressed: true, repeat: false, modifiers },
            Event::Key { key: Key::F10, physical_key: None, pressed: false, repeat: false, modifiers },
        ]);
        h.run_steps(8);
        let graphs = &h.state().session.pkg.graphs;
        assert!(graphs.iter().any(|graph| graph.name == first));
        assert!(!graphs.iter().any(|graph| graph.name == second));
    }

    #[test]
    fn explorer_row_overrides_replace_the_list_keys() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.run("file.new", json!({"kind": "material", "name": "Second", "template": "empty"})).unwrap();
        let first = app.session.pkg.graphs[0].name.clone();
        let count = app.session.pkg.graphs.len();
        let keys = &mut app.ui.shortcut_overrides;
        keys.insert("ui.explorer.openRow", vec!["F7".into()]);
        keys.insert("ui.explorer.renameRow", vec!["F8".into()]);
        keys.insert("ui.explorer.removeRow", vec!["F10".into()]);
        app.apply_prefs();
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            app
        });
        harness.run_steps(4);
        harness.get(row(&first)).click();
        harness.run_steps(8);

        let fields = |harness: &egui_kittest::Harness<'_, MaterialCraftApp>| harness.query_all(By::new().role(Role::TextInput)).count();
        let before = fields(&harness);
        for key in [egui::Key::Enter, egui::Key::F2, egui::Key::Delete] {
            harness.key_press(key);
            harness.run_steps(4);
        }
        assert_ne!(harness.state().session.graph, 0);
        assert_eq!(fields(&harness), before);
        assert_eq!(harness.state().session.pkg.graphs.len(), count);

        harness.key_press(egui::Key::F7);
        harness.run_steps(8);
        assert_eq!(harness.state().session.graph, 0);
    }

    /// Backspace removes no Explorer graph, with the list focused or the pointer over it; Delete still does.
    #[test]
    fn backspace_does_not_delete_an_explorer_graph() {
        let (mut harness, first) = two_graphs();
        let count = harness.state().session.pkg.graphs.len();
        harness.get(row(&first)).click();
        idle(&mut harness);
        harness.key_press(egui::Key::Backspace);
        idle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "Backspace with the list focused keeps the graph");
        harness.get(row(&first)).hover();
        idle(&mut harness);
        harness.key_press(egui::Key::Backspace);
        idle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "Backspace over the Explorer keeps the graph");
        harness.key_press(egui::Key::Delete);
        idle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count - 1, "Delete removes it");
    }

    /// With no row picked the open graph's row is highlighted, but Delete over the Explorer removes nothing.
    #[test]
    fn delete_needs_a_picked_explorer_row() {
        let (mut harness, first) = two_graphs();
        let count = harness.state().session.pkg.graphs.len();
        assert_eq!(harness.state().ui.explorer.selected, None);
        harness.get(row(&first)).hover();
        idle(&mut harness);
        harness.key_press(egui::Key::Delete);
        idle(&mut harness);
        assert_eq!(harness.state().session.pkg.graphs.len(), count, "the highlighted open graph stays");
    }

    /// A Remove the row menu fired on a graph removes that graph when an earlier graph went before the command ran,
    /// and nothing once the graph is gone.
    #[test]
    fn a_deferred_remove_follows_its_graph() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        for name in ["Second", "Third"] {
            app.run("file.new", json!({"folder": "", "kind": "material", "name": name, "template": "empty"})).unwrap();
        }
        let names = |app: &MaterialCraftApp| app.session.pkg.graphs.iter().map(|graph| graph.name.clone()).collect::<Vec<_>>();
        let index = names(&app).iter().position(|name| name == "Second").unwrap();
        assert!(index > 0, "a graph comes before Second");
        let target = super::ExplorerTarget::Graph { document: app.session.document_id, index };
        let remove = super::row_commands(&app, &target).into_iter().find(|command| command.id == "graph.delete").unwrap();

        app.run("graph.delete", json!({"graph": 0})).unwrap();
        let count = app.session.pkg.graphs.len();
        let ctx = egui::Context::default();
        crate::menus::dispatch(&mut app, &ctx, &remove.id, &remove.params);
        assert!(!names(&app).contains(&"Second".to_owned()), "the clicked graph is removed");
        assert!(names(&app).contains(&"Third".to_owned()), "the graph that moved to its index stays");
        assert_eq!(app.session.pkg.graphs.len(), count - 1);

        crate::menus::dispatch(&mut app, &ctx, &remove.id, &remove.params);
        assert_eq!(app.session.pkg.graphs.len(), count - 1, "a gone graph removes nothing");
    }
}
