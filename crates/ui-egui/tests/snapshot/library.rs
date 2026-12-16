use super::{By, MaterialCraftApp, NodeT, Queryable, UiState, harness, save, settle, vec2};

/// Find a category by its accessible tree label.
fn tree(label: &str) -> By<'_> {
    By::new().role(egui::accesskit::Role::TreeItem).label(label)
}

/// Find an entry by its accessible list-item label.
fn tile(label: &str) -> By<'_> {
    By::new().role(egui::accesskit::Role::ListItem).label(label)
}

/// Scroll one Library pane from inside its viewport.
fn scroll_library(harness: &mut egui_kittest::Harness<'static, MaterialCraftApp>, position: egui::Pos2, points: f32) {
    harness.event(egui::Event::PointerMoved(position));
    harness.step();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run_steps(10);
}

/// Bring a virtualized row into view by looking through the collection in overlapping steps.
fn reveal_library_row(harness: &mut egui_kittest::Harness<'static, MaterialCraftApp>, collection: &str, row: By<'_>, scroll_limit: usize) {
    let viewport = harness.get_by_label(collection).rect();
    let visible =
        |harness: &egui_kittest::Harness<'static, MaterialCraftApp>| harness.query_all(row.clone()).any(|node| viewport.contains(node.rect().center()));
    if visible(harness) {
        return;
    }

    let position = viewport.center();
    let step_points = viewport.height() / 2.0;

    // Allow one half-page per item to reach the end of either column
    scroll_library(harness, position, step_points * scroll_limit as f32);
    for _ in 0..scroll_limit {
        if visible(harness) {
            return;
        }

        scroll_library(harness, position, -step_points);
    }

    assert!(visible(harness), "{row:?} was not visible in {collection} for {}", harness.state().ui.library_category);
}

fn reveal_tile(harness: &mut egui_kittest::Harness<'static, MaterialCraftApp>, label: &str) {
    let category = &harness.state().ui.library_category;
    let entry_count = harness
        .state()
        .session
        .library_entries()
        .iter()
        .filter(|entry| entry.category == *category || entry.category.strip_prefix(category).is_some_and(|rest| rest.starts_with('/')))
        .count();

    reveal_library_row(harness, "Library entries", tile(label), entry_count);
}

fn reveal_category(harness: &mut egui_kittest::Harness<'static, MaterialCraftApp>, label: &str) {
    // Count builtin categories and their children, plus Favorites
    let row_count = materialcraft_engine::node_library::CATEGORIES.iter().map(|(_, children)| 1 + children.len()).sum::<usize>() + 1;
    reveal_library_row(harness, "Library categories", tree(label), row_count);
}

