//! The Library panel: its two toolbars and its tiles beside the category tree, inside the panel, laid out as the
//! reference's in the default docking and in a wide panel, and the folders and filters its tree toolbar adds

use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT as _, Queryable};
use materialcraft_ui_egui::docking::{Dock, default_workspace};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};

fn harness_with(state: UiState) -> Harness<'static, MaterialCraftApp> {
    let app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), state);
    let mut harness = Harness::builder().with_size(vec2(1440.0, 900.0)).with_pixels_per_point(1.0).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app
    });
    harness.run_steps(6);
    harness
}

/// The default docking, where the Library shares the narrow left column with the Explorer.
fn harness() -> Harness<'static, MaterialCraftApp> {
    harness_with(UiState::default())
}

/// Replaces the first number of `value` that is `from` with `to`.
fn retune(value: &mut serde_json::Value, from: f64, to: f64) -> bool {
    match value {
        serde_json::Value::Number(number) if number.as_f64().is_some_and(|v| (v - from).abs() < 1e-4) => {
            *value = serde_json::json!(to);
            true
        }
        serde_json::Value::Array(items) => items.iter_mut().any(|item| retune(item, from, to)),
        serde_json::Value::Object(map) => map.values_mut().any(|item| retune(item, from, to)),
        _ => false,
    }
}

/// The default docking with the left column widened to more than half the window, so the Library is as wide as the
/// reference's.
fn wide_harness() -> Harness<'static, MaterialCraftApp> {
    let mut layout = serde_json::to_value(default_workspace()).expect("workspace");

    assert!(retune(&mut layout, 0.15, 0.6), "the default left column ratio is 0.15");

    let mut state = UiState::default();
    state.dock = Dock::from_value(layout);
    harness_with(state)
}

/// Whether the library's tiles hold an entry whose name starts with `label` (a tile's name carries its badges).
fn shows(harness: &Harness<'static, MaterialCraftApp>, label: &str) -> bool {
    harness.get(By::new().label("Library entries")).query_all(By::new().label_contains(label)).next().is_some()
}

fn button(harness: &Harness<'static, MaterialCraftApp>, label: &str) -> Rect {
    harness.get(By::new().role(Role::Button).label(label)).rect()
}

/// A toolbar wider than the panel widened the panel's content, which put the tiles past the panel's edge.
#[test]
fn the_library_toolbar_and_tiles_stay_inside_its_panel_beside_the_tree() {
    let harness = harness();
    let panel = harness.get(By::new().role(Role::TabPanel).label("Library")).rect();
    let tree = harness.get(By::new().label("Library categories")).rect();
    let tiles = harness.get(By::new().label("Library entries")).rect();

    assert!(tiles.left() >= tree.right(), "the tiles stand after the tree: {tiles:?} beside {tree:?}");
    assert!(tiles.right() <= panel.right() + 0.5, "the tiles stay in the panel: {tiles:?} in {panel:?}");
    assert!(tree.width() > tiles.width() / 2.0, "the tree keeps room for its names: {tree:?} beside {tiles:?}");
    for button in ["Search the library", "Filter", "Add to favorites", "View modes", "Toggle icon label", "Add folder", "Add a new filter", "Edit item"] {
        let rect = harness.get(By::new().label(button)).rect();
        assert!(panel.contains_rect(rect), "{button} stays in the panel: {rect:?} in {panel:?}");
    }
}

/// The search toolbar heads the tiles beside the category tree, not the whole panel above both.
#[test]
fn the_search_row_stands_over_the_tiles_beside_the_tree() {
    for harness in [harness(), wide_harness()] {
        let tree = harness.get(By::new().label("Library categories")).rect();
        let tiles = harness.get(By::new().label("Library entries")).rect();

        for control in ["Search the library", "Filter", "Add to favorites", "View modes", "Toggle icon label"] {
            let rect = harness.get(By::new().label(control)).rect();
            assert!(rect.left() >= tree.right(), "{control} stands right of the tree: {rect:?} beside {tree:?}");
            assert!(rect.bottom() <= tiles.top() + 0.5, "{control} stands above the tiles: {rect:?} over {tiles:?}");
        }
    }
}

/// The tree has its own toolbar, as the reference's: Add folder, Add a new filter and Edit item over the categories,
/// in that order. With no row selected only Add folder can act.
#[test]
fn the_tree_toolbar_stands_over_the_categories() {
    let harness = wide_harness();
    let tree = harness.get(By::new().label("Library categories")).rect();
    let mut previous: Option<Rect> = None;

    for (label, enabled) in [("Add folder", true), ("Add a new filter", false), ("Edit item", false)] {
        let node = harness.get(By::new().role(Role::Button).label(label));
        assert_eq!(!node.accesskit_node().is_disabled(), enabled, "{label} enabled with no row selected");
        let rect = node.rect();
        assert!(rect.bottom() <= tree.top() + 0.5, "{label} stands over the tree: {rect:?} over {tree:?}");
        assert!(rect.left() >= tree.left() - 0.5 && rect.right() <= tree.right() + 0.5, "{label} stands within the tree's column: {rect:?}");
        if let Some(previous) = previous {
            assert!(rect.left() >= previous.right(), "{label} follows the button before it: {rect:?} after {previous:?}");
        }
        previous = Some(rect);
    }
}

