use super::annotations::{self, AnnotationLayers};
use super::canvas_events;
use super::canvas_topology::CanvasTopology;
use super::node_colors::NodeColors;
use super::node_kind::MaterialKind;
use super::search::SearchEditor;
use super::{LibraryDrag, PortHit};
use crate::MaterialCraftApp;
use crate::explorer::ExplorerTarget;
use crate::graph_drag_payload::GraphDragPayload;
use crate::i18n::tr;
use crate::state::{GraphCamera, graph_zoom};
use craft_behavior::kurbo::{Point, Rect as DocRect, Vec2 as DocVec};
use craft_behavior::{CanvasView, Selection};
use craft_theme::variant::Tone;
use craft_ui::canvas::{Canvas, ViewCommands, ViewRequest, ViewTarget, canvas_space};
use craft_ui::canvas_controls::CanvasGrid;
use craft_ui::contract::{Bind, DropKind, DropPlace, Props as _, Show as _, ShowCollection as _, ShowContainer as _, SpaceAction};
use craft_ui::display::Text;
use craft_ui::graph::{AnnotationRect, Node, NodeGraph, NodeGraphResponse, NodeKind, NodeTextBounds, PortLabels, PortRef, wire_controls};
use craft_ui::runtime::env::{Env, with_env};
use craft_ui::style::{DataColor, StyleCx, TypeRole, rgba_color};
use egui::{Pos2, Rect, Ui, pos2, vec2};
use egui_phosphor::regular as icon;
use std::collections::HashSet;
use std::sync::Arc;

/// The graph panel: active path, toolbar rows and canvas
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    if ui.rect_contains_pointer(ui.available_rect_before_wrap()) && ui.input(|input| input.pointer.primary_pressed() || input.pointer.secondary_pressed()) {
        app.inspected_graph = None;
        app.inspected_folder = None;
    }

    let platform = craft_ui::runtime::windows::os_of(ui.ctx());
    ui.input(|input| {
        if input.pointer.primary_pressed() || input.pointer.primary_down() {
            use crate::gesture::Gesture;
            let mods = craft_keymap::Mods::from_egui(&input.modifiers, platform);
            let press = app.pointer_press.graph_input(mods);
            let active = |action: Gesture| action.matches(&app.ui.prefs, platform, press);
            app.graph.free_move = active(Gesture::FreeMove);
            app.graph.branch = active(Gesture::Branch) || press.mods == craft_keymap::Mods::SHIFT && !active(Gesture::MoveLink);
            app.graph.frame_only = active(Gesture::FrameOnly);
            app.graph.subtract = active(Gesture::Subtract);
        }
    });
    app.reconcile_editors();
    if !crate::pattern::active(app) {
        app.pattern_editor = None;
        if app.session.graph().is_ok_and(|graph| graph.function.is_some()) {
            let target = crate::function::FunctionTarget::Graph;
            if app.function_editor.as_ref().is_none_or(|editor| editor.target != target) {
                app.function_editor = Some(crate::function::FunctionEditor::standalone(app.session.graph));
            }
        } else if app.function_editor.as_ref().is_some_and(|editor| matches!(editor.target, crate::function::FunctionTarget::Graph)) {
            app.function_editor = None;
        }
    }

    super::graph_header::show(app, ui);
    crate::annotation::activate(app, crate::annotation::target(app));
    super::toolbar::show(app, ui);
    super::graph_filter::update(app);

    if app.function_editor.is_some() {
        crate::function::show_graph(app, ui);
        return;
    }

    if crate::pattern::active(app) {
        crate::pattern::show(app, ui);
        return;
    }

    canvas(app, ui);
}

/// The fit cap in points per graph unit: Fit on Screen never magnifies a small graph past it.
const FIT_CAP: f64 = 1.5;
/// The graph units fitting leaves around the nodes.
pub(super) const FIT_PAD: f64 = 40.0;

/// The screen margin the framework leaves around the bounds Fit Layers frames, in points.
const LAYERS_MARGIN: f64 = 20.0;

