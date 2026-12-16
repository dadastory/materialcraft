//! Preferences ▸ Graph: how the graph canvases respond and what opening a graph shows

use craft_ui::patterns::preferences::{GroupSpec, PageSpec, PrefValue, RowKind, RowSpec};

use super::preferences_page::{GRAPH, GRAPH_TITLE};
use crate::i18n::tr;
use crate::state::Prefs;

const TAB_SEARCH: &str = "graph.tabOpensNodeSearch";
const EDIT_LINKED: &str = "graph.editLinkedGraphs";
const WIRE_DROP: &str = "graph.wireDropOpensNodeSearch";
const VIEW_OUTPUTS: &str = "graph.viewOutputsOnOpen";
const SNAP: &str = "graph.snapToGrid";
const GRID_SIZE: &str = "graph.gridSize";

fn grid_sizes() -> std::ops::RangeInclusive<i64> {
    i64::from(materialcraft_engine::graph_grid::MIN_GRID_SIZE)..=i64::from(materialcraft_engine::graph_grid::MAX_GRID_SIZE)
}

pub(super) fn page(prefs: &Prefs) -> PageSpec<'_> {
    let mut page = PageSpec::new(GRAPH, tr(GRAPH_TITLE), Vec::new());
    page.groups = vec![
        GroupSpec::new(
            Some(tr("Common")),
            vec![
                RowSpec::new(EDIT_LINKED, tr("Edit node graph shortcut opens linked graphs"), RowKind::Bool(prefs.edit_linked_graphs)),
                RowSpec::new(TAB_SEARCH, tr("Tab key shows the node search"), RowKind::Bool(prefs.tab_opens_node_search)),
                RowSpec::new(WIRE_DROP, tr("Create nodes by dropping a wire on empty canvas"), RowKind::Bool(prefs.wire_drop_opens_node_search)),
                RowSpec::new(VIEW_OUTPUTS, tr("View outputs in 3D view when opening a graph"), RowKind::Bool(prefs.view_outputs_on_open)),
            ],
        ),
        GroupSpec::new(
            Some(tr("Material graph")),
            vec![
                RowSpec::new(SNAP, tr("Snap to grid"), RowKind::Bool(prefs.snap_to_grid)),
                RowSpec::new(GRID_SIZE, tr("Grid snap size"), RowKind::int(i64::from(prefs.grid_size), grid_sizes()).unit_text(tr("units"))),
            ],
        ),
    ];
    page
}

pub(super) fn set(prefs: &mut Prefs, key: &str, value: PrefValue) {
    if let (GRID_SIZE, PrefValue::Int(size)) = (key, &value) {
        if let Some(size) = super::whole(*size, grid_sizes()) {
            prefs.grid_size = size;
        }
        return;
    }
    let PrefValue::Bool(on) = value else { return };
    match key {
        EDIT_LINKED => prefs.edit_linked_graphs = on,
        TAB_SEARCH => prefs.tab_opens_node_search = on,
        WIRE_DROP => prefs.wire_drop_opens_node_search = on,
        VIEW_OUTPUTS => prefs.view_outputs_on_open = on,
        SNAP => prefs.snap_to_grid = on,
        _ => {}
    }
}

pub(super) fn reset(prefs: &mut Prefs, defaults: &Prefs) {
    prefs.edit_linked_graphs = defaults.edit_linked_graphs;
    prefs.tab_opens_node_search = defaults.tab_opens_node_search;
    prefs.wire_drop_opens_node_search = defaults.wire_drop_opens_node_search;
    prefs.view_outputs_on_open = defaults.view_outputs_on_open;
    prefs.snap_to_grid = defaults.snap_to_grid;
    prefs.grid_size = defaults.grid_size;
}