/// In a wide panel the search toolbar is one line laid out as the reference's: the field, then Filter and the
/// favourite star right after it at the start; the view menu and Toggle icon label at the end, with the room between
/// them empty.
/// The tree keeps the reference's width rather than half the panel.
#[test]
fn a_wide_library_lays_its_search_toolbar_out_as_the_reference() {
    let harness = wide_harness();
    let tree = harness.get(By::new().label("Library categories")).rect();
    let tiles = harness.get(By::new().label("Library entries")).rect();
    let search = harness.get(By::new().label("Search the library")).rect();
    let filter = button(&harness, "Filter");
    let star = button(&harness, "Add to favorites");
    let view = button(&harness, "View modes");
    let labels = button(&harness, "Toggle icon label");

    assert!(tree.width() <= 190.0, "the tree keeps the reference's width: {tree:?}");
    assert!(tiles.width() > 2.0 * tree.width(), "the tiles take the rest: {tiles:?} beside {tree:?}");
    for (name, rect) in [("Filter", filter), ("Add to favorites", star), ("View modes", view), ("Toggle icon label", labels)] {
        assert!((rect.center().y - search.center().y).abs() < 1.0, "{name} stands on the search field's line: {rect:?} beside {search:?}");
    }
    assert!(search.left() - tree.right() < 60.0, "the search field starts the toolbar: {search:?} after {tree:?}");
    assert!(search.width() < tiles.width() / 2.0, "the search field does not span the toolbar: {search:?} over {tiles:?}");
    assert!(filter.left() >= search.right() && filter.left() - search.right() < 12.0, "Filter follows the field: {filter:?} after {search:?}");
    assert!(star.left() >= filter.right() && star.left() - filter.right() < 12.0, "the star follows Filter: {star:?} after {filter:?}");
    assert!(view.left() - star.right() > tiles.width() / 4.0, "the room between the groups is empty: {star:?} .. {view:?}");
    assert!(labels.left() >= view.right(), "Toggle icon label follows the view menu: {labels:?} after {view:?}");
    assert!(tiles.right() - labels.right() < 24.0, "the view menu and Toggle icon label end the toolbar: {labels:?} over {tiles:?}");
}

/// Add folder puts an open folder at the end of the tree, selected, with the editor strip showing it; Add a new
/// filter puts a filter in it whose one rule keeps every entry until a value narrows it; Remove in the row menu takes
/// the filter away and selects the row before it.
#[test]
fn the_tree_toolbar_adds_a_folder_and_a_filter_that_the_strip_edits() {
    let mut harness = wide_harness();

    harness.get(By::new().role(Role::Button).label("Add folder")).click();
    harness.run_steps(4);
    let folder = harness.state().ui.library_category.clone();

    assert!(folder.starts_with(materialcraft_ui_egui::library::USER_PREFIX), "the new folder is selected: {folder}");
    assert!(harness.query(By::new().role(Role::TreeItem).label("Folder 1")).is_some());
    assert!(harness.query(By::new().role(Role::Button).label("Close editor")).is_some(), "the strip shows the new folder");

    harness.get(By::new().role(Role::Button).label("Add a new filter")).click();
    harness.run_steps(4);

    let filter = harness.state().ui.library_category.clone();
    let parent = harness.state().ui.library_user.get(&filter).map(|item| item.parent.clone());

    assert_eq!(parent.as_deref(), Some(folder.as_str()), "the filter goes in the selected folder");
    assert!(shows(&harness, "Absolute"), "an empty rule keeps every entry");

    if let Some(rule) = harness.state_mut().ui.library_user.rules_mut(&filter).and_then(|rules| rules.first_mut()) {
        rule.value = "blur".into();
    }
    harness.run_steps(4);

    assert!(shows(&harness, "Blur"), "Base Name contains blur keeps Blur");
    assert!(!shows(&harness, "Absolute"), "and drops Absolute");

    let (row, tree) = (harness.get(By::new().role(Role::TreeItem).label("Filter")).rect(), harness.get(By::new().label("Library categories")).rect());
    assert!(tree.intersects(row), "the new filter is scrolled into view: {row:?} in {tree:?}");

    harness.get(By::new().role(Role::TreeItem).label("Filter")).scroll_to_me();
    harness.run_steps(2);
    harness.get(By::new().role(Role::TreeItem).label("Filter")).click_secondary();
    harness.run_steps(3);
    harness.get(By::new().role(Role::MenuItem).label("Remove")).click();
    harness.run_steps(4);

    assert!(harness.state().ui.library_user.get(&filter).is_none(), "Remove takes the filter away");
    assert_eq!(harness.state().ui.library_category, folder, "the row before it is selected");
}

/// Filter by type keeps the entries of the checked graph types from the whole library, leaving the category.
#[test]
fn filter_by_type_keeps_the_checked_graph_types() {
    let mut harness = wide_harness();
    harness.state_mut().ui.library_category = "Atomic nodes".into();
    harness.run_steps(3);

    harness.get(By::new().role(Role::Button).label("Filter")).click();
    harness.run_steps(3);
    harness.get(By::new().role(Role::MenuItemCheckBox).label("Functions")).click();
    harness.run_steps(4);

    assert!(harness.state().ui.library_types.functions);
    assert_eq!(harness.state().ui.library_category, "", "a type shows its entries from the whole library");
    assert!(!shows(&harness, "Levels"), "a material node is not a function entry");
}

#[test]
fn the_strip_trims_folder_names_and_rejects_empty_edits() {
    let mut harness = wide_harness();

    harness.get(By::new().role(Role::Button).label("Add folder")).click();
    harness.run_steps(4);
    let folder = harness.state().ui.library_category.clone();
    let original = harness.state().ui.library_user.get(&folder).expect("folder").name.clone();

    for (text, expected) in [("   ", original.as_str()), ("  Patterns  ", "Patterns"), ("   ", "Patterns")] {
        harness.get(By::new().role(Role::TextInput).label("Name")).click();
        harness.step();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.step();
        harness.event(egui::Event::Text(text.into()));
        harness.step();
        harness.key_press(egui::Key::Enter);
        harness.run_steps(4);

        assert_eq!(harness.state().ui.library_user.get(&folder).expect("folder").name, expected);
    }
}