/// How far above a frame its title reaches, in graph units: the fit keeps the title in view.
const FRAME_TITLE: f32 = 32.0;

/// The minor lines per major step of the drawn grid: the minor lines lie on the snap grid (`graph.grid.size`), the major
/// ones every `GRID_SUBDIVISIONS` of them.
const GRID_SUBDIVISIONS: u32 = 8;

/// Keep labels legible until the card itself becomes too small to contain them.
fn node_text(zoom: f32) -> NodeTextBounds {
    let card_side = super::node_kind::NODE_W * zoom;
    NodeTextBounds::default().title(7.0_f32.min(card_side), 16.0).footer(5.5_f32.min(card_side), 13.0)
}

/// The pass's nodes, in `graph.nodes` order: the framework graph's `NodeId(i)` is entry `i` of every list here, and
/// none is sorted or filtered apart from the others.
struct NodeList {
    topology: Arc<CanvasTopology>,
    /// Each node's card in graph units, moved by the running move preview.
    positions: Vec<Rect>,
    kinds: Vec<MaterialKind>,
    failed: Vec<bool>,
    bypassed: Vec<bool>,
    /// Every node and every frame with its title: what Fit on Screen shows.
    extent: DocRect,
}

/// The material graph's nodes and wires for this pass, or nothing when no graph is open.
fn node_list(app: &mut MaterialCraftApp, layers: &AnnotationLayers, moving: Option<egui::Vec2>) -> Option<NodeList> {
    let graph = app.session.graph().ok()?;
    if app.graph.material_topology.as_ref().is_none_or(|cached| !cached.matches(&app.session, graph)) {
        app.graph.material_topology = Some(Arc::new(CanvasTopology::new(&app.session, graph)));
        app.graph.material_view = None;
    }
    let topology = app.graph.material_topology.as_ref()?.clone();
    let carried = layers.carried().map(|(contents, by)| (contents.nodes.iter().copied().collect::<HashSet<_>>(), by));
    let selected: HashSet<_> = app.session.selection.iter().copied().collect();
    let count = topology.ids.len();
    let mut list = NodeList {
        topology,
        positions: Vec::with_capacity(count),
        kinds: Vec::with_capacity(count),
        failed: Vec::with_capacity(count),
        bypassed: Vec::with_capacity(count),
        extent: DocRect::ZERO,
    };
    let mut bounds = Rect::NOTHING;
    for (node, (ins, outs)) in graph.nodes.iter().zip(&list.topology.ports) {
        let kind = MaterialKind::new(app, node, ins.clone(), outs.clone());
        let mut pos = node.pos;
        if let Some(by) = moving.filter(|_| selected.contains(&node.id)) {
            pos = materialcraft_engine::graph_grid::translate(pos, by.into(), app.session.snap_grid(app.ui.prefs.snap_to_grid && !app.graph.free_move));
        }
        let mut rect = kind.rect(pos);
        if let Some((_, by)) = carried.as_ref().filter(|(nodes, _)| nodes.contains(&node.id)) {
            rect = rect.translate(*by);
        }
        bounds = bounds.union(rect);
        list.positions.push(rect);
        list.kinds.push(kind);
        list.failed.push(crate::cook::display_node(app, node.id).is_some_and(|result| result.error.is_some()));
        list.bypassed.push(node.disabled);
    }
    for frame in &graph.frames {
        let [x, y, w, h] = frame.rect;
        bounds = bounds.union(Rect::from_min_size(pos2(x, y - FRAME_TITLE), vec2(w, h + FRAME_TITLE)));
    }
    list.extent = if bounds.is_positive() { doc_rect(bounds) } else { DocRect::ZERO };

    Some(list)
}

