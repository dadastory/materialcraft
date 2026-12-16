//! Exercise a wide graph in the native editor, including the panels, node previews and accessibility tree.
use super::{Harness, MaterialCraftApp, UiState, harness, json};
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use materialcraft_engine::core::{Graph, GraphInstance, Value};
use std::time::{Duration, Instant};

fn material(wired: bool) -> materialcraft_engine::Session {
    let mut session = materialcraft_engine::new_session();
    let mut child = Graph::new("Twelve grayscale channels");
    for channel in 0..12 {
        let input = child.add_node("input_grayscale", [0.0, channel as f32 * 128.0]);
        let output = child.add_node("output", [160.0, channel as f32 * 128.0]);
        child.node_mut(input).unwrap().params.insert("identifier".into(), Value::Text(format!("in{channel}")));
        child.node_mut(output).unwrap().params.insert("identifier".into(), Value::Text(format!("out{channel}")));
        child.connect(input, "output", output, "input").unwrap();
    }
    let (inputs, outputs) = materialcraft_engine::nodes::graph_interface::graph_ports(&child);
    assert_eq!((inputs.len(), outputs.len()), (12, 12));
    let instance =
        GraphInstance { label: child.name.clone(), graph: child.name.clone(), package: String::new(), inputs, outputs, defaults: Default::default() };
    session.pkg.graphs.push(child);
    let graph = session.graph_mut().unwrap();
    graph.size = [1; 2];
    let mut last = None;
    for index in 0..800 {
        let id = graph.add_node("graph_instance", [(index % 32) as f32 * 160.0, (index / 32) as f32 * 150.0]);
        graph.node_mut(id).unwrap().instance = Some(instance.clone());
        if let Some(previous) = last.filter(|_| wired) {
            graph.connect(previous, "out0", id, "in0").unwrap();
        }
        last = Some(id);
    }
    session
}

type Editor = Harness<'static, MaterialCraftApp>;

fn report(motion: &str, h: &mut Editor, mut update: impl FnMut(&mut Editor, usize)) {
    let mut samples = Vec::new();
    for frame in 0..24 {
        let start = Instant::now();
        update(h, frame);
        h.step();
        samples.push(start.elapsed());
    }
    samples.sort();
    println!("editor-graph {motion} median/p95 {:.3}/{:.3} ms", samples[12].as_secs_f64() * 1e3, samples[22].as_secs_f64() * 1e3);
}

fn button(h: &mut Editor, pos: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    h.step();
}

#[test]
#[ignore = "native 800-node, 24-port interaction replay"]
fn wide_material_editor() {
    let wired = std::env::var("MC_GRAPH_WIRING").as_deref() != Ok("unwired");
    let overview = std::env::var("MC_GRAPH_ZOOM").as_deref() == Ok("overview");
    let mut app = MaterialCraftApp::headless(material(wired), UiState::default());
    app.ui.prefs.snap_to_grid = false;
    let mut h = harness(app, 1600.0, 960.0);
    let deadline = Instant::now() + Duration::from_secs(300);
    while h.state().session.dirty || h.state().cooker.busy() || h.state().graph.rects.is_empty() {
        assert!(Instant::now() < deadline, "initial editor graph did not settle");
        h.step();
        std::thread::sleep(Duration::from_millis(8));
    }
    h.state_mut().ui.graph_camera.pan = [-32.0, -32.0];
    h.state_mut().ui.graph_camera.zoom = 1.0;
    h.state_mut().ui.frame_all = overview;
    for _ in 0..3 {
        h.step();
    }
    let view = &h.state().graph;
    let visible = view.rects.iter().filter(|(_, r)| view.view.contains(r.center())).collect::<Vec<_>>();
    assert!(visible.len() >= 3);
    if overview {
        assert_eq!(visible.len(), 800);
    }
    let (id, rect) = *visible[0];
    let other = visible[1].0;
    let independent = h.state().session.graph().unwrap().connections.iter().find(|wire| wire.from != id && wire.to != id).map(|wire| wire.to);
    assert_eq!(independent.is_some(), wired);
    let normal = h.state().ui.graph_camera.zoom;
    println!("editor-graph wired {wired}, zoom {normal}, visible {}, authored ports 19200", visible.len());
    let start = rect.center();
    let original = h.state().session.graph().unwrap().node(id).unwrap().pos;
    let offset = |frame: usize| vec2(2.0 * (frame + 1) as f32, 0.0);
    h.event(Event::PointerMoved(start));
    h.step();
    button(&mut h, start, PointerButton::Primary, true);
    report("drag", &mut h, |h, i| h.event(Event::PointerMoved(start + offset(i))));
    button(&mut h, start + offset(23), PointerButton::Primary, false);
    h.step();
    assert_ne!(h.state().session.graph().unwrap().node(id).unwrap().pos, original);
    let center = h.state().graph.view.center();
    h.event(Event::PointerMoved(center));
    h.step();
    let before_pan = h.state().ui.graph_camera.pan;
    button(&mut h, center, PointerButton::Middle, true);
    report("pan", &mut h, |h, i| h.event(Event::PointerMoved(center + offset(i))));
    button(&mut h, center + offset(23), PointerButton::Middle, false);
    h.step();
    assert_ne!(h.state().ui.graph_camera.pan, before_pan);
    let mut zooms = Vec::new();
    report("zoom", &mut h, |h, i| {
        zooms.push(h.state().ui.graph_camera.zoom);
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, if i % 2 == 0 { 1.0 } else { -1.0 }),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
    });
    assert!(zooms.windows(2).any(|z| z[0] != z[1]));
    report("selection", &mut h, |h, i| {
        let selected = if i % 2 == 0 { id } else { other };
        h.state_mut().run("graph.select", json!({"ids":[selected.0]})).unwrap();
    });
    assert_eq!(h.state().session.selection, [other]);
    let nodes = h.state().session.graph().unwrap().nodes.len();
    let links = h.state().session.graph().unwrap().connections.len();
    let wires = independent.map_or_else(|| json!([]), |target| json!([{"to":target.0,"toPort":"in0"}]));
    let mut deleted = Vec::new();
    for _ in 0..24 {
        let start = Instant::now();
        h.state_mut().run("edit.delete", json!({"ids":[id.0],"wires":wires})).unwrap();
        h.step();
        deleted.push(start.elapsed());
        let graph = h.state().session.graph().unwrap();
        assert_eq!(graph.nodes.len(), nodes - 1);
        if let Some(target) = independent {
            assert!(graph.input_of(target, "in0").is_none());
        }
        h.state_mut().run("edit.undo", json!({})).unwrap();
        h.step();
        assert_eq!(h.state().session.graph().unwrap().connections.len(), links);
    }
    deleted.sort();
    println!("editor-graph delete median/p95 {:.3}/{:.3} ms", deleted[12].as_secs_f64() * 1e3, deleted[22].as_secs_f64() * 1e3);
}
