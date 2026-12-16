//! Time the shipping cook worker and the frames that consume each stage.
use super::{By, Harness, MaterialCraftApp, NodeT, Queryable, UiState, json, vec2};
use materialcraft_engine::core::Value;
use materialcraft_engine::{ExportRequest, Session, eval, formats};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Encode the actual images the editor worker delivered, without asking the exporter for another cook.
fn compare_worker_maps(session: &Session, size: u32, reference: &BTreeMap<String, String>) {
    let graph = session.graph().unwrap();
    let request = ExportRequest::new(session.graph);
    let prefix = format!("{size}/");
    let expected_count = reference.keys().filter(|name| name.starts_with(&prefix)).count();
    assert_eq!(expected_count, 9, "reference must contain all nine maps at {size}");
    let mut actual = BTreeMap::new();
    for (_, usage, identifier, image) in eval::outputs(graph, &session.cooked) {
        let image = image.expect("Bricks output missing from the completed editor cook");
        assert_eq!((image.width(), image.height()), (size, size));
        let name = formats::output_name(&request.pattern, &graph.name, &identifier, usage);
        let srgb = request.color_space(&identifier, usage).encodes_srgb();
        let png = formats::encode(image, "png", formats::Depth::U16, srgb).unwrap();
        let file = format!("{name}.png");
        let hash = format!("{:x}", Sha256::digest(png));
        assert_eq!(reference.get(&format!("{prefix}{file}")), Some(&hash), "editor output {size}/{file}");
        assert!(actual.insert(file, hash).is_none());
    }
    assert_eq!(actual.len(), expected_count);
    println!("bricks-worker-png16 {size} {}", serde_json::to_string(&actual).unwrap());
}

#[test]
#[ignore = "release replay of the full bundled Bricks 001 material"]
fn editor_resize_delivery() {
    let reference = std::env::var_os("MC_BRICKS_PNG16_REFERENCE").map(|path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap());
    let (from, to) = match std::env::var("MC_BRICKS_RESIZE").as_deref() {
        Ok("down") => (2048, 1024),
        Ok("4k") => (2, 4096),
        _ => (1024, 2048),
    };
    let launch = Instant::now();
    let mut session = materialcraft_engine::new_session();
    materialcraft_engine::file_cmds::open_file(&mut session, "sbs://materials/pbr/bricks_001.sbs").unwrap();
    let base = session
        .graph()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.def == "output" && matches!(n.params.get("identifier"), Some(Value::Text(s)) if s == "basecolor"))
        .unwrap()
        .id;
    let mut app = MaterialCraftApp::headless(session, UiState::default());
    app.run("graph.size", json!({"width":from})).unwrap();
    app.run("edit.finish", json!({})).unwrap();
    app.run("view.2d", json!({"node":base.0})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .wgpu_setup(eframe::egui_wgpu::WgpuConfiguration::default().wgpu_setup)
        .build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            let info = cc.wgpu_render_state.as_ref().unwrap().adapter.get_info();
            println!("presentation {:?} {} {:?}", info.backend, info.name, info.device_type);
            app
        });
    let first_frame = launch.elapsed();
    loop {
        h.step();
        let app = h.state();
        if !app.cooker.busy() && !app.session.dirty && app.view2d.shown.as_ref().is_some_and(|(w, h, _)| (*w, *h) == (from, from)) && app.view3d.shown.is_some()
        {
            break;
        }
        assert!(launch.elapsed() < Duration::from_secs(1800), "initial material did not appear");
        std::thread::sleep(Duration::from_millis(8));
    }
    if let Some(reference) = &reference {
        compare_worker_maps(&h.state().session, from, reference);
    }
    let start = Instant::now();
    h.state_mut().run("graph.size", json!({"width":to})).unwrap();
    h.state_mut().run("edit.finish", json!({})).unwrap();
    let size_line = format!("{to} x {to} (");
    let (mut resized, mut detail, mut exact, mut full) = (None, None, None, None);
    let mut frames = Vec::new();
    loop {
        let tick = Instant::now();
        h.step();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        frames.push(tick.elapsed());
        if let Some(line) = h.query(By::new().label_contains(&size_line))
            && let Some(label) = line.accesskit_node().label()
        {
            if label.contains("resized from") {
                resized.get_or_insert(elapsed);
            } else if label.contains("draft") {
                detail.get_or_insert(elapsed);
            } else if !label.contains("Rendering") {
                detail.get_or_insert(elapsed);
                exact.get_or_insert(elapsed);
            }
        }
        if !h.state().cooker.busy() && !h.state().session.dirty {
            full.get_or_insert(elapsed);
        }
        if exact.is_some() && full.is_some() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(1800), "selected output or full graph did not arrive");
        std::thread::sleep(Duration::from_millis(8));
    }
    let app = h.state();
    assert_eq!(app.session.view2d_image().unwrap().0, base);
    assert_eq!(app.session.cooked.nodes.len(), 144);
    let errors: Vec<_> = app.session.cooked.nodes.values().filter_map(|node| node.error.as_deref()).map(str::to_owned).collect();
    let cached = app.session.cooked.nodes.values().filter(|node| node.cached).count();
    let gpu = &app.session.cooked.gpu_work;
    let counters = json!({"topLevelCacheHits":cached, "topLevelEvaluations":app.session.cooked.nodes.len()-cached,
        "gpuOperations":gpu.operations, "gpuDispatches":gpu.dispatches, "inputUploadBytes":gpu.input_upload_bytes,
        "reusedInputBytes":gpu.reused_input_bytes, "readbackBytes":gpu.readback_bytes});
    assert!(h.query(By::new().label_contains(&size_line)).is_some());
    h.render().expect("offscreen frame");
    frames.sort();
    println!(
        "bricks-editor {}",
        json!({"from":from, "to":to, "firstFrameMs":first_frame.as_secs_f64()*1000.0,
        "resizedMs":resized,"newDetailMs":detail,"exactMs":exact,"fullMs":full,"frames":frames.len(),"errors":errors,"counters":counters,
        "medianFrameMs":frames[frames.len()/2].as_secs_f64()*1000.0,
        "p95FrameMs":frames[(frames.len()*95).div_ceil(100)-1].as_secs_f64()*1000.0})
    );
    assert!(errors.is_empty(), "full graph completed with errors: {errors:?}");
    if let Some(reference) = &reference {
        compare_worker_maps(&h.state().session, to, reference);
    }
}