/// The bounds Fit Layers frames for `layers`: with `FIT_PAD` graph units around them and no screen margin, as Fit on
/// Screen frames the nodes. The framework keeps `LAYERS_MARGIN` points on every side of what it fits, so the padded
/// bounds are narrowed by that margin's share of `room`, the canvas's size in points.
pub(super) fn layers_frame(layers: DocRect, room: egui::Vec2) -> DocRect {
    if layers.area() <= 0.0 {
        return layers;
    }
    let padded = layers.inflate(FIT_PAD, FIT_PAD);
    let share = |side: f32| {
        let side = f64::from(side);
        if side > 2.0 * LAYERS_MARGIN { (side - 2.0 * LAYERS_MARGIN) / side } else { 1.0 }
    };
    DocRect::from_center_size(padded.center(), (padded.width() * share(room.x), padded.height() * share(room.y)))
}

/// A rect in graph units as the canvas's document rect.
fn doc_rect(rect: Rect) -> DocRect {
    DocRect::new(f64::from(rect.min.x), f64::from(rect.min.y), f64::from(rect.max.x), f64::from(rect.max.y))
}

/// The screen point of the graph point `at` through `view`.
fn to_screen(view: &CanvasView, at: Pos2) -> Pos2 {
    view.to_screen(Point::new(f64::from(at.x), f64::from(at.y)))
}

