//! The graph toolbar's command items: its align and quick-node buttons, which a toolbar outside the canvas shows only
//! while their commands are app commands.

use craft_ui::runtime::commands::{CommandRef, resolve};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};
use materialcraft_ui_egui::{MaterialCraftApp, UiState, menus};
use serde_json::json;

fn harness() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    app.ui.windows.home = false;
    let mut harness = Harness::builder().with_size(vec2(1600.0, 960.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app
    });
    harness.run_steps(6);
    harness
}

/// Clicks the button named by `command`'s label inside the toolbar named `bar`.
fn click(harness: &mut Harness<'static, MaterialCraftApp>, bar: &str, command: CommandRef) {
    let label = resolve(&harness.ctx, command).label.clone();
    harness.get(By::new().role(Role::Toolbar).label(bar)).get(By::new().role(Role::Button).label(&label)).click();
    harness.run_steps(3);
}

#[test]
fn the_graph_toolbar_aligns_the_selection_and_adds_quick_nodes() {
    let mut harness = harness();
    let context = harness.ctx.clone();
    menus::invoke(harness.state_mut(), &context, "edit.selectAll");
    harness.run_steps(3);
    assert!(harness.state().session.selection.len() > 1, "the sample graph has nodes to align");

    click(&mut harness, "Graph tools", CommandRef::with_params("graph.align", json!({"mode": "left"})));
    let graph = harness.state().session.graph().expect("graph");
    let lefts: Vec<f32> = harness.state().session.selection.iter().filter_map(|id| graph.node(*id).ok()).map(|node| node.pos[0]).collect();
    assert!(lefts.windows(2).all(|pair| pair[0] == pair[1]), "Align left lines the selection up: {lefts:?}");

    let before = harness.state().session.graph().expect("graph").nodes.len();
    click(&mut harness, "Quick nodes", CommandRef::with_params("ui.graph.quickAdd", json!({"def": "blur"})));
    assert!(harness.state().session.graph().expect("graph").nodes.len() > before, "the quick Blur button adds a node");
}
