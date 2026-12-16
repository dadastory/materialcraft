//! The faces of function nodes

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::json;

fn harness(app: MaterialCraftApp) -> Harness<'static, MaterialCraftApp> {
    let mut harness = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(0.05)
        .with_context_setup(|ctx| {
            MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
        })
        .build_ui_state(
            |ui, app: &mut MaterialCraftApp| {
                app.step(&ui.ctx().clone());
                app.draw(ui);
            },
            app,
        );
    harness.run_steps(6);
    harness
}

/// A function graph's nodes are edited in the Properties panel only (review on #347): a constant's card has no value
/// fields of its own, and every card is the same square, a constant's and an operator's alike.
#[test]
fn a_constant_node_has_no_fields_and_shares_the_square_card() {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.run("file.new", json!({"kind": "function", "name": "Faces"})).unwrap();
    app.run("graph.function.edit", json!({"edit": {"action": "add", "operation": "const_float4", "at": [0, 0]}})).unwrap();
    app.run("graph.function.edit", json!({"edit": {"action": "add", "operation": "add", "at": [200, 0]}})).unwrap();
    let harness = harness(app);

    let card = harness.get(By::new().role(Role::GraphicsObject).label("Float4")).rect();
    for component in ["X", "Y", "Z", "W"] {
        let inside = harness.query_all(By::new().role(Role::SpinButton).label(component)).any(|field| card.contains_rect(field.rect()));
        assert!(!inside, "the node shows no {component} field: values are edited in Properties");
    }

    let operator = harness.get(By::new().role(Role::GraphicsObject).label("Add")).rect();
    assert!((operator.width() - card.width()).abs() < 0.5 && (operator.height() - card.height()).abs() < 0.5, "{operator:?} and {card:?}");
    assert!((card.width() - card.height()).abs() < 0.5, "a card is square: {card:?}");
}