/// The material graph on a `Canvas`: the canvas pans and zooms with no edges, and the framework node graph inside it
/// draws the nodes, wires and annotations and reports the gestures, which `canvas_events` maps onto commands. The
/// body runs twice when the canvas measures first; only the run with a canvas space (the real one) returns the
/// graph's response, so the events, the publish and the queue drop happen once per pass.
fn canvas(app: &mut MaterialCraftApp, ui: &mut Ui) {
    super::view_export::step(app, ui.ctx());
    if app.ui.frame_all || app.graph.framed_graph != Some(app.session.graph) {
        app.ui.frame_all = false;
        app.graph.framed_graph = Some(app.session.graph);
        app.graph.selected_wires = Selection::default();

        // Empty graphs open with the graph origin near the top left
        if app.session.graph().is_ok_and(|graph| graph.nodes.is_empty() && graph.frames.is_empty()) {
            app.ui.graph_camera = GraphCamera::default();
        } else {
            app.graph.request_view(ViewRequest::Place(ViewCommands::FitOnScreen));
        }
    }

    let ctx = ui.ctx().clone();
    let viewport = ui.available_rect_before_wrap();
    let pixels_per_point = ctx.pixels_per_point();
    let layers = annotations::layers(app);
    let mut given = app.ui.graph_camera.view(viewport);
    let moving = app.graph.drag_offset(&ctx, &given);
    let Some(mut list) = node_list(app, &layers, moving) else { return };

    // Prioritize the Explorer jump and keep the current zoom
    if let Some((target, node)) = app.graph.center_output.take()
        && target == materialcraft_engine::GraphTarget::active(&app.session)
        && let Some(card) = list.topology.rows.get(&node).and_then(|row| list.positions.get(*row))
    {
        given.center = doc_rect(*card).center();
        app.graph.pending_views.clear();
    }

    let (backdrops, notes, markers) = (layers.backdrops(), layers.notes(), layers.markers());
    let kinds: Vec<&dyn NodeKind<()>> = list.kinds.iter().map(|kind| kind as &dyn NodeKind<()>).collect();
    let source = super::CanvasNodes(list.topology.ids.len());
    let selection = canvas_events::given_selection(&app.session.selection, &list.topology.rows);
    let mut wire_selection = app.graph.selected_wires.clone();
    let queued = app.graph.pending_views.clone();

    // Keep the top-left point on resize and apply fit padding in graph units
    let framed = if list.extent.area() > 0.0 { list.extent.inflate(FIT_PAD, FIT_PAD) } else { list.extent };

    // Include the laid-out comments and pins in the export extent
    app.graph.extent = framed;
    app.graph.extent_graph = Some(super::view_export::scene(app));
    let target = ViewTarget::unbounded(framed).fit_ceiling(FIT_CAP * f64::from(pixels_per_point)).fit_margin(0.0);

    // Fit Layers uses the whole graph when the selection is empty
    let picked = selection.items.iter().filter_map(|id| list.positions.get(id.0 as usize)).copied().fold(Rect::NOTHING, Rect::union);
    let room = given.rect.size();
    let layer_bounds = || Some(layers_frame(if picked.is_positive() { doc_rect(picked) } else { list.extent }, room));
    let navigation = crate::canvas_navigation::graph_navigation(ui.ctx(), app.ui.prefs.invert_zoom);

    // Respect the Tab-to-search preference only while the pointer is over the canvas
    let tab_search = app.ui.prefs.tab_opens_node_search && crate::graph::pointer_over_canvas(app, ui.ctx());
    let shown_key = super::shown_key(app, &ui.ctx().clone());

    let exporting = app.graph.view_export.is_some();

    let grid_step = f64::from(app.session.grid_size) * f64::from(GRID_SUBDIVISIONS);

    let mut shown = None;

    // Scope graph shortcuts to the focused canvas and its node graph
    let _ = craft_ui::layout_components::Stack::new().fill().command_scope(crate::commands::GRAPH_SCOPE).show(ui, |ui, _| {
        shown = Some(with_env(
            ui,
            |scope| {
                scope.values.set(graph_zoom(pixels_per_point, viewport));
            },
            |ui| {
                Canvas::new(tr("Graph"))
                    .document(target)
                    .layer_bounds(&layer_bounds)
                    .queued(&queued)
                    .navigation(navigation)
                    .focus_on_show(shown_key)
                    .keeps_tab(tab_search)
                    .ground(super::view_export::ground(app).map_or_else(|| ground(ui), DataColor::new))
                    .view(Bind::given(given))
                    .show(ui, |ui, body| {
                        let space = canvas_space(&body.env)?;

                        // An export of the view draws the nodes alone, over its plain grounds
                        if !exporting {
                            let _ = CanvasGrid::new(tr("Grid"))
                                .spacing(DocVec::new(grid_step, grid_step))
                                .subdivisions(GRID_SUBDIVISIONS)
                                .color(grid_ink(ui))
                                .picture()
                                .show_at(ui, body.rect);
                        }

                        let mut graph = NodeGraph::new(&list.positions, &kinds, &list.topology.wires)
                            .label(tr("Node graph"))
                            .command_scope(crate::graph::editor_target::EditorTarget::Material.node_scope())
                            .space(SpaceAction::None)
                            .keeps_tab(tab_search)
                            .allow_empty(true)
                            .selection(Bind::given(selection.clone()))
                            .wire_selection(Bind::bound(&mut wire_selection))
                            .port_labels(if app.ui.prefs.display_connector_names { PortLabels::Outside } else { PortLabels::Hidden })
                            .backdrops(&backdrops)
                            .notes(&notes)
                            .markers(&markers)
                            .text_bounds(node_text(space.view.zoom as f32))
                            .annotation_selection(Bind::given(layers.selected()))
                            .takes_drop(DropKind::new(DropPlace::Spot, |_: &GraphDragPayload, _| true))
                            .takes_drop(DropKind::new(DropPlace::Spot, |target: &ExplorerTarget, _| matches!(target, ExplorerTarget::Resource { .. })))
                            .takes_drop(DropKind::new(DropPlace::Spot, |_: &LibraryDrag, _| true));
                        graph = graph.zoom(crate::state::graph_transform(&space.view));
                        let thumbnails = app.thumbs.nodes(&ctx);
                        let response: NodeGraphResponse<()> = graph.show_items(ui, &source, &mut |id, _| {
                            let at = id.0 as usize;
                            list.kinds[at].prepare_thumbnail(app, &ctx, list.topology.ids[at], &thumbnails);
                            let node = Node::new(*id, kinds[at]);
                            node.failed(list.failed.get(at).copied().unwrap_or(false)).bypassed(list.bypassed.get(at).copied().unwrap_or(false))
                        });

                        // Exports show all nodes at full opacity
                        if !exporting {
                            super::node_fade::fade_unmatched(
                                ui,
                                response.collection.response.rect.min.to_vec2(),
                                app.graph.filter.matches(),
                                list.topology.ids.iter().copied(),
                                &list.positions,
                                &kinds,
                                &list.topology.wires,
                            );
                        }

                        Some((response, space.view))
                    })
            },
        ));
    });
    let Some(shown) = shown else { return };

    let canvas_rect = shown.output.response.rect;
    app.ui.graph_camera = GraphCamera::from_view(&shown.output.view.unwrap_or(given));
    app.graph.camera_rect = shown.output.view.map_or(given.rect, |view| view.rect);
    if let Some((response, view)) = shown.inner.flatten() {
        // Notes grow to their text and markers carry their names, so their measured parts bound the export
        let annotations = response.annotation_rects.iter().fold(Rect::NOTHING, |all, part| all.union(part.graph));
        if annotations.is_positive() {
            let annotations = doc_rect(annotations).inflate(FIT_PAD, FIT_PAD);
            app.graph.extent = if app.graph.extent.area() > 0.0 { app.graph.extent.union(annotations) } else { annotations };
        }

        app.graph.pending_views.clear();
        let swept = app.graph.screen_marquee(&ctx, view.zoom, app.session.selection.iter().copied(), None);
        app.graph.selected_wires = wire_selection;
        publish(app, &mut list, &view, &response.annotation_rects);
        app.graph.inspected_node = super::node_selection::inspected(&app.session.selection, app.graph.inspected_node);
        if let Some((selected, wires)) = swept {
            app.session.selection = selected;
            app.graph.selected_wires = wires;
        } else {
            canvas_events::apply(app, ui, &response, &list.topology.ids, &list.topology.rows);
        }

        app.graph.inspected_node = super::node_selection::inspected(&app.session.selection, app.graph.inspected_node);
        mark_inspected(app, ui, canvas_rect);
    }

    super::view_export::start_pending(app);
    super::search::show(app, ui, SearchEditor::Material);
    if !exporting {
        footer(app, ui, canvas_rect);
    }
}

