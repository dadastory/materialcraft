//! The main toolbar under the menu bar and the status bar at the bottom of the window.

use craft_theme::variant::Tone;
use craft_ui::bars::{Bar, BarItem, BarItems, BarKind, StatusMessage};
use craft_ui::contract::{BodyCx, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Spinner, Text};
use egui::Ui;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// The toolbar's commands in their groups: each group is one strip, and the bar's gap parts the strips.
const GROUPS: [&[&str]; 3] = [&["ui.newGraph", "file.open", "file.save"], &["edit.undo", "edit.redo"], &["ui.export"]];

/// The body of the shell's options bar slot: the file, history and export commands (the title bar carries the app's
/// name and icon).
/// Each button's icon, tooltip and enabled state come from its command, so a dialog that blocks a command disables
/// its button.
pub fn main_toolbar(_app: &mut MaterialCraftApp, ui: &mut Ui, _cx: &mut BodyCx<'_>) {
    Bar::new(tr("Main toolbar"), BarKind::Tool).show(ui, |ui, _| {
        for group in GROUPS {
            BarItems::new(group.iter().map(|&command| BarItem::new(command)).collect()).show(ui);
        }
    });
}

/// The body of the shell's status slot: the engine state or the last status message, and the engine readout at the
/// end.
pub fn status_bar(app: &mut MaterialCraftApp, ui: &mut Ui, _cx: &mut BodyCx<'_>) {
    let busy = !app.cooker.suspended && app.cooker.busy();
    let message = if app.cooker.suspended {
        StatusMessage::new(tr("Engine suspended: choose Suspend engine in the Tools menu again (Shift+Escape) to resume")).tone(Tone::Warn)
    } else if busy && let Some(progress) = crate::cook::progress(app) {
        let [width, height] = progress.size;
        let gpu = progress.gpu_operations.load(std::sync::atomic::Ordering::Relaxed);
        StatusMessage::new(crate::i18n::trf(
            "Computing {width} × {height} · {done}/{total} nodes · {gpu} GPU operations",
            &[("width", &width), ("height", &height), ("done", &progress.count()), ("total", &progress.total), ("gpu", &gpu)],
        ))
    } else if busy {
        StatusMessage::new(tr("Computing..."))
    } else {
        StatusMessage::new(app.status.clone())
    };
    let readout = readout(app);
    Bar::new(tr("Status bar"), BarKind::Status)
        .trailing(move |ui, _| {
            Text::new(readout.clone()).shade(Shade::Faint).show(ui);
        })
        .show(ui, |ui, _| {
            if busy {
                Spinner::new().show(ui);
            }
            message.show(ui);
        });
}

/// Show the available CPU capacity and the route of the selected node's displayed result.
pub(crate) fn readout(app: &MaterialCraftApp) -> String {
    let cache = match app.session.cache.try_lock() {
        Ok(cache) => format!("{} MiB", cache.bytes() >> 20),
        Err(std::sync::TryLockError::WouldBlock) => tr("Updating").to_owned(),
        Err(std::sync::TryLockError::Poisoned(_)) => tr("Unavailable").to_owned(),
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let route = if let [id] = app.session.selection.as_slice() {
        let result = crate::view2d::displayed_node(app, *id);
        let backend = match result {
            Some(node) if node.error.is_some() => tr("Error"),
            Some(node) => match node.backend() {
                "gpu" => tr("GPU"),
                "cache" => tr("Cache"),
                _ => tr("CPU"),
            },
            None => tr("Awaiting result"),
        };
        format!("  |  {}: {backend}", tr("Selected node"))
    } else {
        String::new()
    };
    let graph_gpu = if app.cooker.busy() || app.session.dirty || app.session.cooked.nodes.is_empty() {
        String::new()
    } else {
        let gpu: usize = app.session.cooked.gpu_work.operations.values().sum();
        format!(" · {}", crate::i18n::trf("{count} GPU operations", &[("count", &gpu)]))
    };
    format!(
        "{}: {threads}  |  {}: {:.0} ms{graph_gpu}{route}  |  {}: {cache}  |  {} {}",
        tr("Available CPU threads"),
        tr("Last compute"),
        app.session.cooked.ms,
        tr("Cache"),
        tr("Version"),
        materialcraft_engine::VERSION,
    )
}

#[cfg(test)]
mod tests {
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, NodeT, Queryable};

    use crate::{MaterialCraftApp, state::UiState};

    #[test]
    fn cache_readout_stays_responsive_during_a_cook_cache_write() {
        let app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        let cache = app.session.cache.clone();
        let (locked, ready) = std::sync::mpsc::channel();
        let (done, release) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let _guard = cache.lock().unwrap();
                locked.send(()).unwrap();
                let _ = release.recv_timeout(std::time::Duration::from_secs(3));
            });
            ready.recv().unwrap();
            let message = super::readout(&app);
            let _ = done.send(());
            assert!(message.contains(super::tr("Updating")));
        });
        assert!(super::readout(&app).contains("MiB"));
    }

    fn harness(block: impl FnOnce(&mut MaterialCraftApp)) -> Harness<'static, MaterialCraftApp> {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        app.ui.windows.home = false;
        block(&mut app);
        let mut harness = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
            app
        });
        harness.run_steps(3);
        harness
    }

    /// Whether the toolbar's button for `command`, found by the command's label, is disabled.
    fn off(harness: &Harness<'static, MaterialCraftApp>, command: &str) -> bool {
        let label = craft_ui::runtime::commands::resolve(&harness.ctx, command).label.clone();
        let bar = harness.get(By::new().role(Role::Toolbar).label(super::tr("Main toolbar")));
        bar.get(By::new().role(Role::Button).label(&label)).accesskit_node().is_disabled()
    }

    #[test]
    fn toolbar_buttons_match_the_commands_a_blocker_allows() {
        let all = ["ui.newGraph", "file.open", "file.save", "ui.export"];
        let free = harness(|_| {});
        assert!(all.iter().all(|command| !off(&free, command)), "nothing blocks: every button is enabled");

        let dialog = harness(|app| app.ui.windows.about = true);
        assert!(all.iter().all(|command| off(&dialog, command)), "About is open: every button is disabled");

        let file_dialog = harness(|app| {
            // The host's file service holds the pick unanswered, as a native picker does while it is open
            app.host = std::sync::Arc::new(app.host.with_files(std::sync::Arc::new(craft_host::ScriptedFiles::held())));
            crate::native_dialogs::ask(app, crate::windows::package_dialog(true, false), crate::native_dialogs::Then::OpenPackage);
        });
        assert!(!off(&file_dialog, "file.open"), "a pending pick leaves Open enabled: a second request does nothing");
        assert!(off(&file_dialog, "file.save"));
    }
}
