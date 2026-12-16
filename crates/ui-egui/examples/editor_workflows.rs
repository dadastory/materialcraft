//! Native editor workload for the command loop, Library, 2D display and assigned 3D material.
use egui::{Context, Pos2, RawInput, Rect, Ui, vec2};
use materialcraft_engine::{
    Session,
    core::{ComponentUsage, Graph, MaterialChannel, Package, Value},
};
use materialcraft_ui_egui::{MaterialCraftApp, UiState, library, view2d};
use std::{hint::black_box, time::Instant};

fn sample(label: &str, batch: u32, mut work: impl FnMut()) {
    let mut times = Vec::new();
    for run in 0..35 {
        let started = Instant::now();
        for _ in 0..batch {
            work();
        }
        if run >= 4 {
            times.push(started.elapsed().as_secs_f64() * 1e6 / f64::from(batch));
        }
    }
    times.sort_by(f64::total_cmp);
    println!("editor-workflow,{label},median-us={:.3},p95-us={:.3}", times[15], times[29]);
}

fn frame(ctx: &Context, mut draw: impl FnMut(&mut Ui)) {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| draw(ui));
    black_box(output.shapes.len());
    output.textures_delta.clear();
}

fn many_outputs() -> Session {
    let mut pkg = Package::new("Preview workspace");
    let mut graph = Graph::new("Channels");
    graph.size = [3; 2];
    for i in 0..256 {
        graph.add_node("uniform", [(i % 16) as f32 * 140.0, (i / 16) as f32 * 140.0]);
    }
    for (i, channel) in MaterialChannel::ALL.into_iter().enumerate() {
        let mut end = graph.add_node("uniform", [0.0, i as f32 * 140.0]);
        for col in 1..=8 {
            let dot = graph.add_node("dot", [col as f32 * 140.0, i as f32 * 140.0]);
            graph.connect(end, "output", dot, "input").unwrap();
            end = dot;
        }
        let output = graph.add_node("output", [1400.0, i as f32 * 140.0]);
        let node = graph.node_mut(output).unwrap();
        node.params.insert("identifier".into(), Value::Text(channel.id().into()));
        node.params.insert("usage".into(), Value::Enum(ComponentUsage::index(channel.id())));
        graph.connect(end, "output", output, "input").unwrap();
    }
    pkg.graphs.push(graph);
    let mut session = Session::new(pkg);
    session.cook();
    session
}

fn main() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    MaterialCraftApp::install_headless_runtime(&ctx, None).unwrap();
    let mut session = materialcraft_engine::sample_session();
    session.cook();
    let mut app = MaterialCraftApp::headless(session, UiState::default());
    app.ui.recent = (0..12).map(|i| format!("material-{i}.sbs")).collect();
    println!("editor-fixture,catalog={},sample-nodes={}", app.session.library_entries().len(), app.session.graph().unwrap().nodes.len());
    sample("editor-step-12-recent", 8, || app.step(&ctx));
    sample("library-all-panel", 1, || frame(&ctx, |ui| library::show(&mut app, ui)));
    app.ui.library_search = "blur".into();
    sample("library-search-panel", 1, || frame(&ctx, |ui| library::show(&mut app, ui)));
    app.ui.library_search.clear();
    sample("atomic-2d-panel", 1, || frame(&ctx, |ui| view2d::show(&mut app, ui)));
    sample("atomic-editor-frame", 1, || {
        app.step(&ctx);
        frame(&ctx, |ui| app.draw(ui));
    });
    let session = many_outputs();
    let maps = session.material_maps();
    assert_eq!(maps.len(), MaterialChannel::ALL.len());
    println!("editor-fixture,material-nodes={},assigned-channels={}", session.graph().unwrap().nodes.len(), maps.len());
    sample("material-preview-key", 32, || {
        black_box(session.material_key());
    });
    sample("material-preview-maps", 32, || {
        black_box(session.material_maps());
    });
}