/// Stores what the canvas showed this pass in screen points, for `ui.inspect`, scripted input and the event mapping:
/// the node cards, each node's ports in its kind's order, the wires' control points and the annotations' rects.
/// With several nodes selected, a small ringed dot on the top-right corner marks the node the Properties panel edits.
fn mark_inspected(app: &MaterialCraftApp, ui: &Ui, canvas_rect: Rect) {
    if app.session.selection.len() < 2 {
        return;
    }
    let Some(id) = app.graph.inspected_node else { return };
    let Some((_, rect)) = app.graph.rects.iter().find(|(node, _)| *node == id) else { return };
    let tokens = crate::theme::Tokens::get(ui.ctx());
    // Sized to the node and inside it, so the marker never sits beside a small node; one too small to hold it gets none
    let radius = (rect.width().min(rect.height()) * 0.25).min(7.0);
    if radius < 1.0 {
        return;
    }
    // The outline is drawn outside the radius, so the inset holds it too
    let stroke = (radius * 0.3).min(1.5);
    let center = rect.right_top() + vec2(-(radius + stroke), radius + stroke);
    // A sublayer of the canvas registered after the node cards' body: above the cards, below popovers
    let layer = egui::LayerId::new(ui.layer_id().order, ui.scope_id().with("inspected-marker"));
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    let painter = ui.ctx().layer_painter(layer).with_clip_rect(canvas_rect);
    painter.circle(center, radius, tokens.accent, egui::Stroke::new(stroke, tokens.text_strong));
}

