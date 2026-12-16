use super::*;
use egui_kittest::{TestRenderer, wgpu::WgpuTestRenderer};
use materialcraft_engine::{
    Session,
    core::{Graph, Package, Value},
};
use materialcraft_ui_egui::docking::Panel;
use std::{cell::Cell, rc::Rc, time::Instant};

struct MeasuredRenderer {
    renderer: WgpuTestRenderer,
    uploads: Rc<Cell<(usize, usize)>>,
}

impl TestRenderer for MeasuredRenderer {
    fn setup_eframe(&self, cc: &mut eframe::CreationContext<'_>, frame: &mut eframe::Frame) {
        self.renderer.setup_eframe(cc, frame);
    }

    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        let (mut count, mut bytes) = self.uploads.get();
        for patch in delta.set.values().flatten() {
            count += 1;
            bytes += patch.image.width() * patch.image.height() * patch.image.bytes_per_pixel();
        }
        self.uploads.set((count, bytes));
        self.renderer.handle_delta(delta);
    }

    fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<image::RgbaImage, String> {
        self.renderer.render(ctx, output)
    }
}

#[test]
#[ignore = "measures completed editor frames and egui texture updates on an offscreen adapter"]
fn linked_preview_delivers_edited_pixels_and_reuses_the_idle_display() {
    let mut child = Graph::new("Forward color");
    child.size = [9; 2];
    let input = child.add_node("input_color", [0.0; 2]);
    child.node_mut(input).unwrap().params.insert("identifier".into(), Value::Text("tint".into()));
    let output = child.add_node("output", [256.0, 0.0]);
    child.connect(input, "output", output, "input").unwrap();
    let mut parent = Graph::new("Display");
    parent.size = child.size;
    let source = parent.add_node("uniform", [0.0; 2]);
    let node = parent.node_mut(source).unwrap();
    node.params.insert("color_mode".into(), Value::Bool(true));
    node.params.insert("color".into(), Value::Color([1.0, 0.0, 0.0, 1.0]));
    let instance = parent.add_node("graph_instance", [256.0, 0.0]);
    parent.node_mut(instance).unwrap().params.insert("graph".into(), Value::Text(child.name.clone()));
    parent.connect(source, "output", instance, "tint").unwrap();
    let mut package = Package::new("Linked display");
    package.graphs.extend([parent, child]);
    let mut session = Session::new(package);
    session.graph_mut().unwrap().size = [9; 2];
    session.view2d.node = Some(instance);
    let mut app = MaterialCraftApp::headless(session, UiState::default());
    app.ui.dock.close(Panel::Library);
    app.ui.dock.close(Panel::View3d);
    let uploads = Rc::new(Cell::new((0, 0)));
    let renderer = MeasuredRenderer { renderer: WgpuTestRenderer::new(), uploads: uploads.clone() };
    let mut start = Instant::now();
    let mut harness = Harness::builder().with_size(vec2(1200.0, 800.0)).renderer(renderer).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
        app
    });
    for (stage, expected) in [("open", [255, 0, 0, 255]), ("edit", [0, 0, 255, 255]), ("undo", [255, 0, 0, 255])] {
        if stage != "open" {
            uploads.set((0, 0));
            start = Instant::now();
            if stage == "edit" {
                harness.state_mut().run("graph.node.param", json!({"id":source,"param":"color","value":[0,0,1,1]})).unwrap();
            } else {
                harness.state_mut().run("edit.undo", json!({})).unwrap();
            }
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        while !harness.state().view2d.shown.as_ref().is_some_and(|(w, h, pixels)| (*w, *h) == (512, 512) && pixels[..4] == expected) {
            assert!(Instant::now() < deadline, "{stage} never displayed its linked pixels");
            harness.step();
            std::thread::yield_now();
        }
        let frame = harness.render().unwrap();
        assert!(frame.pixels().any(|p| p.0 == expected), "{stage} is absent from the rendered frame");
        assert!(harness.query_all(By::new().role(egui::accesskit::Role::GraphicsObject)).next().is_some());
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        println!("linked-display,{stage},{elapsed:.2},{},{}", uploads.get().0, uploads.get().1);
    }
    // Once edits and their thumbnail uploads settle, idle frames own the same display buffer.
    settle(&mut harness, 5);
    let displayed = harness.state().view2d.shown.as_ref().unwrap().2.clone();
    uploads.set((0, 0));
    for _ in 0..5 {
        harness.step();
    }
    assert!(Arc::ptr_eq(&displayed, &harness.state().view2d.shown.as_ref().unwrap().2));
    assert_eq!(uploads.get(), (0, 0), "idle frames uploaded textures");
    println!("linked-display,idle-5-frames,0,0");
}