/// Render categories, search and favorites while exercising a library drag.
#[test]
#[ignore = "requires an offscreen GPU; run explicitly with --ignored"]
fn library_tree_shows_every_category_and_adds_what_the_graph_takes() {
    let directory = std::path::PathBuf::from(std::env::var_os("MC_SNAPSHOT_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    let mut harness = harness(app, 1600.0, 960.0);
    settle(&mut harness, 6);

    for label in [
        "Favorites",
        "Graph items",
        "Atomic nodes",
        "FX-Map nodes",
        "Function nodes",
        "Texture generators",
        "Filters",
        "Material filters",
        "Mesh-based generators",
        "Spline & Path tools",
        "MCF functions",
        "Functions",
        "3D view",
        "PBR materials",
        "Values",
    ] {
        assert!(harness.query(tree(label)).is_some(), "{label}");
    }

    assert!(harness.query(tree("SDF functions")).is_none(), "the category is MCF functions now");

    // Graph items, then the atomic nodes with their previews
    harness.get(tree("Graph items")).click();
    settle(&mut harness, 3);

    for label in ["Comment", "Frame", "Pin", "Dot node"] {
        assert!(harness.query(tile(label)).is_some(), "{label}");
    }

    harness.get(tree("Atomic nodes")).click();
    settle(&mut harness, 12);

    for label in ["Blend", "Blur", "Input color", "Levels", "Output"] {
        reveal_tile(&mut harness, label);
    }

    reveal_tile(&mut harness, "Blur");
    save(&mut harness, &directory, "library-atomic-nodes");

    // Dragging a tile adds it where it drops
    let before = harness.state().session.graph().unwrap().nodes.len();
    let start = harness.get(tile("Blur")).rect().center();
    let end = harness.state().graph.view.center() + vec2(120.0, 80.0);
    harness.event(egui::Event::PointerMoved(start));
    harness.step();
    harness.event(egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.step();
    for position in [start + vec2(12.0, 0.0), end] {
        harness.event(egui::Event::PointerMoved(position));
        harness.step();
    }
    harness.event(egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    settle(&mut harness, 5);
    let graph = harness.state().session.graph().unwrap();

    assert_eq!(graph.nodes.len(), before + 1);
    assert_eq!(graph.nodes.last().unwrap().def, "blur");

    // The bundled library fills the noise category
    harness.get(tree("Texture generators")).click();
    settle(&mut harness, 3);
    harness.get(tree("Noises")).click();
    settle(&mut harness, 4);

    let noise_category = "Texture generators/Noises";
    assert_eq!(harness.state().ui.library_category, noise_category);
    assert!(harness.state().session.library_entries().iter().any(|entry| entry.category == noise_category && entry.label == "Perlin noise"));
    reveal_tile(&mut harness, "Perlin noise");

    harness.get(tree("Texture generators")).click();
    settle(&mut harness, 2);
    harness.get(tree("Texture generators")).click();
    settle(&mut harness, 2);

    // Function subcategories follow the package folders
    harness.get(tree("Functions")).click();
    settle(&mut harness, 3);
    harness.get(tree("Constant")).click();
    settle(&mut harness, 4);

    for label in ["Pi", "2 Pi"] {
        reveal_tile(&mut harness, label);
    }

    save(&mut harness, &directory, "library-functions-constant");
    harness.get(tree("Functions")).click();
    settle(&mut harness, 2);
    harness.get(tree("Functions")).click();
    settle(&mut harness, 2);

    assert!(!harness.state().ui.library_expanded.contains("Functions"));

    for (top, subs) in [
        ("Filters", &["Adjustments", "Blending", "Blurs", "Channels", "Effects", "Normal map", "Tiling", "Transforms"][..]),
        ("Function nodes", &["Constant", "Vector", "Variables", "Samplers", "Cast", "Operator", "Logical", "Comparison", "Function", "Control"][..]),
        ("MCF functions", &["Primitives", "Operators", "Transforms"][..]),
        ("PBR materials", &["Bricks", "Concrete", "Fabric", "Ground", "Metal", "Paper", "Pavement", "Tiles", "Wood", "Stone"][..]),
    ] {
        reveal_category(&mut harness, top);
        harness.get(tree(top)).click();
        settle(&mut harness, 3);

        for sub in subs {
            reveal_category(&mut harness, sub);
        }

        reveal_category(&mut harness, top);
        if top == "PBR materials" {
            save(&mut harness, &directory, "library-categories-open");
        }

        // Clicking the selected, open category closes it again
        harness.get(tree(top)).click();
        settle(&mut harness, 2);

        assert!(!harness.state().ui.library_expanded.contains(top), "{top}");
    }

    // A selected tile goes into Favorites with the star
    reveal_category(&mut harness, "Atomic nodes");
    harness.get(tree("Atomic nodes")).click();
    settle(&mut harness, 3);
    reveal_tile(&mut harness, "Blend");
    harness.get(tile("Blend")).click();
    settle(&mut harness, 2);
    harness.get(By::new().label("Add to favorites")).click();
    settle(&mut harness, 2);
    reveal_category(&mut harness, "Favorites");
    harness.get(tree("Favorites")).click();
    settle(&mut harness, 3);

    // The star badge's "Favorite" joins the tile's accessible name
    let role = egui::accesskit::Role::ListItem;
    assert!(
        harness.query_all(By::new().role(role).label_contains("Blend")).any(|tile| tile.accesskit_node().label().is_some_and(|name| name.starts_with("Blend"))),
        "the favourite's tile is drawn"
    );
    assert_eq!(harness.state().ui.library_favorites, ["node:blend"]);

    save(&mut harness, &directory, "library-favorites");

    // Search spans categories even with Favorites selected
    harness.state_mut().ui.library_search = "blur".into();
    settle(&mut harness, 4);

    assert!(harness.query(tile("Blur")).is_some());

    save(&mut harness, &directory, "library-search");
}

/// Wheel through the real tile grid and keep its displayed textures across a reload and document switch.
#[test]
#[ignore = "native offscreen library scrolling and texture uploads"]
fn wheel_scrolling_reuses_displayed_library_textures() {
    use craft_ui::primitives::Revision;
    use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
    use materialcraft_ui_egui::thumbs::LibraryThumb;
    use std::{collections::BTreeMap, sync::Mutex};

    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.ui.library_category = "Atomic nodes".into();
    let mut h = harness(app, 1440.0, 900.0);
    let store = h.state().thumbs.library_thumbs(&h.ctx);
    let cache = store.cache().clone();
    let uploads = std::sync::Arc::new(Mutex::new(BTreeMap::new()));
    let observed = uploads.clone();
    h.ctx.on_end_pass(
        "record library uploads",
        std::sync::Arc::new(move |ui| {
            let ctx = ui.ctx();
            observed.lock().unwrap().insert(ctx.cumulative_frame_nr(), cache.statistics(ctx).uploads);
        }),
    );
    let total = || uploads.lock().unwrap().values().sum::<usize>();
    let blend = By::new().role(egui::accesskit::Role::ListItem).label("Blend");
    let key = LibraryThumb::Node("blend".into());

    // Read the displayed texture without scheduling a new job
    let picture = |ctx: &egui::Context| store.cache().state(ctx, &key, Revision::new(0)).shown().map(|tile| (tile.id, tile.uv()));

    let mut original = None;
    for _ in 0..120 {
        settle(&mut h, 1);
        original = picture(&h.ctx);
        if original.is_some() && h.query(blend.clone()).is_some() {
            break;
        }
    }

    let original = original.expect("the grid uploaded the displayed Blend picture");
    let position = h.get(blend.clone()).rect().center();
    let grid = h.get_by_label("Library entries").rect();
    assert!(grid.contains(position));

    let wheel = |h: &mut egui_kittest::Harness<'static, MaterialCraftApp>, amount| {
        h.event(Event::PointerMoved(position));
        h.step();
        h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, amount),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
            source: MouseWheelSource::Wheel,
        });
        settle(h, 30);
    };

    for _ in 0..2 {
        wheel(&mut h, -4_000.0);
        assert!(h.query_all(blend.clone()).all(|tile| !grid.contains(tile.rect().center())), "wheel must move the Blend tile out of view");
        wheel(&mut h, 4_000.0);
        assert!(grid.contains(h.get(blend.clone()).rect().center()), "wheel must bring the tile back");
        assert_eq!(picture(&h.ctx), Some(original));
    }

    let warm = total();
    assert!(warm > 0, "the observer must have seen real library uploads");
    wheel(&mut h, -4_000.0);
    wheel(&mut h, 4_000.0);
    let scrolled = total();

    h.state_mut().run("library.reload", serde_json::json!({})).unwrap();
    settle(&mut h, 12);
    let reloaded = total();

    let previous = h.state().session.document_id;
    h.state_mut().run("file.newPackage", serde_json::json!({})).unwrap();
    assert_ne!(previous, h.state().session.document_id);
    settle(&mut h, 12);
    let switched = total();

    assert!(grid.contains(h.get(blend).rect().center()));
    assert_eq!(picture(&h.ctx), Some(original));
    println!("library-grid uploads warm={warm} repeat={} reload={} switch={}", scrolled - warm, reloaded - scrolled, switched - reloaded);
    assert_eq!((scrolled, reloaded, switched), (warm, warm, warm));
}