fn publish(app: &mut MaterialCraftApp, list: &mut NodeList, view: &CanvasView, annotation_rects: &[AnnotationRect]) {
    let graph = &mut app.graph;
    let same_topology = graph.material_view.is_some();
    let same_view = graph.material_view.as_ref() == Some(view);
    (graph.frames, graph.comments, graph.pins) = annotations::screen_rects(annotation_rects);
    graph.view = view.rect;
    if same_view && graph.material_positions == list.positions {
        return;
    }

    if !same_topology {
        graph.rects.clear();
        graph.ports.clear();
        graph.wires.clear();
    }

    let moved = |i: usize| !same_view || graph.material_positions[i] != list.positions[i];
    let mut first_port = 0;
    for (i, ((&id, rect), kind)) in list.topology.ids.iter().zip(&list.positions).zip(&list.kinds).enumerate() {
        if moved(i) {
            let screen_rect = Rect::from_two_pos(to_screen(view, rect.min), to_screen(view, rect.max));
            if same_topology {
                graph.rects[i].1 = screen_rect;
            } else {
                graph.rects.push((id, screen_rect));
            }

            for (index, (port, output)) in kind.ports().enumerate() {
                let pos = to_screen(view, rect.min + kind.port_offset(index, rect.size()));
                if same_topology {
                    graph.ports[first_port + index].pos = pos;
                } else {
                    graph.ports.push(PortHit { node: id, output, port: port.id.clone(), label: port.label.clone(), pos, kind: port.kind });
                }
            }
        }
        first_port += kind.port_count();
    }

    let end = |port: PortRef| {
        let i = port.node.0 as usize;
        let (rect, kind) = (&list.positions[i], &list.kinds[i]);
        (rect.min + kind.port_offset(port.port, rect.size()), kind.port_side(port.port))
    };
    for (i, wire) in list.topology.wires.iter().enumerate() {
        if moved(wire.from.node.0 as usize) || moved(wire.to.node.0 as usize) {
            let ((from, from_side), (to, to_side)) = (end(wire.from), end(wire.to));
            let points = wire_controls(from, from_side, to, to_side).map(|at| to_screen(view, at));
            if same_topology {
                graph.wires[i].1 = points;
            } else {
                graph.wires.push((list.topology.refs[i].clone(), points));
            }
        }
    }

    graph.material_view = Some(*view);
    std::mem::swap(&mut graph.material_positions, &mut list.positions);
}

/// The failed and missing node counts at the canvas's bottom end corner, failures lowest; captions over the view,
/// which sense nothing, so every press stays the canvas's.
fn footer(app: &MaterialCraftApp, ui: &mut Ui, rect: Rect) {
    let (failed, placeholders) = app.session.cook_failures();
    if failed.is_empty() && placeholders == 0 {
        return;
    }
    let env = Env::of(ui);
    let (inset, gap) = (env.tokens.space.pad.regular, env.tokens.space.gap.tight);
    let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(inset)).layout(egui::Layout::bottom_up(egui::Align::Max)));
    corner.spacing_mut().item_spacing.y = gap;
    if !failed.is_empty() {
        let text = format!("{} {} {}", icon::WARNING, failed.len(), tr("node(s) failed"));
        Text::new(text).role(TypeRole::Caption).tone(Tone::Bad).show(&mut corner);
    }
    // Placeholders for missing SBS nodes are a soft warning, not a failure
    if placeholders > 0 {
        let text = format!("{} {placeholders} {}", icon::WARNING, tr("missing node(s), see the Console"));
        Text::new(text).role(TypeRole::Caption).tone(Tone::Warn).show(&mut corner);
    }
}

/// The graph editors' grid ink: the node colours' faint grid, so every editor's canvas grid reads as 0.4.1's.
pub(crate) fn grid_ink(ui: &Ui) -> DataColor {
    let env = Env::of(ui);
    DataColor::new(rgba_color(StyleCx::of_env(ui.ctx(), &env).token_group::<NodeColors>().grid()))
}

/// The graph editors' ground: the node colours' neutral grey, so every editor's canvas lies on 0.4.1's.
pub(crate) fn ground(ui: &Ui) -> DataColor {
    let env = Env::of(ui);
    DataColor::new(rgba_color(StyleCx::of_env(ui.ctx(), &env).token_group::<NodeColors>().ground()))
}
