//! A drag in a colour picker edits the colour live and the release sets it.
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use materialcraft_engine::core::{NodeId, Value};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::json;

fn harness(color: [f32; 4]) -> (Harness<'static, MaterialCraftApp>, NodeId) {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let id = NodeId(app.run("graph.node.add", json!({"def": "uniform"})).unwrap()["id"].as_u64().unwrap());
    app.run("graph.node.param", json!({"id": id.0, "param": "color", "value": color})).unwrap();
    app.session.reset_history();
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 1000.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx: &egui::Context| {
            MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
        })
        .build_ui_state(
            |ui, app: &mut MaterialCraftApp| {
                app.step(&ui.ctx().clone());
                app.draw(ui);
            },
            app,
        );
    h.run_steps(8);
    (h, id)
}

fn color(h: &Harness<'static, MaterialCraftApp>, id: NodeId) -> [f32; 4] {
    match h.state().session.graph().unwrap().node(id).unwrap().params.get("color") {
        Some(Value::Color(color)) => *color,
        other => panic!("the node's colour: {other:?}"),
    }
}

/// Opens the Color parameter's well: the node shows a caption named Color over it.
fn open_well(h: &mut Harness<'static, MaterialCraftApp>) {
    h.get_all_by_label("Color").find(|node| node.accesskit_node().role() != egui::accesskit::Role::Label).expect("the Color well").click();
    h.run_steps(6);
}

fn press(h: &mut Harness<'static, MaterialCraftApp>, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

/// Opens the Color well of the Uniform color node's Properties and drags in its area: the colour follows the pointer
/// while the button is held and keeps where it was released, from black, a grey and a colour. Regression: the node
/// stores linear colour, so the picker got back a colour a float step off the one it emitted and without its hue; its
/// area took that as a change under the drag and cancelled it.
#[test]
fn a_drag_in_the_parameter_colour_picker_edits_live_and_sets_the_colour() {
    for start in [[0.0, 0.0, 0.0, 1.0], [0.5, 0.5, 0.5, 1.0], [0.2, 0.4, 0.6, 1.0]] {
        let (mut h, id) = harness(start);
        open_well(&mut h);
        let area = h.get_by_label("Saturation and brightness").rect();
        let from = area.center();
        let path = [vec2(-0.3, -0.3), vec2(0.0, -0.4), vec2(0.35, 0.2)].map(|share| from + vec2(area.width(), area.height()) * share);
        h.event(Event::PointerMoved(from));
        h.step();
        press(&mut h, from, true);
        let mut seen = vec![color(&h, id)];
        for to in path {
            h.event(Event::PointerMoved(to));
            h.step();
            h.step();
            seen.push(color(&h, id));
        }
        assert!(seen.windows(2).all(|pair| pair[0] != pair[1]), "start {start:?}: each move edits the colour live: {seen:?}");
        let live = color(&h, id);
        press(&mut h, path[2], false);
        h.run_steps(4);
        assert_eq!(color(&h, id), live, "start {start:?}: the release keeps the colour the drag showed");
        assert_ne!(live, start, "start {start:?}: the drag set a new colour");
    }
}
